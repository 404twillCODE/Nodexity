//! What is inside an instance's folders: files the launcher installed, files the player dropped in
//! by hand, worlds, `.mrpack` export, and looking files up on Modrinth by their hash.
use crate::{
    hash::{hash_file, Algo},
    instances::{self, Content, Instance},
    layout::{safe_name, Dirs},
    modrinth,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

type Result<T> = std::result::Result<T, String>;

const KINDS: [(&str, &str); 3] = [("mod", "mods"), ("resourcepack", "resourcepacks"), ("shader", "shaderpacks")];

/// The only folders of a game folder that go into an exported pack. Everything else stays out, because
/// other folders can hold account files (some mods keep sign-in tokens there), server addresses or maps.
const EXPORTED_FOLDERS: [&str; 7] = ["config", "defaultconfigs", "kubejs", "scripts", "datapacks", "resources", "patchouli_books"];
/// And the only loose files.
const EXPORTED_FILES: [&str; 3] = ["options.txt", "optionsshaders.txt", "servers.dat"];

fn plain_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') || n.ends_with(".disabled"))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// The launcher's own records, then files found in the folders that it did not install.
pub fn all_content(dirs: &Dirs, instance: &Instance) -> Vec<Value> {
    let mut out: Vec<Value> = instance.content.iter().filter_map(|c| serde_json::to_value(c).ok()).collect();
    for (kind, folder) in KINDS {
        for file in plain_files(&dirs.game_dir(&instance.id).join(folder)) {
            if instance.content.iter().any(|c| c.kind == kind && c.file == file) {
                continue;
            }
            let title = file.trim_end_matches(".disabled").trim_end_matches(".jar").trim_end_matches(".zip").to_string();
            out.push(json!({ "kind": kind, "file": file, "title": title, "versionNumber": "", "dependency": false, "untracked": true }));
        }
    }
    out
}

fn sha_pair(path: &Path) -> Option<(String, String)> {
    Some((hash_file(Algo::Sha1, path).ok()?, hash_file(Algo::Sha512, path).ok()?))
}

/// Looks every file up on Modrinth by hash, so that what was dropped in or came with a pack gets its
/// real name and can be checked for updates. Returns how many files were recognised.
pub fn identify(dirs: &Dirs, id: &str) -> Result<usize> {
    let instance = instances::get(dirs, id)?;
    let game = dirs.game_dir(id);
    // (kind, file, sha1, sha512) for files that have no project yet.
    let mut todo = Vec::new();
    for (kind, folder) in KINDS {
        for file in plain_files(&game.join(folder)) {
            let known = instance.content.iter().any(|c| c.kind == kind && c.file == file && c.project_id.is_some() && c.sha512.is_some());
            if !known {
                if let Some((sha1, sha512)) = sha_pair(&game.join(folder).join(&file)) {
                    todo.push((kind, file, sha1, sha512));
                }
            }
        }
    }
    let mut found = 0;
    for chunk in todo.chunks(300) {
        let reply = modrinth::identify(&chunk.iter().map(|t| t.3.clone()).collect::<Vec<_>>(), "sha512")?;
        let projects: Vec<String> = reply.values().filter_map(|v| v["project_id"].as_str().map(String::from)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let titles = modrinth::project_titles(&projects).unwrap_or_default();
        instances::update(dirs, id, |i| {
            for (kind, file, _sha1, sha512) in chunk {
                let Some(v) = reply.get(sha512) else { continue };
                let (Some(pid), Some(vid)) = (v["project_id"].as_str(), v["id"].as_str()) else { continue };
                found += 1;
                let title = titles.get(pid).cloned().unwrap_or_else(|| file.clone());
                let number = v["version_number"].as_str().unwrap_or("").to_string();
                match i.content.iter_mut().find(|c| c.kind == *kind && c.file == *file) {
                    Some(c) => {
                        c.project_id = Some(pid.into());
                        c.version_id = Some(vid.into());
                        c.version_number = number;
                        c.sha512 = Some(sha512.clone());
                        c.title = title;
                    }
                    None => i.content.push(Content {
                        kind: (*kind).into(), project_id: Some(pid.into()), version_id: Some(vid.into()), version_number: number,
                        file: file.clone(), title, sha512: Some(sha512.clone()), dependency: false,
                    }),
                }
            }
        })?;
    }
    Ok(found)
}

// ---- worlds ------------------------------------------------------------------------------------

fn folder_size(dir: &Path, budget: &mut u32) -> u64 {
    let mut total = 0;
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            total += folder_size(&e.path(), budget);
        } else if t.is_file() {
            total += e.metadata().map_or(0, |m| m.len());
        }
    }
    total
}

