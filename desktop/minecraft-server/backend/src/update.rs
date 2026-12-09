//! Finding, fetching and swapping in a newer release from GitHub, and the patch notes.
use crate::{download, files::text};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const FEED: &str = "https://api.github.com/repos/404twillCODE/Nodexity/releases/latest";
pub const PAGE: &str = "https://github.com/404twillCODE/Nodexity/releases/latest";
const DOWNLOADS: &str = "https://github.com/404twillCODE/Nodexity/releases/download/";

type Result<T> = std::result::Result<T, String>;

/// The file this computer updates from. These names must never change.
pub fn asset_name(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("Nodexity.exe"),
        ("macos", "aarch64") => Some("Nodexity-mac-arm64.zip"),
        ("macos", "x86_64") => Some("Nodexity-mac-x64.zip"),
        ("linux", "x86_64") => Some("Nodexity-linux-x86_64.AppImage"),
        _ => None,
    }
}

fn parts(version: &str) -> Vec<u64> {
    version.trim_start_matches(['v', 'V']).split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn newer(candidate: &str, current: &str) -> bool {
    let (mut a, mut b) = (parts(candidate), parts(current));
    let length = a.len().max(b.len());
    a.resize(length, 0);
    b.resize(length, 0);
    a > b
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    url: String,
    size: u64,
    sha256: String,
}

/// `None` when the release is not newer or has no file for this computer.
pub fn parse(release: &Value, current: &str, asset: &str, from: &str) -> Option<Release> {
    let version = release["tag_name"].as_str()?;
    if !newer(version, current) {
        return None;
    }
    let file = release["assets"].as_array()?.iter().find(|a| a["name"] == asset)?;
    let url = file["browser_download_url"].as_str().filter(|u| u.starts_with(from))?;
    Some(Release {
        version: version.trim_start_matches(['v', 'V']).to_string(),
        notes: release["body"].as_str().unwrap_or("").to_string(),
        url: url.to_string(),
        size: file["size"].as_u64()?,
        // Nothing is installed without a published checksum.
        sha256: file["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase(),
    })
}

/// `test_feed` is a local stand-in for GitHub, only ever used by tests.
pub fn check(current: &str, test_feed: Option<&str>) -> Result<Option<Release>> {
    let Some(asset) = asset_name(std::env::consts::OS, std::env::consts::ARCH) else {
        return Ok(None);
    };
    let (feed, from) = match test_feed.filter(|f| f.starts_with("http://127.0.0.1:")) {
        Some(local) => (local, "http://127.0.0.1:"),
        None => (FEED, DOWNLOADS),
    };
    Ok(parse(&download::json(feed)?, current, asset, from))
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn verify(release: &Release, file: &Path) -> Result<()> {
    if fs::metadata(file).map_err(text)?.len() != release.size {
        return Err("The download is incomplete".into());
    }
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(file).map_err(text)?, &mut hash).map_err(text)?;
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if found != release.sha256 {
        return Err("The download does not match the published file".into());
    }
    Ok(())
}

fn remove(path: &Path) {
    let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
}

/// Puts `new` where `target` is, keeping the old one as `target.old`. A running program can be renamed.
fn swap(new: &Path, target: &Path) -> Result<()> {
    let old = sibling(target, ".old");
    remove(&old);
    fs::rename(target, &old).map_err(text)?;
    fs::rename(new, target).map_err(|e| {
        let _ = fs::rename(&old, target);
        e.to_string()
    })
}

/// Downloads beside `target` (the exe, AppImage or `.app` folder), checks it, then swaps it in.
pub fn install(release: &Release, target: &Path) -> Result<()> {
    let fetched = sibling(target, ".download");
    remove(&fetched);
    let result = (|| {
        download::file(&release.url, &fetched)?;
        verify(release, &fetched)?;
        if target.extension().is_some_and(|e| e == "app") {
            let unpacked = sibling(target, ".unpacked");
            remove(&unpacked);
            // `ditto` keeps the permissions and links inside a Mac app.
            let status = std::process::Command::new("ditto").args(["-x", "-k"]).arg(&fetched).arg(&unpacked).status().map_err(text)?;
            let app = fs::read_dir(&unpacked).map_err(text)?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app"));
            // A damaged bundle would not open, so check its signature before it replaces anything.
            let intact = |app: &PathBuf| std::process::Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(app).status().is_ok_and(|s| s.success());
            let swapped = match app.filter(|a| status.success() && intact(a)) {
                Some(app) => swap(&app, target),
                None => Err("The download holds no app".into()),
            };
            remove(&unpacked);
            swapped
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&fetched, fs::Permissions::from_mode(0o755)).map_err(text)?;
            }
            swap(&fetched, target)
        }
    })();
    remove(&fetched);
    result
}

