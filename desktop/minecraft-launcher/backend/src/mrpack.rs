//! `.mrpack` modpacks (https://docs.modrinth.com/docs/modpacks/format/): read the index, check every
//! path and address, download the files with their hashes, and unpack the override folders.
use crate::{
    hash::Expected,
    install::{fetch_all, Item},
    layout::safe_relative,
    loaders, modrinth,
};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::atomic::AtomicBool,
};

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct PackFile {
    pub path: String,
    pub sha1: String,
    pub sha512: Option<String>,
    pub downloads: Vec<String>,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pack {
    pub name: String,
    pub version: String,
    pub summary: String,
    pub minecraft: String,
    /// `vanilla`, `fabric`, `quilt`, `forge` or `neoforge`.
    pub loader: String,
    pub loader_version: Option<String>,
    pub files: Vec<PackFile>,
    /// Files the pack lists for servers only, which were left out.
    pub skipped: usize,
}

pub fn parse_index(v: &Value) -> Result<Pack> {
    if v["formatVersion"].as_u64() != Some(1) {
        return Err("This modpack is in a format Nodexity does not know".into());
    }
    if v["game"].as_str() != Some("minecraft") {
        return Err("This modpack is not for Minecraft".into());
    }
    let deps = v["dependencies"].as_object().ok_or("The modpack does not say which Minecraft version it needs")?;
    let minecraft = deps.get("minecraft").and_then(Value::as_str).ok_or("The modpack does not say which Minecraft version it needs")?.to_string();
    let (loader, loader_version) = [("fabric-loader", "fabric"), ("quilt-loader", "quilt"), ("neoforge", "neoforge"), ("forge", "forge")]
        .iter()
        .find_map(|(key, name)| deps.get(*key).and_then(Value::as_str).map(|v| (name.to_string(), Some(v.to_string()))))
        .unwrap_or(("vanilla".into(), None));
    let mut files = Vec::new();
    let mut skipped = 0;
    for f in v["files"].as_array().into_iter().flatten() {
        let path = f["path"].as_str().ok_or("A file in the modpack has no path")?;
        let relative = safe_relative(path).ok_or_else(|| format!("The modpack lists a file outside the game folder ({path}) and was refused"))?;
        if f["env"]["client"].as_str() == Some("unsupported") {
            skipped += 1;
            continue;
        }
        let downloads: Vec<String> = f["downloads"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(String::from)).collect();
        if downloads.is_empty() {
            return Err(format!("{path} has no download address"));
        }
        if let Some(bad) = downloads.iter().find(|d| !modrinth::host_allowed(d)) {
            return Err(format!("The modpack downloads from {}, which is not allowed", crate::http::host_of(bad)));
        }
        let sha1 = f["hashes"]["sha1"].as_str().ok_or_else(|| format!("{path} has no checksum"))?.to_string();
        files.push(PackFile {
            path: relative.to_string_lossy().replace('\\', "/"),
            sha1,
            sha512: f["hashes"]["sha512"].as_str().map(String::from),
            downloads,
            size: f["fileSize"].as_u64().unwrap_or(0),
        });
    }
    let loader_version = loader_version.map(|lv| if loader == "forge" { loaders::forge_full_version(&minecraft, &lv) } else { lv });
    Ok(Pack {
        name: v["name"].as_str().unwrap_or("Modpack").to_string(),
        version: v["versionId"].as_str().unwrap_or("").to_string(),
        summary: v["summary"].as_str().unwrap_or("").to_string(),
        minecraft,
        loader,
        loader_version,
        files,
        skipped,
    })
}

pub fn read_pack(archive: &Path) -> Result<Pack> {
    let file = fs::File::open(archive).map_err(|e| format!("Could not open the modpack: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "That file is not a modpack (.mrpack)".to_string())?;
    let mut text = String::new();
    zip.by_name("modrinth.index.json").map_err(|_| "That file has no modrinth.index.json, so it is not a modpack".to_string())?
        .take(8 << 20).read_to_string(&mut text).map_err(|e| e.to_string())?;
    parse_index(&serde_json::from_str(&text).map_err(|e| format!("The modpack index is damaged: {e}"))?)
}

/// Downloads every listed file into the game folder, checking each hash.
pub fn download_files(pack: &Pack, game_dir: &Path, stop: &AtomicBool, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<()> {
    let items = pack.files.iter().map(|f| Item {
        url: f.downloads[0].clone(),
        path: game_dir.join(&f.path),
        expected: Some(f.sha512.clone().map(Expected::sha512).unwrap_or_else(|| Expected::sha1(f.sha1.clone()))),
        size: (f.size > 0).then_some(f.size),
    }).collect();
    fetch_all(items, stop, false, progress)
}

/// Unpacks `overrides/` then `client-overrides/` into the game folder. Returns how many files.
pub fn extract_overrides(archive: &Path, game_dir: &Path) -> Result<usize> {
    let file = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut count = 0;
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().map_err(|e| e.to_string())?.replace('\\', "/");
            let Some(rest) = name.strip_prefix(prefix) else { continue };
            if entry.is_dir() || rest.is_empty() {
                continue;
            }
            let relative = safe_relative(rest).ok_or_else(|| format!("The modpack contains an unsafe path ({name}) and was refused"))?;
            let target = game_dir.join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn index() -> Value {
        json!({
            "formatVersion": 1, "game": "minecraft", "versionId": "1.2.0", "name": "Made Up Pack", "summary": "for tests",
            "dependencies": { "minecraft": "1.20.1", "fabric-loader": "0.15.0" },
            "files": [
                { "path": "mods/a.jar", "hashes": { "sha1": "aa", "sha512": "bb" }, "env": { "client": "required", "server": "required" },
                  "downloads": ["https://cdn.modrinth.com/data/x/a.jar"], "fileSize": 10 },
                { "path": "mods/server-only.jar", "hashes": { "sha1": "cc" }, "env": { "client": "unsupported", "server": "required" },
                  "downloads": ["https://cdn.modrinth.com/data/x/s.jar"], "fileSize": 5 },
                { "path": "config\\b.toml", "hashes": { "sha1": "dd" }, "downloads": ["https://github.com/u/r/raw/b.toml"], "fileSize": 2 }
            ]
        })
    }

    #[test]
    fn reads_a_pack() {
        let p = parse_index(&index()).unwrap();
        assert_eq!((p.name.as_str(), p.minecraft.as_str(), p.loader.as_str()), ("Made Up Pack", "1.20.1", "fabric"));
        assert_eq!(p.loader_version.as_deref(), Some("0.15.0"));
        assert_eq!(p.files.len(), 2);
        assert_eq!(p.skipped, 1);
        assert_eq!(p.files[1].path, "config/b.toml");
    }

    #[test]
    fn forge_and_neoforge_and_vanilla_packs() {
        let mut i = index();
        i["dependencies"] = json!({ "minecraft": "1.20.1", "forge": "47.2.0" });
        let p = parse_index(&i).unwrap();
        assert_eq!((p.loader.as_str(), p.loader_version.as_deref()), ("forge", Some("1.20.1-47.2.0")));
        i["dependencies"] = json!({ "minecraft": "1.21.1", "neoforge": "21.1.77" });
        let p = parse_index(&i).unwrap();
        assert_eq!((p.loader.as_str(), p.loader_version.as_deref()), ("neoforge", Some("21.1.77")));
        i["dependencies"] = json!({ "minecraft": "1.21.1" });
        assert_eq!(parse_index(&i).unwrap().loader, "vanilla");
    }

    #[test]
    fn refuses_bad_packs() {
        for path in ["../evil.jar", "/abs.jar", "C:/x.jar"] {
            let mut i = index();
            i["files"][0]["path"] = json!(path);
            assert!(parse_index(&i).unwrap_err().contains("outside"), "{path}");
        }
        let mut i = index();
        i["files"][0]["downloads"] = json!(["https://evil.test/a.jar"]);
        assert!(parse_index(&i).unwrap_err().contains("not allowed"));
        let mut i = index();
        i["files"][0]["downloads"] = json!(["http://cdn.modrinth.com/a.jar"]);
        assert!(parse_index(&i).is_err());
        let mut i = index();
        i["files"][0]["hashes"] = json!({});
        assert!(parse_index(&i).unwrap_err().contains("checksum"));
        let mut i = index();
        i["formatVersion"] = json!(2);
        assert!(parse_index(&i).is_err());
        let mut i = index();
        i["game"] = json!("terraria");
        assert!(parse_index(&i).is_err());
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
    fn reads_the_archive_and_unpacks_overrides_in_order() {
        let t = tempfile::tempdir().unwrap();
        let archive = t.path().join("p.mrpack");
        make_zip(&archive, &[
            ("modrinth.index.json", index().to_string().as_bytes()),
            ("overrides/config/x.txt", b"base"), ("overrides/options.txt", b"o"),
            ("client-overrides/config/x.txt", b"client"), ("server-overrides/nope.txt", b"s"),
        ]);
        assert_eq!(read_pack(&archive).unwrap().name, "Made Up Pack");
        let game = t.path().join("game");
        assert_eq!(extract_overrides(&archive, &game).unwrap(), 3);
        assert_eq!(fs::read_to_string(game.join("config/x.txt")).unwrap(), "client");
        assert!(!game.join("nope.txt").exists());
    }

    #[test]
    fn unsafe_override_paths_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let archive = t.path().join("p.mrpack");
        make_zip(&archive, &[("modrinth.index.json", index().to_string().as_bytes()), ("overrides/../../evil.txt", b"x")]);
        assert!(extract_overrides(&archive, &t.path().join("game")).is_err());
        assert!(!t.path().join("evil.txt").exists());
        let not_a_pack = t.path().join("n.zip");
        make_zip(&not_a_pack, &[("a.txt", b"x")]);
        assert!(read_pack(&not_a_pack).is_err());
    }
}