/// The saved worlds: folder name, size and when they were last played.
pub fn worlds(dirs: &Dirs, id: &str) -> Vec<Value> {
    let mut out: Vec<(u64, Value)> = fs::read_dir(dirs.game_dir(id).join("saves")).into_iter().flatten().flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let modified = e.path().join("level.dat").metadata().and_then(|m| m.modified()).ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            let mut budget = 50_000;
            let size = folder_size(&e.path(), &mut budget);
            Some((modified, json!({ "name": name, "size": size, "modified": modified })))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, v)| v).collect()
}

/// Deletes one world folder. The name must be one folder name inside `saves`.
pub fn delete_world(dirs: &Dirs, id: &str, name: &str) -> Result<()> {
    if name.is_empty() || name.contains(['/', '\\', ':', '\0']) || name.starts_with('.') {
        return Err("That is not a world name".into());
    }
    let path = dirs.game_dir(id).join("saves").join(name);
    if !path.join("level.dat").is_file() {
        return Err("That world is not there".into());
    }
    fs::remove_dir_all(&path).map_err(|e| format!("Could not delete the world: {e}"))
}

// ---- export ------------------------------------------------------------------------------------

pub struct Exported {
    pub path: PathBuf,
    /// Files listed by address (anyone can download them from Modrinth).
    pub listed: usize,
    /// Files copied into the pack itself.
    pub bundled: usize,
}

