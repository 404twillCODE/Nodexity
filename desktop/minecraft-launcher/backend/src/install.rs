//! Getting a game ready: the game file, libraries, assets and natives, downloaded in parallel and
//! kept only when their checksum matches. Whatever is already there and good is not downloaded again.
use crate::{
    hash::{file_is_good, Expected},
    http,
    layout::Dirs,
    manifest::{allowed, merge, parse_version, Artifact, Env, Library, VersionMeta},
};
use serde_json::Value;
use std::{
    collections::VecDeque,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
};

type Result<T> = std::result::Result<T, String>;

pub const ASSET_HOST: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub url: String,
    pub path: PathBuf,
    pub expected: Option<Expected>,
    pub size: Option<u64>,
}

impl Item {
    pub fn from_artifact(a: &Artifact, root: &Path) -> Option<Self> {
        if a.url.is_empty() {
            return None;
        }
        Some(Self { url: a.url.clone(), path: root.join(&a.path), expected: a.expected(), size: a.size })
    }
}

/// `quick` trusts a file whose size is right; otherwise every file is hashed.
fn is_present(i: &Item, quick: bool) -> bool {
    if quick && i.size.is_some() {
        return file_is_good(&i.path, None, i.size);
    }
    file_is_good(&i.path, i.expected.as_ref(), i.size)
}

/// Downloads what is missing or wrong, a few files at a time. `progress(done, total)` counts bytes.
pub fn fetch_all(items: Vec<Item>, stop: &AtomicBool, quick: bool, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<()> {
    let todo: Vec<Item> = items.into_iter().filter(|i| !is_present(i, quick)).collect();
    if todo.is_empty() {
        return Ok(());
    }
    let total: u64 = todo.iter().map(|i| i.size.unwrap_or(200_000)).sum();
    let done = AtomicU64::new(0);
    let queue = Mutex::new(todo.into_iter().collect::<VecDeque<_>>());
    let failure: Mutex<Option<String>> = Mutex::new(None);
    let workers = 8;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                if stop.load(Ordering::Relaxed) || failure.lock().is_ok_and(|f| f.is_some()) {
                    return;
                }
                let Some(item) = queue.lock().ok().and_then(|mut q| q.pop_front()) else { return };
                let mut last_error = String::new();
                let mut fetched = false;
                for attempt in 0..3 {
                    let got = AtomicU64::new(0);
                    let result = http::download(&item.url, &item.path, item.expected.as_ref(), stop, &|n| {
                        got.fetch_add(n, Ordering::Relaxed);
                        progress(done.fetch_add(n, Ordering::Relaxed) + n, total);
                    });
                    match result {
                        Ok(_) => {
                            fetched = true;
                            break;
                        }
                        Err(e) if e == http::STOPPED => return,
                        Err(e) => {
                            last_error = e;
                            // A failed try must not count twice.
                            done.fetch_sub(got.load(Ordering::Relaxed), Ordering::Relaxed);
                            if attempt < 2 {
                                std::thread::sleep(std::time::Duration::from_millis(400 * (attempt + 1)));
                            }
                        }
                    }
                }
                if !fetched {
                    if let Ok(mut f) = failure.lock() {
                        f.get_or_insert(last_error);
                    }
                    return;
                }
            });
        }
    });
    if stop.load(Ordering::Relaxed) {
        return Err(http::STOPPED.into());
    }
    match failure.into_inner().ok().flatten() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Reads a version file, and the one it builds on, from `mc/versions`.
pub fn load_version(dirs: &Dirs, id: &str) -> Result<VersionMeta> {
    let text = fs::read_to_string(dirs.version_json(id)).map_err(|e| format!("Version {id} is not installed: {e}"))?;
    let json: Value = serde_json::from_str(&text).map_err(|e| format!("Version {id} is damaged: {e}"))?;
    let meta = parse_version(&json)?;
    match meta.inherits_from.clone() {
        Some(parent) if parent != id => Ok(merge(load_version(dirs, &parent)?, meta)),
        _ => Ok(meta),
    }
}

/// Downloads the game's own version file (checked against the list's checksum) if it is not here.
pub fn ensure_version_json(dirs: &Dirs, id: &str, url: &str, sha1: Option<&str>, stop: &AtomicBool) -> Result<()> {
    let expected = sha1.map(Expected::sha1);
    let path = dirs.version_json(id);
    if file_is_good(&path, expected.as_ref(), None) {
        return Ok(());
    }
    http::download(url, &path, expected.as_ref(), stop, &|_| {})?;
    Ok(())
}

