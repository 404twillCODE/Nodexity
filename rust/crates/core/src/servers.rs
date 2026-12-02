//! Server listing, RAM changes and import.
use crate::{config::Store, process::{java_alive, Manager}};
use serde_json::{json, Value};
use std::{fs, io};

pub fn list(store: &Store, manager: Option<&Manager>) -> io::Result<Vec<Value>> {
    let configs = store.load()?;
    let dir = store.servers_dir()?;
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let has_jar = fs::read_dir(&path).is_ok_and(|files| {
            files.flatten().any(|f| f.path().extension().is_some_and(|e| e == "jar"))
        });
        if !has_jar {
            continue;
        }
        let cfg = configs.get(&name).cloned().unwrap_or(Value::Null);
        // Trust a live process over what the file says.
        let ours = manager.is_some_and(|m| m.is_running(&name));
        let alive = ours || cfg["pid"].as_u64().is_some_and(|p| java_alive(p as u32));
        let status = match (alive, cfg["status"].as_str()) {
            (true, Some("STARTING")) => "STARTING",
            (true, _) => "RUNNING",
            (false, Some("STARTING")) if manager.is_some() && cfg["pid"].is_null() => "STARTING",
            (false, stored) => {
                if matches!(stored, Some("RUNNING" | "STARTING")) || !cfg["pid"].is_null() {
                    store.patch_server(&name, json!({ "status": "STOPPED", "pid": null }))?;
                }
                "STOPPED"
            }
        };
        let or = |key: &str, fallback: Value| if cfg[key].is_null() { fallback } else { cfg[key].clone() };
        out.push(json!({
            "id": name,
            "name": or("name", or("displayName", json!(name))),
            "version": or("version", json!("unknown")),
            "status": status,
            "port": or("port", json!(25565)),
            "ramGB": or("ramGB", json!(4)),
            "serverType": or("serverType", json!("paper")),
            "lastStartError": cfg["lastStartError"],
        }));
    }
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_folders_with_a_jar_in_the_electron_shape() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        for d in ["alpha", "empty"] {
            fs::create_dir_all(t.path().join("servers").join(d)).unwrap();
        }
        fs::write(t.path().join("servers/alpha/paper.jar"), "").unwrap();
        fs::write(store.config_file(), r#"{"alpha":{"version":"1.21.11","port":25591}}"#).unwrap();
        let list = list(&store, None).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "alpha");
        assert_eq!(list[0]["port"], 25591);
        assert_eq!(list[0]["serverType"], "paper");
    }
}