fn loader_key(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" => Some("fabric-loader"),
        "quilt" => Some("quilt-loader"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

fn add_dir(z: &mut zip::ZipWriter<fs::File>, root: &Path, dir: &Path, prefix: &str, count: &mut usize) -> Result<()> {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for e in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let rel = e.path().strip_prefix(root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        if t.is_dir() {
            add_dir(z, root, &e.path(), prefix, count)?;
        } else if t.is_file() {
            z.start_file(format!("{prefix}/{rel}"), opts).map_err(|e| e.to_string())?;
            let mut f = fs::File::open(e.path()).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, z).map_err(|e| e.to_string())?;
            *count += 1;
        }
    }
    Ok(())
}

/// Writes `<instance>/exports/<name>-<version>.mrpack`: files Modrinth knows by hash are listed by
/// address, everything else the player added is bundled. Saves, logs and crash reports are left out.
pub fn export_mrpack(dirs: &Dirs, id: &str, name: &str, version: &str) -> Result<Exported> {
    let instance = instances::get(dirs, id)?;
    let game = dirs.game_dir(id);
    let mut entries: Vec<(String, String, String, Value)> = Vec::new(); // (path, sha1, sha512, size)
    let mut unknown: Vec<String> = Vec::new();
    let mut hashed = Vec::new();
    for (_, folder) in KINDS {
        for file in plain_files(&game.join(folder)) {
            if let Some((sha1, sha512)) = sha_pair(&game.join(folder).join(&file)) {
                hashed.push((format!("{folder}/{file}"), sha1, sha512));
            }
        }
    }
    let mut known = std::collections::HashMap::new();
    for chunk in hashed.chunks(300) {
        known.extend(modrinth::identify(&chunk.iter().map(|h| h.1.clone()).collect::<Vec<_>>(), "sha1")?);
    }
    let mut files = Vec::new();
    for (path, sha1, sha512) in &hashed {
        let url = known.get(sha1).and_then(|v| v["files"].as_array()).and_then(|fs| fs.iter().find(|f| f["hashes"]["sha1"] == *sha1)).and_then(|f| {
            let u = f["url"].as_str()?;
            modrinth::host_allowed(u).then(|| (u.to_string(), f["size"].as_u64().unwrap_or(0)))
        });
        match url {
            Some((url, size)) => {
                entries.push((path.clone(), sha1.clone(), sha512.clone(), json!(size)));
                files.push(json!({
                    "path": path, "hashes": { "sha1": sha1, "sha512": sha512 }, "downloads": [url], "fileSize": size,
                    "env": { "client": "required", "server": "required" },
                }));
            }
            None => unknown.push(path.clone()),
        }
    }
    let mut dependencies = serde_json::Map::new();
    dependencies.insert("minecraft".into(), json!(instance.mc_version));
    if let (Some(key), Some(v)) = (loader_key(&instance.loader), &instance.loader_version) {
        let v = v.strip_prefix(&format!("{}-", instance.mc_version)).unwrap_or(v);
        dependencies.insert(key.into(), json!(v));
    }
    let index = json!({
        "formatVersion": 1, "game": "minecraft", "versionId": version, "name": name,
        "summary": format!("{} on Minecraft {}", instance.name, instance.mc_version),
        "files": files, "dependencies": dependencies,
    });
    let out_dir = dirs.instance(id).join("exports");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let target = out_dir.join(format!("{}-{}.mrpack", safe_name(name), safe_name(version)));
    let part = target.with_extension("mrpack.part");
    let file = fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file("modrinth.index.json", opts).map_err(|e| e.to_string())?;
    z.write_all(serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())?;
    let mut bundled = 0;
    for path in &unknown {
        z.start_file(format!("overrides/{path}"), opts).map_err(|e| e.to_string())?;
        let mut f = fs::File::open(game.join(path)).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut z).map_err(|e| e.to_string())?;
        bundled += 1;
    }
    for e in fs::read_dir(&game).map_err(|e| e.to_string())?.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let n = e.file_name().to_string_lossy().to_string();
        if t.is_dir() && EXPORTED_FOLDERS.contains(&n.as_str()) {
            add_dir(&mut z, &game, &e.path(), "overrides", &mut bundled)?;
        } else if t.is_file() && EXPORTED_FILES.contains(&n.as_str()) {
            z.start_file(format!("overrides/{n}"), opts).map_err(|e| e.to_string())?;
            let mut f = fs::File::open(e.path()).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut z).map_err(|e| e.to_string())?;
            bundled += 1;
        }
    }
    z.finish().map_err(|e| e.to_string())?;
    fs::rename(&part, &target).map_err(|e| e.to_string())?;
    Ok(Exported { path: target, listed: entries.len(), bundled })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Dirs, Instance) {
        let dir = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(dir.path());
        let i = instances::create(&dirs, "Test", "1.20.1", "vanilla", None).unwrap();
        (dir, dirs, i)
    }

    #[test]
    fn hand_added_files_are_listed_as_untracked() {
        let (_d, dirs, i) = setup();
        let mods = dirs.game_dir(&i.id).join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("cool-mod.jar"), b"x").unwrap();
        fs::write(mods.join("off.jar.disabled"), b"x").unwrap();
        let all = all_content(&dirs, &i);
        assert_eq!(all.len(), 2);
        assert!(all.iter().all(|c| c["untracked"] == true && c["kind"] == "mod"));
        assert!(all.iter().any(|c| c["title"] == "cool-mod") && all.iter().any(|c| c["title"] == "off"));
    }

    #[test]
    fn export_leaves_out_account_files_and_other_folders() {
        let (_d, dirs, i) = setup();
        let game = dirs.game_dir(&i.id);
        for (path, bytes) in [("essential/microsoft_accounts.json", "token"), ("XaeroWaypoints/a.txt", "x"), ("config/ok.toml", "fine"), ("options.txt", "o"), ("saves/W/level.dat", "w"), (".hidden/x", "x")] {
            let p = game.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, bytes).unwrap();
        }
        // Nothing in the mods folders, so no network is needed.
        let done = export_mrpack(&dirs, &i.id, "T", "1").unwrap();
        let mut zip = zip::ZipArchive::new(fs::File::open(&done.path).unwrap()).unwrap();
        let names: Vec<String> = (0..zip.len()).map(|n| zip.by_index(n).unwrap().name().unwrap().to_string()).collect();
        assert!(names.contains(&"overrides/config/ok.toml".to_string()) && names.contains(&"overrides/options.txt".to_string()), "{names:?}");
        assert!(!names.iter().any(|n| n.contains("essential") || n.contains("Xaero") || n.contains("saves") || n.contains("hidden")), "{names:?}");
    }

    #[test]
    fn worlds_need_a_level_file_and_are_newest_first() {
        let (_d, dirs, i) = setup();
        let saves = dirs.game_dir(&i.id).join("saves");
        fs::create_dir_all(saves.join("World A")).unwrap();
        fs::write(saves.join("World A").join("level.dat"), b"12345").unwrap();
        fs::create_dir_all(saves.join("not a world")).unwrap();
        let w = worlds(&dirs, &i.id);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0]["name"], "World A");
        assert_eq!(w[0]["size"], 5);
    }

    #[test]
    fn deleting_a_world_refuses_paths() {
        let (_d, dirs, i) = setup();
        let saves = dirs.game_dir(&i.id).join("saves");
        fs::create_dir_all(saves.join("W")).unwrap();
        fs::write(saves.join("W").join("level.dat"), b"1").unwrap();
        assert!(delete_world(&dirs, &i.id, "../W").is_err());
        assert!(delete_world(&dirs, &i.id, "..").is_err());
        assert!(delete_world(&dirs, &i.id, "").is_err());
        delete_world(&dirs, &i.id, "W").unwrap();
        assert!(!saves.join("W").exists());
        assert!(delete_world(&dirs, &i.id, "W").is_err());
    }
}
