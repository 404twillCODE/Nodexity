//! Same files and formats as the Electron app's `config.js`: both can share one data folder.
use serde_json::{json, Map, Value};
use std::{env, fs, io, path::PathBuf, sync::Mutex};

pub struct Store {
    pub dir: PathBuf,
    /// Serialises read-change-write cycles: process threads and commands both save.
    lock: Mutex<()>,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), lock: Mutex::new(()) }
    }

    /// `NODEXITY_DATA_DIR` (or the old `HEXNODE_DATA_DIR`), else the per-OS default.
    pub fn from_env() -> Self {
        let set = |k: &str| env::var_os(k).filter(|v| !v.is_empty());
        if let Some(d) = set("NODEXITY_DATA_DIR").or_else(|| set("HEXNODE_DATA_DIR")) {
            let d = PathBuf::from(d);
            return Self::new(std::path::absolute(&d).unwrap_or(d));
        }
        let home = PathBuf::from(
            set(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default(),
        );
        Self::new(if cfg!(windows) {
            home.join("AppData").join("Roaming").join(".nodexity")
        } else if cfg!(target_os = "macos") {
            home.join("Library").join("Application Support").join(".nodexity")
        } else {
            home.join(".nodexity")
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.dir.join("servers.json")
    }

    /// A missing file is an empty config. A damaged one is an error, so a later save cannot wipe it.
    pub fn load(&self) -> io::Result<Map<String, Value>> {
        match fs::read_to_string(self.config_file()) {
            Ok(text) => serde_json::from_str(&text).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
            Err(e) => Err(e),
        }
    }

    /// Why the list of servers and settings cannot be read, naming the file, if it cannot.
    pub fn problem(&self) -> Option<String> {
        self.load().err().map(|e| format!("{}: {e}", self.config_file().display()))
    }

    pub fn save(&self, configs: &Map<String, Value>) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join("servers.json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(configs)?)?;
        fs::rename(tmp, self.config_file())
    }

    pub fn default_settings(&self) -> Value {
        json!({
            "serversDirectory": self.dir.join("servers"),
            "backupsDirectory": self.dir.join("backups"),
            "sidebarCollapsed": false, "showBootSequence": true, "minimizeToTray": false,
            "startWithWindows": false, "autoBackup": true, "backupInterval": 24, "maxBackups": 10,
            "notifications": { "statusChanges": true, "crashes": true, "updates": true },
            "defaultRAM": 4, "defaultPort": 25565, "devMode": false, "consoleAutoScroll": true,
            "maxConsoleLines": 1000, "showTimestamps": true, "statusRefreshRate": 2,
            "reduceAnimations": false, "autoUpdateCheck": true, "consoleWordWrap": false,
            "consoleFontSize": 12, "debugLogging": false, "showPerformanceMetrics": false,
            "logLevel": "info"
        })
    }

    pub fn app_settings(&self) -> io::Result<Value> {
        Ok(self.load()?.get("_appSettings").cloned().unwrap_or_else(|| self.default_settings()))
    }

    /// The only safe way to change the file.
    pub fn update<T>(&self, change: impl FnOnce(&mut Map<String, Value>) -> T) -> io::Result<T> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut configs = self.load()?;
        let out = change(&mut configs);
        self.save(&configs)?;
        Ok(out)
    }

    pub fn server(&self, name: &str) -> Option<Map<String, Value>> {
        self.load().ok()?.get(name)?.as_object().cloned()
    }

    /// Sets the given keys on one server entry; a null value removes the key.
    pub fn patch_server(&self, name: &str, patch: Value) -> io::Result<()> {
        self.update(|configs| {
            let entry = configs.entry(name.to_string()).or_insert_with(|| json!({}));
            if let (Some(entry), Value::Object(patch)) = (entry.as_object_mut(), patch) {
                for (k, v) in patch {
                    if v.is_null() {
                        entry.shift_remove(&k);
                    } else {
                        entry.insert(k, v);
                    }
                }
            }
        })
    }

    /// Merges a partial update into the stored settings and returns the result.
    pub fn save_app_settings(&self, update: &Map<String, Value>) -> io::Result<Value> {
        let defaults = [("serversDirectory", self.dir.join("servers")), ("backupsDirectory", self.dir.join("backups"))];
        let merged = self.update(|configs| {
            let mut merged = configs.get("_appSettings").and_then(Value::as_object).cloned().unwrap_or_default();
            for (k, v) in update {
                merged.insert(k.clone(), v.clone());
            }
            for (key, folder) in &defaults {
                if merged.get(*key).is_none_or(Value::is_null) {
                    merged.insert((*key).into(), json!(folder));
                }
            }
            let merged = Value::Object(merged);
            configs.insert("_appSettings".into(), merged.clone());
            merged
        })?;
        fs::create_dir_all(self.servers_dir()?)?;
        if merged["autoBackup"].as_bool() == Some(true) {
            if let Some(d) = merged["backupsDirectory"].as_str().filter(|d| !d.is_empty()) {
                fs::create_dir_all(d)?;
            }
        }
        Ok(merged)
    }

    pub fn servers_dir(&self) -> io::Result<PathBuf> {
        Ok(self.app_settings()?["serversDirectory"]
            .as_str()
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.dir.join("servers")))
    }

    /// Older installs have settings or servers but no flag; they count as set up.
    pub fn is_setup_complete(&self) -> bool {
        let Ok(configs) = self.load() else { return false };
        // An explicit false is a reset; only a missing mark is guessed from existing data.
        if let Some(Value::Bool(done)) = configs.get("_setupComplete") {
            return *done;
        }
        let used = configs.contains_key("_appSettings") || configs.keys().any(|k| !k.starts_with('_'));
        if used {
            let _ = self.complete_setup(None);
        }
        used
    }

    pub fn complete_setup(&self, settings: Option<&Map<String, Value>>) -> io::Result<()> {
        if let Some(s) = settings {
            self.save_app_settings(s)?;
        }
        self.update(|c| {
            c.insert("_setupComplete".into(), Value::Bool(true));
        })
    }

    pub fn reset_setup(&self) -> io::Result<()> {
        self.update(|c| {
            c.insert("_setupComplete".into(), Value::Bool(false));
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let t = tempfile::tempdir().unwrap();
        let s = Store::new(t.path());
        (t, s)
    }

    #[test]
    fn fresh_folder_needs_setup_then_keeps_it() {
        let (_t, s) = store();
        assert!(!s.is_setup_complete());
        s.complete_setup(None).unwrap();
        assert!(s.is_setup_complete());
        s.reset_setup().unwrap();
        assert!(!s.is_setup_complete());
    }

    #[test]
    fn saving_settings_keeps_unknown_keys_and_servers() {
        let (_t, s) = store();
        fs::write(s.config_file(), r#"{"alpha":{"pid":1,"extra":"x"},"_appSettings":{"future":7}}"#).unwrap();
        let out = s.save_app_settings(json!({"defaultRAM": 6}).as_object().unwrap()).unwrap();
        assert_eq!(out["future"], 7);
        assert_eq!(out["defaultRAM"], 6);
        assert_eq!(s.load().unwrap()["alpha"]["extra"], "x");
        assert!(s.is_setup_complete());
    }

    #[test]
    fn damaged_config_is_never_overwritten() {
        let (_t, s) = store();
        fs::write(s.config_file(), "{not json").unwrap();
        assert!(s.complete_setup(None).is_err());
        assert_eq!(fs::read_to_string(s.config_file()).unwrap(), "{not json");
    }

    #[test]
    fn reset_setup_stays_reset_even_with_saved_settings() {
        let (_t, store) = store();
        store.complete_setup(None).unwrap();
        store.save_app_settings(&Map::new()).unwrap();
        store.reset_setup().unwrap();
        assert!(!store.is_setup_complete());
        assert!(!store.is_setup_complete());
        store.complete_setup(None).unwrap();
        assert!(store.is_setup_complete());
    }
}
