//! Instances: each one a Minecraft version with a mod loader, its own game folder and settings.
//! Stored as `instances/<id>/instance.json` with the game's files in `instances/<id>/game/`.
use crate::layout::{safe_name, Dirs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io, path::Path, time::{SystemTime, UNIX_EPOCH}};

type Result<T> = std::result::Result<T, String>;

pub const LOADERS: [&str; 5] = ["vanilla", "fabric", "quilt", "forge", "neoforge"];

/// A mod, pack or shader this launcher put in the instance, remembered so it can be updated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Content {
    /// `mod`, `resourcepack` or `shader`.
    pub kind: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub version_number: String,
    /// File name inside the kind's folder (with `.disabled` added while switched off).
    pub file: String,
    pub title: String,
    pub sha512: Option<String>,
    /// Added only because another thing needs it.
    pub dependency: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    /// The version file the game starts from, once it is installed.
    pub version_id: Option<String>,
    pub java_path: Option<String>,
    pub ram_mb: Option<u32>,
    pub jvm_args: String,
    /// Extra arguments for the game itself (after its own), typed by the player.
    pub game_args: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub symbol: Option<String>,
    pub color: Option<String>,
    pub created: u64,
    pub last_played: Option<u64>,
    pub playtime_secs: u64,
    pub content: Vec<Content>,
    /// Modrinth project and version when the instance came from a modpack.
    pub pack_project: Option<String>,
    pub pack_version: Option<String>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn list(dirs: &Dirs) -> Vec<Instance> {
    let mut all: Vec<Instance> = fs::read_dir(dirs.instances()).into_iter().flatten().flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("instance.json")).ok())
        .filter_map(|text| serde_json::from_str(&text).ok())
        .collect();
    // Most recently played first, then the newest.
    all.sort_by(|a, b| b.last_played.unwrap_or(0).cmp(&a.last_played.unwrap_or(0)).then(b.created.cmp(&a.created)));
    all
}

pub fn get(dirs: &Dirs, id: &str) -> Result<Instance> {
    if safe_name(id) != id {
        return Err("That instance does not exist".into());
    }
    let text = fs::read_to_string(dirs.instance(id).join("instance.json")).map_err(|_| "That instance does not exist".to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("The instance file is damaged: {e}"))
}

pub fn save(dirs: &Dirs, instance: &Instance) -> Result<()> {
    let folder = dirs.instance(&instance.id);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let tmp = folder.join("instance.json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(instance).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, folder.join("instance.json")).map_err(|e| e.to_string())
}

/// Reads, changes and saves in one go, so two quick changes cannot undo each other.
pub fn update<T>(dirs: &Dirs, id: &str, change: impl FnOnce(&mut Instance) -> T) -> Result<T> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut instance = get(dirs, id)?;
    let out = change(&mut instance);
    save(dirs, &instance)?;
    Ok(out)
}

