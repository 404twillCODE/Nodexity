//! Server listing, RAM changes and import.
use crate::{
    config::Store,
    download,
    process::{java_alive, number, valid_name, Manager},
};
use serde_json::{json, Value};
use std::{fs, io, path::Path};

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
            "icon": cfg["icon"],
            "color": cfg["color"],
            "iconImage": cfg["iconImage"],
            "publicAddress": cfg["publicAddress"],
        }));
    }
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(out)
}

const PROXIES: [&str; 3] = ["velocity", "waterfall", "bungeecord"];

fn failure(message: impl Into<String>) -> Value {
    json!({ "success": false, "error": message.into() })
}

fn jar_in(folder: &Path) -> Option<String> {
    fs::read_dir(folder).ok()?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).find(|f| f.ends_with(".jar"))
}

/// Replaces `server-port=` or appends it.
fn set_port(folder: &Path, port: u64) -> io::Result<()> {
    let path = folder.join("server.properties");
    let old = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let line = format!("server-port={port}");
    let mut found = false;
    let mut out: String = old.lines()
        .map(|l| {
            if l.starts_with("server-port=") {
                found = true;
                format!("{line}\n")
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    if !found {
        out.push_str(&line);
        out.push('\n');
    }
    fs::write(path, out)
}

pub struct NewServer<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub version: Option<&'a str>,
    pub ram_gb: Option<f64>,
    pub port: Option<u64>,
    pub manual_jar: Option<&'a str>,
    pub display_name: Option<&'a str>,
}

pub fn create(store: &Store, new: NewServer) -> Value {
    create_inner(store, new).unwrap_or_else(failure)
}

fn create_inner(store: &Store, new: NewServer) -> Result<Value, String> {
    let text = |e: io::Error| e.to_string();
    if !valid_name(new.name) {
        return Err("Invalid server name".into());
    }
    let settings = store.app_settings().map_err(text)?;
    let folder = store.servers_dir().map_err(text)?.join(new.name);
    fs::create_dir_all(&folder).map_err(text)?;
    if store.server(new.name).is_some() {
        if let Some(jar) = jar_in(&folder) {
            return Ok(json!({ "success": true, "path": folder, "jarFile": jar, "message": "Server already exists" }));
        }
    }
    let jar = match new.manual_jar.filter(|_| new.kind == "manual") {
        Some(source) => {
            let target = folder.join(Path::new(source).file_name().ok_or("Invalid jar file")?);
            fs::copy(source, &target).map_err(text)?;
            download::Jar { path: target, version: "manual".into(), build: None }
        }
        None => download::server_jar(new.kind, new.version, &folder)?,
    };
    let jar_file = jar.path.file_name().ok_or("Invalid jar file")?.to_string_lossy().into_owned();
    let ram = new.ram_gb.filter(|r| r.is_finite() && *r > 0.0)
        .or_else(|| settings["defaultRAM"].as_f64()).unwrap_or(4.0);
    let port = new.port.filter(|p| (1024..=65535).contains(p))
        .or_else(|| settings["defaultPort"].as_u64()).unwrap_or(25565);
    if !PROXIES.contains(&new.kind) {
        fs::write(folder.join("eula.txt"), "eula=true\n").map_err(text)?;
        set_port(&folder, port).map_err(text)?;
    }
    let display = new.display_name.filter(|d| !d.is_empty()).unwrap_or(new.name);
    store.patch_server(new.name, json!({
        "name": display, "path": folder, "serverType": new.kind, "version": jar.version, "ramGB": number(ram),
        "status": "STOPPED", "port": port, "displayName": display, "jarFile": jar_file,
    })).map_err(text)?;
    Ok(json!({ "success": true, "path": folder, "jarFile": jar_file, "version": jar.version, "build": jar.build }))
}

pub fn update_ram(store: &Store, name: &str, ram_gb: f64) -> Value {
    if store.server(name).is_none() {
        return failure("Server not found");
    }
    match store.patch_server(name, json!({ "ramGB": number(ram_gb) })) {
        Ok(()) => json!({ "success": true }),
        Err(e) => failure(e.to_string()),
    }
}

/// How a server looks and the address people outside the network use. Only the keys given are
/// changed; an empty string puts the default back.
pub fn update_details(store: &Store, name: &str, changes: &Value) -> Value {
    if store.server(name).is_none() {
        return failure("Server not found");
    }
    let mut patch = serde_json::Map::new();
    for key in ["icon", "color", "publicAddress"] {
        let Some(text) = changes[key].as_str().map(str::trim) else { continue };
        let text = &*if key == "publicAddress" {
            match crate::playit::check_address(text) {
                Ok(clean) => clean,
                Err(problem) => return failure(problem),
            }
        } else if text.len() > 253 || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return failure("That does not look like a valid value.");
        } else {
            text.to_string()
        };
        patch.insert(key.into(), if text.is_empty() { Value::Null } else { json!(text) });
    }
    // The page shrinks the user's picture before sending it; only a small PNG is kept.
    if let Some(image) = changes["iconImage"].as_str() {
        let data = image.strip_prefix("data:image/png;base64,");
        let ok = image.is_empty() || image.len() <= 120_000 && data.is_some_and(|d| !d.is_empty()
            && d.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)));
        if !ok {
            return failure("That picture cannot be used. Try a different one.");
        }
        patch.insert("iconImage".into(), if image.is_empty() { Value::Null } else { json!(image) });
    }
    match store.patch_server(name, Value::Object(patch)) {
        Ok(()) => json!({ "success": true }),
        Err(e) => failure(e.to_string()),
    }
}

