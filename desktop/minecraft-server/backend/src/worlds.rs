//! Worlds: create, switch, rename, delete, back up and restore.
//!
//! Paper keeps one world in up to three folders (`name`, `name_nether`, `name_the_end`), so every
//! action here treats them as one. Callers must make sure the server is stopped first.
use crate::{
    config::Store,
    files::{folder_size, modified, replace, reply, server_dir, text, update_properties},
    process::valid_name,
    servers::copy_folder,
};
use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{json, Map, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;

const DIMENSIONS: [&str; 2] = ["_nether", "_the_end"];
/// Folders an interrupted restore can leave behind. One may be the only copy of a world.
const LEFTOVERS: [&str; 2] = [".replaced", ".restoring"];

fn leftover(name: &str) -> bool {
    LEFTOVERS.iter().any(|l| name.ends_with(l))
}
const STAMP: &str = "%Y%m%d-%H%M%S";
/// Folders a server uses for other things, plus names Windows will not create.
const TAKEN: [&str; 30] = [
    "plugins", "mods", "logs", "config", "libraries", "versions", "cache", "crash-reports",
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
    "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// A name for a new or renamed world: safe as a folder on every system and in `server.properties`.
fn new_name(name: &str) -> Result<()> {
    let lower = name.to_ascii_lowercase();
    if name.is_empty() || name.len() > 48 || name.trim() != name
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || " _-".contains(c))
    {
        return Err("Use up to 48 letters, numbers, spaces, - or _".into());
    }
    if name.starts_with('_') || TAKEN.contains(&lower.as_str()) || DIMENSIONS.iter().any(|d| lower.ends_with(d)) {
        return Err(format!("\"{name}\" is reserved. Choose another name."));
    }
    Ok(())
}

fn existing_name(name: &str) -> Result<()> {
    if valid_name(name) { Ok(()) } else { Err("Invalid world name".into()) }
}

fn is_world(folder: &Path) -> bool {
    folder.join("level.dat").is_file()
}

/// The world's folders that exist inside `base`.
fn set_in(base: &Path, world: &str) -> Vec<String> {
    std::iter::once(world.to_string())
        .chain(DIMENSIONS.iter().map(|d| format!("{world}{d}")))
        .filter(|n| base.join(n).is_dir())
        .collect()
}

/// Whether any entry already uses one of the world's folder names, ignoring case.
fn clashes(server: &Path, world: &str, except: &[String]) -> bool {
    let wanted: Vec<String> = std::iter::once(String::new())
        .chain(DIMENSIONS.iter().map(|d| d.to_string()))
        .map(|d| format!("{world}{d}").to_lowercase())
        .collect();
    fs::read_dir(server).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .any(|n| !except.contains(&n) && wanted.contains(&n.to_lowercase()))
}

/// The world the server loads on its next start, spelled like its folder. Windows and Mac load
/// `world` for `level-name=World`, so the two must be treated as the same there.
fn active(server: &Path) -> String {
    let named = level_name(server);
    // Exists only on a file system that ignores case, or under this exact spelling.
    if !server.join(&named).is_dir() {
        return named;
    }
    folder_spelling(server, &named)
}

fn folder_spelling(server: &Path, named: &str) -> String {
    let names: Vec<String> = fs::read_dir(server).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    if names.iter().any(|n| n == named) {
        return named.to_string();
    }
    names.into_iter().find(|n| n.to_lowercase() == named.to_lowercase()).unwrap_or_else(|| named.to_string())
}

fn level_name(server: &Path) -> String {
    fs::read_to_string(server.join("server.properties")).ok()
        .and_then(|p| p.lines().find_map(|l| l.trim().strip_prefix("level-name=").map(|v| v.trim().to_string())))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "world".into())
}

fn set_properties(store: &Store, server: &str, changes: Value) -> Result<()> {
    let file = server_dir(store, server)?.join("server.properties");
    if !file.exists() {
        replace(&file, b"")?;
    }
    let changes: Map<String, Value> = changes.as_object().cloned().unwrap_or_default();
    let result = update_properties(store, server, &changes);
    match result["success"] == true {
        true => Ok(()),
        false => Err(result["error"].as_str().unwrap_or("Could not save server.properties").into()),
    }
}