fn unique_id(dirs: &Dirs, name: &str) -> String {
    let base = safe_name(name);
    let mut id = base.clone();
    let mut n = 2;
    while dirs.instance(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

pub fn create(dirs: &Dirs, name: &str, mc_version: &str, loader: &str, loader_version: Option<&str>) -> Result<Instance> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the instance a name".into());
    }
    if !LOADERS.contains(&loader) {
        return Err(format!("Unknown mod loader: {loader}"));
    }
    if mc_version.trim().is_empty() {
        return Err("Choose a Minecraft version".into());
    }
    let instance = Instance {
        id: unique_id(dirs, name),
        name: name.into(),
        mc_version: mc_version.into(),
        loader: loader.into(),
        loader_version: loader_version.filter(|v| !v.is_empty()).map(String::from),
        created: now(),
        ..Default::default()
    };
    fs::create_dir_all(dirs.game_dir(&instance.id)).map_err(|e| e.to_string())?;
    save(dirs, &instance)?;
    Ok(instance)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn duplicate(dirs: &Dirs, id: &str) -> Result<Instance> {
    let source = get(dirs, id)?;
    let name = format!("{} copy", source.name);
    let new_id = unique_id(dirs, &name);
    copy_dir(&dirs.instance(id), &dirs.instance(&new_id)).map_err(|e| e.to_string())?;
    let copy = Instance { id: new_id, name, created: now(), last_played: None, playtime_secs: 0, ..source };
    save(dirs, &copy)?;
    Ok(copy)
}

pub fn delete(dirs: &Dirs, id: &str) -> Result<()> {
    get(dirs, id)?;
    fs::remove_dir_all(dirs.instance(id)).map_err(|e| e.to_string())
}

/// Applies the settings the screens may change; anything else in `changes` is ignored.
pub fn apply_changes(instance: &mut Instance, changes: &Value) {
    let text = |k: &str| changes[k].as_str().map(|s| s.trim().to_string());
    if let Some(name) = text("name").filter(|n| !n.is_empty()) {
        instance.name = name;
    }
    if let Some(p) = text("javaPath") {
        instance.java_path = (!p.is_empty()).then_some(p);
    }
    if let Some(j) = changes["jvmArgs"].as_str() {
        instance.jvm_args = j.trim().to_string();
    }
    if let Some(g) = changes["gameArgs"].as_str() {
        instance.game_args = g.trim().to_string();
    }
    for (key, slot) in [("symbol", &mut instance.symbol), ("color", &mut instance.color)] {
        if let Some(v) = text(key) {
            *slot = (!v.is_empty()).then_some(v);
        }
    }
    let number = |k: &str| -> Option<Option<u32>> {
        match &changes[k] {
            Value::Null if changes.get(k).is_some() => Some(None),
            Value::Number(n) => n.as_u64().filter(|n| *n > 0 && *n < 1_000_000).map(|n| Some(n as u32)),
            _ => None,
        }
    };
    if let Some(v) = number("ramMb") {
        instance.ram_mb = v.map(|m| m.clamp(512, 262_144));
    }
    if let Some(v) = number("width") {
        instance.width = v;
    }
    if let Some(v) = number("height") {
        instance.height = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let t = tempfile::tempdir().unwrap();
        let d = Dirs::new(t.path());
        (t, d)
    }

    #[test]
    fn create_list_update_duplicate_delete() {
        let (_t, d) = dirs();
        let a = create(&d, "My Survival", "1.20.1", "fabric", Some("0.15.0")).unwrap();
        let b = create(&d, "My Survival", "1.20.1", "vanilla", None).unwrap();
        assert_eq!((a.id.as_str(), b.id.as_str()), ("My Survival", "My Survival-2"));
        assert!(d.game_dir(&a.id).is_dir());
        assert_eq!(list(&d).len(), 2);
        update(&d, &a.id, |i| apply_changes(i, &json!({ "name": "Renamed", "ramMb": 6000, "width": 1280, "height": 720, "javaPath": "", "evil": 1 }))).unwrap();
        let a2 = get(&d, &a.id).unwrap();
        assert_eq!((a2.name.as_str(), a2.ram_mb, a2.width), ("Renamed", Some(6000), Some(1280)));
        fs::write(d.game_dir(&a.id).join("options.txt"), "x").unwrap();
        let c = duplicate(&d, &a.id).unwrap();
        assert!(d.game_dir(&c.id).join("options.txt").is_file());
        assert_eq!(c.name, "Renamed copy");
        delete(&d, &c.id).unwrap();
        assert!(get(&d, &c.id).is_err());
        assert!(get(&d, "../x").is_err(), "an id cannot leave the folder");
    }

    #[test]
    fn refuses_bad_input() {
        let (_t, d) = dirs();
        assert!(create(&d, " ", "1.20.1", "vanilla", None).is_err());
        assert!(create(&d, "x", "1.20.1", "optifine", None).is_err());
        assert!(create(&d, "x", "", "vanilla", None).is_err());
    }

    #[test]
    fn memory_is_kept_sane() {
        let mut i = Instance::default();
        apply_changes(&mut i, &json!({ "ramMb": 8 }));
        assert_eq!(i.ram_mb, Some(512));
        apply_changes(&mut i, &json!({ "ramMb": null }));
        assert_eq!(i.ram_mb, None);
    }
}