/// What a game needs on disk besides assets.
pub struct Plan {
    pub items: Vec<Item>,
    pub classpath: Vec<PathBuf>,
    /// Archives to unpack into the natives folder, with their exclusions.
    pub natives: Vec<(PathBuf, Vec<String>)>,
}

pub fn plan(meta: &VersionMeta, dirs: &Dirs, env: &Env, game_jar_id: &str) -> Plan {
    let root = dirs.libraries();
    let mut items = Vec::new();
    let mut classpath = Vec::new();
    let mut natives = Vec::new();
    let mut take = |lib: &Library| {
        if !allowed(&lib.rules, env) {
            return;
        }
        if let Some(a) = lib.classpath_artifact() {
            if let Some(item) = Item::from_artifact(a, &root) {
                classpath.push(item.path.clone());
                items.push(item);
            }
        }
        if let Some(n) = lib.native_for(env) {
            if let Some(item) = Item::from_artifact(n, &root) {
                natives.push((item.path.clone(), lib.extract_exclude.clone()));
                if lib.natives.is_empty() {
                    // Already counted as a library above.
                } else {
                    items.push(item);
                }
            }
        }
    };
    for lib in &meta.libraries {
        take(lib);
    }
    if let Some(client) = &meta.client {
        let mut item = Item::from_artifact(client, &dirs.versions().join(game_jar_id)).unwrap_or(Item {
            url: String::new(), path: dirs.version_jar(game_jar_id), expected: None, size: None,
        });
        item.path = dirs.version_jar(game_jar_id);
        items.push(item);
    }
    if let Some(log) = &meta.logging {
        items.push(Item {
            url: log.url.clone(),
            path: dirs.assets().join("log_configs").join(&log.id),
            expected: log.sha1.clone().map(Expected::sha1),
            size: None,
        });
    }
    items.retain(|i| !i.url.is_empty());
    Plan { items, classpath, natives }
}

/// One entry of the asset index.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub name: String,
    pub hash: String,
    pub size: u64,
}

pub struct AssetIndex {
    pub assets: Vec<Asset>,
    /// Very old games read `assets/virtual/legacy/<name>`.
    pub is_virtual: bool,
    /// The oldest read `resources/<name>` inside the game folder.
    pub map_to_resources: bool,
}

pub fn parse_asset_index(v: &Value) -> Result<AssetIndex> {
    let objects = v["objects"].as_object().ok_or("The asset list was empty")?;
    let assets = objects.iter().filter_map(|(name, o)| {
        let hash = o["hash"].as_str()?;
        (hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Asset { name: name.clone(), hash: hash.into(), size: o["size"].as_u64().unwrap_or(0) })
    }).collect();
    Ok(AssetIndex { assets, is_virtual: v["virtual"] == true, map_to_resources: v["map_to_resources"] == true })
}

pub fn asset_object_path(dirs: &Dirs, hash: &str) -> PathBuf {
    dirs.assets().join("objects").join(&hash[..2]).join(hash)
}

pub fn asset_items(index: &AssetIndex, dirs: &Dirs) -> Vec<Item> {
    index.assets.iter().map(|a| Item {
        url: format!("{ASSET_HOST}/{}/{}", &a.hash[..2], a.hash),
        path: asset_object_path(dirs, &a.hash),
        expected: Some(Expected::sha1(a.hash.clone())),
        size: Some(a.size),
    }).collect()
}