/// Puts the previous version back.
pub fn roll_back(target: &Path) -> bool {
    let old = sibling(target, ".old");
    old.exists() && swap(&old, target).is_ok()
}

/// Removes what the previous update left behind. Only call once this version has started properly.
pub fn clean_up(target: &Path) {
    remove(&sibling(target, ".old"));
}

/// `## 1.2.3` headings with `- ` lines under them, newest first.
pub fn notes(markdown: &str) -> Vec<Value> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in markdown.lines().map(str::trim) {
        if let Some(version) = line.strip_prefix("## ") {
            out.push((version.to_string(), Vec::new()));
        } else if let (Some(entry), Some(item)) = (out.last_mut(), line.strip_prefix("- ")) {
            entry.1.push(item.to_string());
        }
    }
    out.into_iter().map(|(version, items)| json!({ "version": version, "items": items })).collect()
}

/// The notes to show once after an update; also records the version now running.
pub fn unseen(data: &Path, current: &str, used_before: bool, markdown: &str) -> Vec<Value> {
    let marker = data.join("last-version");
    let last = fs::read_to_string(&marker).ok().map(|s| s.trim().to_string());
    if last.as_deref() == Some(current) {
        return Vec::new();
    }
    if fs::create_dir_all(data).and_then(|()| fs::write(&marker, current)).is_err() {
        return Vec::new();
    }
    // A new install has nothing to catch up on. Data without the marker is from before it existed.
    if !used_before {
        return Vec::new();
    }
    notes(markdown).into_iter()
        .filter(|n| {
            let v = n["version"].as_str().unwrap_or("");
            !newer(v, current) && last.as_deref().map_or(v == current, |l| newer(v, l))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTES: &str = "# Patch notes\n\n## 0.3.0\n- c\n\n## 0.2.0\n- b\n## 0.1.0\n- a\n";

    #[test]
    fn picks_only_a_newer_release_with_the_right_file() {
        assert!(newer("v0.10.0", "0.9.9") && !newer("0.3.0", "0.3") && !newer("Software", "0.1.0"));
        let release = json!({ "tag_name": "v0.4.0", "assets": [
            { "name": "Nodexity.exe", "size": 3, "digest": "sha256:AB", "browser_download_url": format!("{DOWNLOADS}v0.4.0/Nodexity.exe") },
        ] });
        assert_eq!(parse(&release, "0.3.0", "Nodexity.exe", DOWNLOADS).unwrap().version, "0.4.0");
        let mut unsigned = release.clone();
        unsigned["assets"][0]["digest"] = Value::Null;
        assert!(parse(&unsigned, "0.3.0", "Nodexity.exe", DOWNLOADS).is_none());
        assert!(parse(&release, "0.4.0", "Nodexity.exe", DOWNLOADS).is_none());
        assert!(parse(&release, "0.3.0", "Nodexity-mac-x64.zip", DOWNLOADS).is_none());
        assert!(parse(&release, "0.3.0", "Nodexity.exe", "https://example.invalid/").is_none());
    }

    #[test]
    fn swaps_only_a_download_that_checks_out() {
        let t = tempfile::tempdir().unwrap();
        let (new, target) = (t.path().join("new"), t.path().join("Nodexity.exe"));
        fs::write(&new, "abc").unwrap();
        fs::write(&target, "old").unwrap();
        let mut release = Release {
            version: "9".into(), notes: String::new(), url: String::new(), size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        verify(&release, &new).unwrap();
        release.sha256 = "00".into();
        assert!(verify(&release, &new).is_err());
        swap(&new, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "abc");
        clean_up(&target);
        assert!(!sibling(&target, ".old").exists());
    }

    #[test]
    fn shows_new_notes_once() {
        let t = tempfile::tempdir().unwrap();
        assert!(unseen(t.path(), "0.1.0", false, NOTES).is_empty());
        let shown = unseen(t.path(), "0.3.0", true, NOTES);
        assert_eq!(shown.iter().map(|n| n["version"].as_str().unwrap()).collect::<Vec<_>>(), ["0.3.0", "0.2.0"]);
        assert!(unseen(t.path(), "0.3.0", true, NOTES).is_empty());
        let t = tempfile::tempdir().unwrap();
        assert_eq!(unseen(t.path(), "0.3.0", true, NOTES).len(), 1);
    }
}
