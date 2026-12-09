//! Downloads Java for Nodexity's own use: free OpenJDK builds from their publishers, checked
//! against the published SHA-256 and unpacked into the data folder. No installer runs, nothing
//! needs an administrator and the computer's own Java is left alone.
use crate::{config::Store, download, java};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// A download that receives nothing for this long has stalled.
const STALL: Duration = Duration::from_secs(60);
pub const STOPPED: &str = "Download stopped";

type Result<T> = std::result::Result<T, String>;

/// Between them these run every Minecraft version (17 also serves those that ask for 11 or 16).
pub const MAJORS: [u32; 4] = [8, 17, 21, 25];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Offer {
    pub major: u32,
    pub publisher: &'static str,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

fn system() -> (&'static str, &'static str) {
    let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" };
    (os, if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" })
}

fn temurin_offer(major: u32, reply: &Value) -> Option<Offer> {
    let first = reply.as_array()?.first()?;
    let package = &first["binary"]["package"];
    Some(Offer {
        major,
        publisher: "Eclipse Temurin",
        version: first["version"]["semver"].as_str().unwrap_or_default().to_string(),
        url: package["link"].as_str()?.to_string(),
        sha256: package["checksum"].as_str()?.to_string(),
        size: package["size"].as_u64()?,
    })
}

/// The newest entry of Azul's list, which may call several builds the latest.
fn newest_zulu(list: &Value) -> Option<&Value> {
    list.as_array()?.iter().max_by_key(|p| {
        p["java_version"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect::<Vec<_>>()
    })
}

/// Temurin has no Java 8 for Apple silicon, so Azul's free Zulu build is used there.
fn zulu_offer(major: u32) -> Result<Offer> {
    const API: &str = "https://api.azul.com/metadata/v1/zulu/packages";
    let list = download::json(&format!(
        "{API}/?java_version={major}&os=macos&arch=aarch64&archive_type=tar.gz&java_package_type=jre&latest=true&release_status=ga&availability_types=CA&javafx_bundled=false&crac_supported=false"
    ))?;
    let id = newest_zulu(&list).and_then(|p| p["package_uuid"].as_str()).ok_or("No download is offered")?;
    let detail = download::json(&format!("{API}/{}", download::safe_file_name(id)?))?;
    let found = || {
        Some(Offer {
            major,
            publisher: "Azul Zulu",
            version: detail["java_version"].as_array()?.iter().filter_map(Value::as_u64).map(|n| n.to_string()).collect::<Vec<_>>().join("."),
            url: detail["download_url"].as_str()?.to_string(),
            sha256: detail["sha256_hash"].as_str()?.to_string(),
            size: detail["size"].as_u64()?,
        })
    };
    found().ok_or_else(|| "The publisher's reply was missing the file or its checksum".into())
}

/// What would be downloaded for this computer.
pub fn offer(major: u32) -> Result<Offer> {
    if !MAJORS.contains(&major) {
        return Err(format!("Java {major} is not offered"));
    }
    let (os, arch) = system();
    if (os, arch, major) == ("mac", "aarch64", 8) {
        return zulu_offer(major);
    }
    let reply = download::json(&format!(
        "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?os={os}&architecture={arch}&image_type=jre"
    ))?;
    temurin_offer(major, &reply).ok_or_else(|| format!("There is no Java {major} download for this computer"))
}

fn home(store: &Store, major: u32) -> PathBuf {
    store.dir.join("runtimes").join(format!("java-{major}"))
}

/// The copy Nodexity downloaded earlier, if it runs.
pub fn have(store: &Store, major: u32) -> bool {
    java::probe_home(&home(store, major)).is_some_and(|r| r.major == major)
}

/// Passes everything `from` sends to `take`. Reading happens on its own thread, so that a silent
/// connection can still be given up on, by itself after `stall` or when `stop` is set.
fn receive(
    mut from: impl Read + Send + 'static,
    stop: &AtomicBool,
    stall: Duration,
    mut take: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let (send, chunks) = mpsc::sync_channel::<io::Result<Vec<u8>>>(4);
    thread::spawn(move || {
        let mut buffer = vec![0; 1 << 16];
        loop {
            let chunk = from.read(&mut buffer).map(|n| buffer[..n].to_vec());
            let last = !matches!(&chunk, Ok(c) if !c.is_empty());
            // Fails once nobody is waiting any more.
            if send.send(chunk).is_err() || last {
                break;
            }
        }
    });
    let mut heard = Instant::now();
    loop {
        if stop.load(Ordering::SeqCst) {
            return Err(STOPPED.into());
        }
        match chunks.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(chunk)) if chunk.is_empty() => return Ok(()),
            Ok(Ok(chunk)) => {
                take(&chunk)?;
                heard = Instant::now();
            }
            Ok(Err(e)) => return Err(format!("Failed to download: {e}")),
            Err(mpsc::RecvTimeoutError::Timeout) if heard.elapsed() < stall => {}
            Err(_) => return Err("The download stopped arriving. Check the connection and try again.".into()),
        }
    }
}

fn fetch(offer: &Offer, target: &Path, progress: &dyn Fn(u64), stop: &AtomicBool) -> Result<()> {
    if !offer.url.starts_with("https://") {
        return Err("The download address is not secure".into());
    }
    // A slow connection may need far longer than the usual limit for these larger files.
    let response = download::agent().get(&offer.url)
        .config().timeout_recv_body(Some(Duration::from_secs(3 * 3600))).build()
        .call().map_err(|e| format!("Failed to download: {e}"))?;
    let reader = response.into_body().into_reader();
    let mut out = fs::File::create(target).map_err(text)?;
    let mut hash = Sha256::new();
    let (mut done, mut told) = (0u64, 0u64);
    receive(reader, stop, STALL, |chunk| {
        hash.update(chunk);
        out.write_all(chunk).map_err(text)?;
        done += chunk.len() as u64;
        if done - told >= 1 << 20 {
            told = done;
            progress(done);
        }
        Ok(())
    })?;
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !got.eq_ignore_ascii_case(&offer.sha256) {
        return Err("The download does not match the published file, so it was thrown away".into());
    }
    progress(done);
    Ok(())
}

/// Unpacks a `.zip` (Windows) or `.tar.gz`. Both libraries refuse entries that would leave `into`.
fn unpack(archive: &Path, zipped: bool, into: &Path) -> Result<()> {
    let file = io::BufReader::new(fs::File::open(archive).map_err(text)?);
    if zipped {
        zip::ZipArchive::new(file).map_err(text)?.extract(into).map_err(text)
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(into).map_err(text)
    }
}

/// The folder holding `bin/java`. Mac archives keep it in `Contents/Home`, which wins over any
/// shortcut to it higher up.
fn find_home(folder: &Path, depth: u32) -> Option<PathBuf> {
    let binary = if cfg!(windows) { "java.exe" } else { "java" };
    let mut inside: Vec<PathBuf> = fs::read_dir(folder).ok()?.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    inside.sort();
    let deeper = || (depth > 0).then(|| inside.iter().find_map(|d| find_home(d, depth - 1))).flatten();
    let here = folder.join("bin").join(binary).is_file().then(|| folder.to_path_buf());
    match deeper() {
        Some(found) if found.ends_with("Contents/Home") => Some(found),
        found => here.or(found),
    }
}

/// Puts the unpacked runtime in place only once it has been seen to run.
fn place(store: &Store, major: u32, unpacked: &Path) -> Result<()> {
    let found = find_home(unpacked, 4).ok_or("The download holds no Java")?;
    let runs = java::probe_home(&found).ok_or("The downloaded Java does not run on this computer")?;
    if runs.major != major {
        return Err(format!("Expected Java {major} but the download is Java {}", runs.major));
    }
    let target = home(store, major);
    if target.exists() {
        // Moved aside, never deleted here: it may be a folder the user made, or still in use.
        let aside = target.with_file_name(format!("replaced-java-{major}"));
        let _ = fs::remove_dir_all(&aside);
        rename(&target, &aside).map_err(|e| format!("Could not move the old copy aside: {e}"))?;
    }
    rename(&found, &target).map_err(text)
}

/// Virus scanners briefly hold new programs open, which makes Windows refuse the move.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..20 {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
    }
    fs::rename(from, to)
}