pub(crate) fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// "paper-1.21.4-12.jar" gives "1.21.4".
fn version_in(name: &str) -> Option<&str> {
    name.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|p| p.trim_matches('.'))
        .find(|p| p.contains('.'))
}

pub fn import(store: &Store, source: &str, name: &str) -> Value {
    import_inner(store, Path::new(source), name).map_or_else(failure, |()| json!({ "success": true }))
}

fn import_inner(store: &Store, source: &Path, name: &str) -> Result<(), String> {
    let text = |e: io::Error| e.to_string();
    if !valid_name(name) {
        return Err("Invalid server name".into());
    }
    let settings = store.app_settings().map_err(text)?;
    let servers = store.servers_dir().map_err(text)?;
    let target = servers.join(name);
    if target.exists() {
        return Err(format!("A server named \"{name}\" already exists."));
    }
    if !source.is_dir() {
        return Err("Source folder does not exist.".into());
    }
    // Copying a folder into itself would never end.
    fs::create_dir_all(&servers).map_err(text)?;
    if servers.canonicalize().map_err(text)?.starts_with(source.canonicalize().map_err(text)?) {
        return Err("Choose a server folder, not one that contains Nodexity's servers.".into());
    }
    copy_folder(source, &target).map_err(text)?;
    let jar = jar_in(&target);
    let lower = jar.as_deref().unwrap_or("").to_lowercase();
    let kind = ["paper", "spigot", "purpur", "velocity", "waterfall", "bungeecord", "fabric", "forge"]
        .into_iter().find(|k| lower.contains(k)).unwrap_or("manual");
    let version = jar.as_deref().and_then(version_in).unwrap_or("unknown");
    let port = fs::read_to_string(target.join("server.properties")).ok()
        .and_then(|p| p.lines().find_map(|l| l.strip_prefix("server-port=")?.trim().parse::<u64>().ok()))
        .or_else(|| settings["defaultPort"].as_u64()).unwrap_or(25565);
    let ram = settings["defaultRAM"].as_f64().unwrap_or(4.0);
    store.patch_server(name, json!({
        "name": name, "path": target, "serverType": kind, "version": version, "ramGB": number(ram),
        "status": "STOPPED", "port": port, "displayName": name,
    })).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_are_saved_listed_and_removed() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        let folder = store.servers_dir().unwrap().join("alpha");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("server.jar"), "").unwrap();
        assert_eq!(update_details(&store, "alpha", &json!({ "icon": "tnt" }))["success"], false);
        store.patch_server("alpha", json!({ "ramGB": 2 })).unwrap();
        update_details(&store, "alpha", &json!({ "icon": "tnt", "color": "red", "publicAddress": " a.playit.gg:1 " }));
        let one = list(&store, None).unwrap().remove(0);
        assert_eq!((&one["icon"], &one["color"], &one["publicAddress"]), (&json!("tnt"), &json!("red"), &json!("a.playit.gg:1")));
        assert_eq!(update_details(&store, "alpha", &json!({ "publicAddress": "two words" }))["success"], false);
        assert_eq!(update_details(&store, "alpha", &json!({ "iconImage": "C:/secret.png" }))["success"], false);
        assert_eq!(update_details(&store, "alpha", &json!({ "iconImage": "data:image/png;base64,iVBORw0=" }))["success"], true);
        update_details(&store, "alpha", &json!({ "publicAddress": "" }));
        let one = list(&store, None).unwrap().remove(0);
        assert!(one["publicAddress"].is_null());
        assert_eq!((&one["icon"], &one["ramGB"]), (&json!("tnt"), &json!(2)));
    }

    #[test]
    fn creates_from_a_jar_and_imports_a_folder() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("data"));
        let source = t.path().join("source");
        fs::create_dir_all(source.join("world")).unwrap();
        fs::write(source.join("paper-1.21.4-12.jar"), "jar").unwrap();
        fs::write(source.join("server.properties"), "motd=x\nserver-port=25577\n").unwrap();
        let jar = source.join("paper-1.21.4-12.jar");

        let made = create(&store, NewServer {
            name: "mine", kind: "manual", version: None, ram_gb: Some(2.0), port: Some(25591),
            manual_jar: jar.to_str(), display_name: Some("Mine"),
        });
        assert_eq!(made["success"], true, "{made}");
        let folder = store.servers_dir().unwrap().join("mine");
        assert_eq!(fs::read_to_string(folder.join("eula.txt")).unwrap(), "eula=true\n");
        assert!(fs::read_to_string(folder.join("server.properties")).unwrap().contains("server-port=25591"));
        assert_eq!(store.server("mine").unwrap()["ramGB"], 2);

        assert_eq!(import(&store, source.to_str().unwrap(), "copied")["success"], true);
        let copied = store.server("copied").unwrap();
        assert_eq!((&copied["serverType"], &copied["version"], &copied["port"]), (&json!("paper"), &json!("1.21.4"), &json!(25577)));
        assert!(store.servers_dir().unwrap().join("copied/world").is_dir());
        assert_eq!(import(&store, source.to_str().unwrap(), "copied")["success"], false);
        assert_eq!(import(&store, t.path().to_str().unwrap(), "loop")["success"], false);
        assert_eq!(update_ram(&store, "mine", 6.0)["success"], true);
        assert_eq!(store.server("mine").unwrap()["ramGB"], 6);
    }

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