/// Copies the objects to their old file names, for games that cannot read the hashed store.
pub fn link_legacy_assets(index: &AssetIndex, dirs: &Dirs, game_dir: &Path) -> Result<Option<PathBuf>> {
    if !index.is_virtual && !index.map_to_resources {
        return Ok(None);
    }
    let target = if index.map_to_resources { game_dir.join("resources") } else { dirs.assets().join("virtual").join("legacy") };
    for a in &index.assets {
        let Some(relative) = crate::layout::safe_relative(&a.name) else { continue };
        let to = target.join(relative);
        if file_is_good(&to, None, Some(a.size)) {
            continue;
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(asset_object_path(dirs, &a.hash), &to).map_err(|e| e.to_string())?;
    }
    Ok(Some(target))
}

/// Unpacks the native libraries (`.dll`, `.so`, `.dylib`) of the archives, flat, into `dest`.
/// Done once per game version; a marker says so.
pub fn extract_natives(archives: &[(PathBuf, Vec<String>)], dest: &Path) -> Result<()> {
    let marker = dest.join(".ready");
    if marker.is_file() {
        return Ok(());
    }
    let _ = fs::remove_dir_all(dest);
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for (jar, exclude) in archives {
        let file = fs::File::open(jar).map_err(|e| format!("{}: {e}", jar.display()))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", jar.display()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().map_err(|e| e.to_string())?.replace('\\', "/");
            if exclude.iter().any(|x| name.starts_with(x.as_str())) {
                continue;
            }
            let lower = name.to_lowercase();
            if !(lower.ends_with(".dll") || lower.ends_with(".so") || lower.ends_with(".dylib") || lower.ends_with(".jnilib")) {
                continue;
            }
            // Flat, and only the final name: nothing in an archive can choose where it lands.
            let Some(base) = name.rsplit('/').next().filter(|b| !b.is_empty() && *b != "..") else { continue };
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            fs::File::create(dest.join(base)).and_then(|mut f| f.write_all(&bytes)).map_err(|e| e.to_string())?;
        }
    }
    fs::write(marker, "").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::tests::sample_vanilla;
    use serde_json::json;

    fn win() -> Env {
        Env { os: "windows", arch: "x86_64", features: Default::default() }
    }

    #[test]
    fn plans_downloads_for_this_system_only() {
        let meta = parse_version(&sample_vanilla()).unwrap();
        let dirs = Dirs::new(Path::new("/data"));
        let plan = plan(&meta, &dirs, &win(), "1.20.1-test");
        let urls: Vec<&str> = plan.items.iter().map(|i| i.url.as_str()).collect();
        assert!(urls.contains(&"https://example.test/logging.jar"));
        assert!(urls.contains(&"https://example.test/w.jar"), "windows natives");
        assert!(!urls.contains(&"https://example.test/l.jar"), "linux natives are not for this computer");
        assert!(urls.contains(&"https://example.test/ow.jar"), "old style natives are downloaded");
        assert!(urls.contains(&"https://example.test/client.jar"));
        assert!(urls.contains(&"https://example.test/l.xml"));
        // The old-style native archive is unpacked, not put on the classpath.
        assert_eq!(plan.classpath.len(), 2);
        assert_eq!(plan.natives.len(), 2);
        assert!(plan.natives.iter().any(|(_, ex)| ex == &vec!["META-INF/".to_string()]));
    }

    #[test]
    fn reads_asset_indexes_and_rejects_odd_hashes() {
        let index = parse_asset_index(&json!({
            "objects": {
                "icons/a.png": { "hash": "0123456789abcdef0123456789abcdef01234567", "size": 12 },
                "bad": { "hash": "../../x", "size": 1 }
            },
            "virtual": true
        })).unwrap();
        assert_eq!(index.assets.len(), 1);
        assert!(index.is_virtual && !index.map_to_resources);
        let dirs = Dirs::new(Path::new("/data"));
        let items = asset_items(&index, &dirs);
        assert_eq!(items[0].url, "https://resources.download.minecraft.net/01/0123456789abcdef0123456789abcdef01234567");
        assert!(items[0].path.ends_with("objects/01/0123456789abcdef0123456789abcdef01234567") || items[0].path.ends_with("objects\\01\\0123456789abcdef0123456789abcdef01234567"));
        assert!(parse_asset_index(&json!({})).is_err());
    }

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn natives_are_unpacked_flat_and_safely() {
        let t = tempfile::tempdir().unwrap();
        let jar = t.path().join("n.jar");
        make_zip(&jar, &[
            ("lwjgl.dll", b"a"), ("sub/dir/glfw.dll", b"b"), ("META-INF/x.dll", b"c"),
            ("readme.txt", b"d"), ("../escape.dll", b"e"),
        ]);
        let dest = t.path().join("natives");
        extract_natives(&[(jar, vec!["META-INF/".into()])], &dest).unwrap();
        let mut names: Vec<String> = fs::read_dir(&dest).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, vec![".ready", "escape.dll", "glfw.dll", "lwjgl.dll"]);
        assert!(!t.path().join("escape.dll").exists());
    }

    #[test]
    fn fetch_all_skips_files_that_are_already_good() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.bin");
        fs::write(&p, b"abc").unwrap();
        let item = Item {
            url: "https://invalid.test/never-called".into(), path: p,
            expected: Some(Expected::sha1("a9993e364706816aba3e25717850c26c9cd0d89d")), size: Some(3),
        };
        // A download attempt would fail, so success proves nothing was fetched.
        fetch_all(vec![item], &AtomicBool::new(false), false, &|_, _| {}).unwrap();
    }
}