fn backups_root(store: &Store, server: &str) -> Result<PathBuf> {
    if !valid_name(server) {
        return Err("Invalid server name".into());
    }
    let settings = store.app_settings().map_err(text)?;
    let root = settings["backupsDirectory"].as_str().filter(|d| !d.is_empty())
        .map_or_else(|| store.dir.join("backups"), PathBuf::from);
    // Kept apart from automatic backups, which are pruned by date.
    Ok(root.join(server).join("manual-worlds"))
}

pub fn list(store: &Store, server: &str) -> Value {
    reply((|| {
        let folder = server_dir(store, server)?;
        let current = active(&folder);
        let mut names: Vec<String> = fs::read_dir(&folder).map_err(text)?.flatten()
            .filter(|e| is_world(&e.path()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        let unfinished: Vec<String> = fs::read_dir(&folder).map_err(text)?.flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| leftover(n))
            .collect();
        names.retain(|n| !leftover(n));
        let all = names.clone();
        // A dimension folder belongs to its world when that world is there.
        names.retain(|n| !DIMENSIONS.iter().any(|d| n.strip_suffix(d).is_some_and(|base| all.iter().any(|a| a == base))));
        names.sort_by_key(|n| (*n != current, n.to_lowercase()));
        let mut worlds: Vec<Value> = names.iter().map(|name| {
            let folders = set_in(&folder, name);
            let size: u64 = folders.iter().map(|f| folder_size(&folder.join(f))).sum();
            let when = fs::metadata(folder.join(name)).map(|m| modified(&m)).unwrap_or_default();
            json!({ "name": name, "folders": folders, "size": size, "modified": when, "active": *name == current, "generated": true })
        }).collect();
        // A world just created or switched to is only made when the server next starts.
        if !names.contains(&current) {
            worlds.insert(0, json!({ "name": current, "folders": [], "size": 0, "modified": "", "active": true, "generated": false }));
        }
        Ok(json!({ "worlds": worlds, "unfinished": unfinished }))
    })())
}

/// Points the server at a world that does not exist yet; the server generates it on its next start.
pub fn create(store: &Store, server: &str, world: &str, seed: &str) -> Value {
    reply((|| {
        new_name(world)?;
        let folder = server_dir(store, server)?;
        if !folder.is_dir() {
            return Err("Server directory not found".into());
        }
        if clashes(&folder, world, &[]) {
            return Err(format!("\"{world}\" already exists"));
        }
        set_properties(store, server, json!({ "level-name": world, "level-seed": seed.trim() }))?;
        Ok(json!({}))
    })())
}

pub fn switch(store: &Store, server: &str, world: &str) -> Value {
    reply((|| {
        existing_name(world)?;
        if !is_world(&server_dir(store, server)?.join(world)) {
            return Err("That world does not exist".into());
        }
        set_properties(store, server, json!({ "level-name": world }))?;
        Ok(json!({}))
    })())
}

pub fn rename(store: &Store, server: &str, world: &str, to: &str) -> Value {
    reply((|| {
        existing_name(world)?;
        new_name(to)?;
        let folder = server_dir(store, server)?;
        if !is_world(&folder.join(world)) {
            return Err("That world does not exist".into());
        }
        let folders = set_in(&folder, world);
        if world == to || clashes(&folder, to, &folders) {
            return Err(format!("\"{to}\" already exists"));
        }
        let was_active = active(&folder) == world;
        let moves: Vec<(PathBuf, PathBuf)> = folders.iter()
            .map(|f| (folder.join(f), folder.join(format!("{to}{}", &f[world.len()..]))))
            .collect();
        move_all(&moves)?;
        if was_active {
            if let Err(e) = set_properties(store, server, json!({ "level-name": to })) {
                undo(&moves);
                return Err(e);
            }
        }
        move_backups(store, server, world, to);
        Ok(json!({}))
    })())
}

/// Keeps a renamed world's backups with it, so restoring one cannot land on a different world
/// that later takes the old name. A backup that cannot be moved simply stays where it was.
fn move_backups(store: &Store, server: &str, world: &str, to: &str) {
    let Ok(root) = backups_root(store, server) else { return };
    let (old, new) = (root.join(world), root.join(to));
    if !old.is_dir() || (new.exists() && !world.eq_ignore_ascii_case(to)) {
        return;
    }
    if fs::rename(&old, &new).is_err() {
        return;
    }
    // Inside each backup the folders carry the world's name too.
    for backup in fs::read_dir(&new).into_iter().flatten().flatten().map(|e| e.path()) {
        for folder in set_in(&backup, world) {
            let _ = fs::rename(backup.join(&folder), backup.join(format!("{to}{}", &folder[world.len()..])));
        }
    }
}

fn undo(moves: &[(PathBuf, PathBuf)]) {
    for (from, to) in moves.iter().rev() {
        let _ = fs::rename(to, from);
    }
}

/// Renames everything or nothing.
fn move_all(moves: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (i, (from, to)) in moves.iter().enumerate() {
        if let Err(e) = fs::rename(from, to) {
            undo(&moves[..i]);
            return Err(e.to_string());
        }
    }
    Ok(())
}

pub fn delete(store: &Store, server: &str, world: &str) -> Value {
    reply((|| {
        existing_name(world)?;
        let folder = server_dir(store, server)?;
        if !is_world(&folder.join(world)) {
            return Err("Not a valid world directory (no level.dat found).".into());
        }
        for part in set_in(&folder, world) {
            fs::remove_dir_all(folder.join(part)).map_err(text)?;
        }
        Ok(json!({}))
    })())
}

pub fn back_up(store: &Store, server: &str, world: &str) -> Value {
    reply((|| {
        existing_name(world)?;
        let source = server_dir(store, server)?;
        if !is_world(&source.join(world)) {
            return Err("That world does not exist".into());
        }
        let folder = backups_root(store, server)?.join(world);
        fs::create_dir_all(&folder).map_err(text)?;
        if folder.canonicalize().map_err(text)?.starts_with(source.canonicalize().map_err(text)?) {
            return Err("The backups folder is inside the server folder".into());
        }
        let stamp = Local::now().format(STAMP).to_string();
        let mut id = stamp.clone();
        let mut extra = 1;
        while folder.join(&id).exists() {
            extra += 1;
            id = format!("{stamp}-{extra}");
        }
        // Copied under another name so a half-finished backup is never offered.
        let part = folder.join(format!("{id}.part"));
        let copied = set_in(&source, world).iter()
            .try_for_each(|f| copy_folder(&source.join(f), &part.join(f)))
            .and_then(|()| fs::rename(&part, folder.join(&id)));
        if let Err(e) = copied {
            let _ = fs::remove_dir_all(&part);
            return Err(e.to_string());
        }
        Ok(json!({ "id": id }))
    })())
}

/// `20260102-030405` or `20260102-030405-2`.
fn stamp_of(id: &str) -> Option<NaiveDateTime> {
    let (stamp, rest) = id.split_at_checked(15)?;
    let numbered = rest.is_empty() || rest.strip_prefix('-').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    numbered.then(|| NaiveDateTime::parse_from_str(stamp, STAMP).ok()).flatten()
}

/// The folder of one backup, refusing ids and names that did not come from `backups`.
fn backup_folder(store: &Store, server: &str, world: &str, id: &str) -> Result<PathBuf> {
    existing_name(world)?;
    stamp_of(id).ok_or("Invalid backup")?;
    let folder = backups_root(store, server)?.join(world).join(id);
    if !is_world(&folder.join(world)) {
        return Err("That backup is missing or incomplete".into());
    }
    Ok(folder)
}

/// Every manual world backup of the server, newest first.
pub fn backups(store: &Store, server: &str) -> Value {
    reply((|| {
        let mut found = Vec::new();
        for world in fs::read_dir(backups_root(store, server)?).into_iter().flatten().flatten() {
            let name = world.file_name().to_string_lossy().into_owned();
            for backup in fs::read_dir(world.path()).into_iter().flatten().flatten() {
                let id = backup.file_name().to_string_lossy().into_owned();
                let Some(when) = stamp_of(&id).and_then(|w| Local.from_local_datetime(&w).earliest()) else { continue };
                found.push(json!({ "world": name, "id": id, "size": folder_size(&backup.path()), "created": when.to_rfc3339() }));
            }
        }
        found.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
        Ok(json!({ "backups": found }))
    })())
}

/// Replaces the world with the backup. The current folders are only removed once the copy is in place.
pub fn restore(store: &Store, server: &str, world: &str, id: &str) -> Value {
    reply((|| {
        let backup = backup_folder(store, server, world, id)?;
        let target = server_dir(store, server)?;
        if !target.is_dir() {
            return Err("Server directory not found".into());
        }
        let incoming = set_in(&backup, world);
        let staged: Vec<PathBuf> = incoming.iter().map(|f| target.join(format!("{f}.restoring"))).collect();
        let old: Vec<PathBuf> = set_in(&target, world).iter().map(|f| target.join(format!("{f}.replaced"))).collect();
        // Never remove something already there under these names: it may be the only copy left.
        if staged.iter().chain(&old).any(|p| p.exists()) {
            return Err("Folders from an unfinished restore are in the server folder (.restoring or .replaced). Check them first.".into());
        }
        let result = (|| {
            for (name, to) in incoming.iter().zip(&staged) {
                copy_folder(&backup.join(name), to).map_err(text)?;
            }
            let mut moves: Vec<(PathBuf, PathBuf)> = set_in(&target, world).iter()
                .map(|f| (target.join(f), target.join(format!("{f}.replaced"))))
                .collect();
            moves.extend(incoming.iter().zip(&staged).map(|(name, from)| (from.clone(), target.join(name))));
            move_all(&moves)
        })();
        for path in &staged {
            let _ = fs::remove_dir_all(path);
        }
        result?;
        for path in &old {
            let _ = fs::remove_dir_all(path);
        }
        Ok(json!({}))
    })())
}

pub fn delete_backup(store: &Store, server: &str, world: &str, id: &str) -> Value {
    reply((|| {
        fs::remove_dir_all(backup_folder(store, server, world, id)?).map_err(text)?;
        Ok(json!({}))
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Store, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        let server = store.servers_dir().unwrap().join("alpha");
        for world in ["world", "world_nether", "world_the_end"] {
            fs::create_dir_all(server.join(world).join("region")).unwrap();
            fs::write(server.join(world).join("level.dat"), world).unwrap();
        }
        fs::write(server.join("server.properties"), "motd=hi\nlevel-name=world\n").unwrap();
        (t, store, server)
    }

    fn ok(v: Value) -> Value {
        assert_eq!(v["success"], true, "{v}");
        v
    }

    fn refused(v: Value) {
        assert_eq!(v["success"], false, "{v}");
    }

    #[test]
    fn three_folders_are_one_world() {
        let (_t, store, server) = setup();
        let listed = ok(list(&store, "alpha"));
        assert_eq!(listed["worlds"].as_array().unwrap().len(), 1);
        assert_eq!(listed["worlds"][0]["folders"].as_array().unwrap().len(), 3);
        assert_eq!(listed["worlds"][0]["active"], true);
        ok(delete(&store, "alpha", "world"));
        assert!(!server.join("world_nether").exists() && !server.join("world_the_end").exists());
    }

    #[test]
    fn creates_switches_and_renames() {
        let (_t, store, server) = setup();
        ok(create(&store, "alpha", "sky", " 42 "));
        let properties = fs::read_to_string(server.join("server.properties")).unwrap();
        assert!(properties.contains("level-name=sky") && properties.contains("level-seed=42") && properties.contains("motd=hi"));
        assert_eq!(ok(list(&store, "alpha"))["worlds"][0]["generated"], false);
        ok(switch(&store, "alpha", "world"));
        ok(rename(&store, "alpha", "world", "Old Home"));
        assert!(server.join("Old Home_the_end/level.dat").is_file() && !server.join("world").exists());
        assert_eq!(active(&server), "Old Home");
        ok(rename(&store, "alpha", "Old Home", "old home"));
        assert_eq!(active(&server), "old home");
    }

    #[test]
    fn refuses_bad_names_and_clashes() {
        let (_t, store, server) = setup();
        for bad in ["", "..", "a/b", "plugins", "CON", "x_nether", " pad", "dot.", "_x", "WORLD"] {
            refused(create(&store, "alpha", bad, ""));
        }
        refused(switch(&store, "alpha", "missing"));
        fs::create_dir_all(server.join("taken_nether")).unwrap();
        refused(rename(&store, "alpha", "world", "taken"));
        assert!(server.join("world/level.dat").is_file());
        refused(delete(&store, "alpha", "../alpha"));
    }

    #[test]
    fn backs_up_and_restores_every_folder() {
        let (t, store, server) = setup();
        let id = ok(back_up(&store, "alpha", "world"))["id"].as_str().unwrap().to_string();
        let second = ok(back_up(&store, "alpha", "world"))["id"].as_str().unwrap().to_string();
        assert_ne!(id, second);
        assert!(t.path().join("backups/alpha/manual-worlds/world").join(&id).join("world_nether/level.dat").is_file());
        fs::write(server.join("world/level.dat"), "changed").unwrap();
        fs::write(server.join("world/new-file"), "x").unwrap();
        fs::remove_dir_all(server.join("world_the_end")).unwrap();
        ok(restore(&store, "alpha", "world", &id));
        assert_eq!(fs::read_to_string(server.join("world/level.dat")).unwrap(), "world");
        assert!(!server.join("world/new-file").exists() && server.join("world_the_end/level.dat").is_file());
        assert!(fs::read_dir(&server).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains('.') || e.path().is_file()));
        assert_eq!(ok(backups(&store, "alpha"))["backups"].as_array().unwrap().len(), 2);
        // A deleted world comes back too.
        ok(delete(&store, "alpha", "world"));
        ok(restore(&store, "alpha", "world", &second));
        assert!(server.join("world/level.dat").is_file());
        for bad in ["..", "20200101-000000", "20200101-000000/..", "x"] {
            refused(restore(&store, "alpha", "world", bad));
            refused(delete_backup(&store, "alpha", "world", bad));
        }
        ok(delete_backup(&store, "alpha", "world", &id));
        assert_eq!(ok(backups(&store, "alpha"))["backups"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn backups_follow_a_rename() {
        let (_t, store, server) = setup();
        let id = ok(back_up(&store, "alpha", "world"))["id"].as_str().unwrap().to_string();
        ok(rename(&store, "alpha", "world", "home"));
        assert_eq!(ok(backups(&store, "alpha"))["backups"][0]["world"], "home");
        ok(restore(&store, "alpha", "home", &id));
        assert!(server.join("home_nether/level.dat").is_file() && !server.join("world").exists());
    }

    #[test]
    fn matches_level_name_to_the_folder_whatever_its_case() {
        let (_t, _store, server) = setup();
        assert_eq!(folder_spelling(&server, "World"), "world");
        assert_eq!(folder_spelling(&server, "other"), "other");
    }

    #[test]
    fn an_interrupted_restore_is_reported_not_listed() {
        let (_t, store, server) = setup();
        fs::rename(server.join("world"), server.join("world.replaced")).unwrap();
        let listed = ok(list(&store, "alpha"));
        assert_eq!(listed["unfinished"], json!(["world.replaced"]));
        assert!(listed["worlds"].as_array().unwrap().iter().all(|w| w["name"] != "world.replaced"));
    }

    #[test]
    fn restore_leaves_leftovers_alone() {
        let (_t, store, server) = setup();
        let id = ok(back_up(&store, "alpha", "world"))["id"].as_str().unwrap().to_string();
        fs::create_dir_all(server.join("world.replaced")).unwrap();
        refused(restore(&store, "alpha", "world", &id));
        assert!(server.join("world.replaced").is_dir() && server.join("world/level.dat").is_file());
    }
}