/// Removes what an interrupted download left. Only call while no download is running.
pub fn tidy(store: &Store) {
    for major in MAJORS {
        let _ = fs::remove_dir_all(store.dir.join("runtimes").join(format!(".downloading-{major}")));
    }
}

/// Downloads and unpacks one Java. `progress` is told the bytes received so far; setting `stop`
/// gives up on the download.
pub fn install(store: &Store, offer: &Offer, progress: &dyn Fn(u64), stop: &AtomicBool) -> Result<()> {
    if have(store, offer.major) {
        return Ok(());
    }
    let work = store.dir.join("runtimes").join(format!(".downloading-{}", offer.major));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(text)?;
    let archive = work.join("download");
    let result = fetch(offer, &archive, progress, stop).and_then(|()| {
        let unpacked = work.join("unpacked");
        unpack(&archive, offer.url.ends_with(".zip"), &unpacked)?;
        place(store, offer.major, &unpacked)
    });
    let _ = fs::remove_dir_all(&work);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn covers_what_every_server_asks_for() {
        for version in ["1.8.8", "1.16.5", "1.17.1", "1.20.4", "1.21.11", "26.1"] {
            let needed = java::required_major("paper", version);
            assert!(MAJORS.iter().any(|&m| m >= needed), "{version} needs {needed}");
        }
        for kind in ["velocity", "waterfall"] {
            assert!(MAJORS.contains(&MAJORS.into_iter().find(|&m| m >= java::required_major(kind, "3.4")).unwrap()));
        }
    }

    #[test]
    fn reads_the_publishers_replies() {
        let reply = json!([{ "version": { "semver": "21.0.1+1" }, "binary": {
            "installer": { "link": "https://x/a.msi" },
            "package": { "link": "https://x/a.zip", "checksum": "ab", "size": 5 } } }]);
        let offer = temurin_offer(21, &reply).unwrap();
        assert_eq!((offer.url.as_str(), offer.size), ("https://x/a.zip", 5));
        assert!(temurin_offer(8, &json!([])).is_none());
        let list = json!([{ "package_uuid": "old", "java_version": [8, 0, 492] }, { "package_uuid": "new", "java_version": [8, 0, 514] }]);
        assert_eq!(newest_zulu(&list).unwrap()["package_uuid"], "new");
    }

    #[test]
    fn finds_java_inside_a_mac_style_archive() {
        let t = tempfile::tempdir().unwrap();
        let binary = if cfg!(windows) { "java.exe" } else { "java" };
        for folder in ["zulu/bin", "zulu/zulu-8.jre/Contents/Home/bin"] {
            fs::create_dir_all(t.path().join(folder)).unwrap();
            fs::write(t.path().join(folder).join(binary), "x").unwrap();
        }
        assert!(find_home(t.path(), 4).unwrap().ends_with("Contents/Home"));
    }

    #[test]
    fn a_wrong_checksum_or_address_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let offer = Offer { major: 21, publisher: "x", version: String::new(), url: "http://example.invalid/a.zip".into(), sha256: String::new(), size: 0 };
        assert!(fetch(&offer, &t.path().join("f"), &|_| {}, &AtomicBool::new(false)).is_err());
    }

    /// Sends some bytes, then nothing more for a long time.
    struct Silent(bool);

    impl Read for Silent {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if std::mem::replace(&mut self.0, false) {
                buffer[0] = 7;
                return Ok(1);
            }
            thread::sleep(Duration::from_secs(5));
            Ok(0)
        }
    }

    #[test]
    fn a_silent_download_is_given_up_on() {
        let mut got = Vec::new();
        let result = receive(Silent(true), &AtomicBool::new(false), Duration::from_millis(300), |c| {
            got.extend_from_slice(c);
            Ok(())
        });
        assert!(result.unwrap_err().contains("stopped arriving"));
        assert_eq!(got, [7]);
        let stopped = receive(Silent(false), &AtomicBool::new(true), STALL, |_| Ok(()));
        assert_eq!(stopped.unwrap_err(), STOPPED);
        let whole = receive(&b"abc"[..], &AtomicBool::new(false), STALL, |_| Ok(()));
        assert!(whole.is_ok());
    }

    /// Downloads real Java. `NODEXITY_JAVA_TEST` lists the versions, for example `8,25`.
    #[test]
    #[ignore]
    fn live_download_and_run() {
        let wanted = std::env::var("NODEXITY_JAVA_TEST").unwrap_or_else(|_| "21".into());
        let t = tempfile::tempdir().unwrap();
        let dir = std::env::var_os("NODEXITY_JAVA_DIR").map_or_else(|| t.path().to_path_buf(), PathBuf::from);
        let store = Store::new(&dir);
        for major in wanted.split(',').map(|m| m.trim().parse().unwrap()) {
            let offer = offer(major).unwrap();
            println!("{offer:?}");
            install(&store, &offer, &|_| {}, &AtomicBool::new(false)).unwrap();
            assert!(have(&store, major), "Java {major}");
        }
    }
}
