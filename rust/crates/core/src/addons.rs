//! Plugins and mods: what is installed, and installing from Modrinth, GitHub and GeyserMC.
use crate::{
    config::Store,
    download,
    files::{modified, reply, server_dir, text},
    process::valid_name,
};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

type Result<T> = std::result::Result<T, String>;

const MODRINTH: &str = "https://api.modrinth.com/v2";
const PLUGIN_LOADERS: [&str; 4] = ["bukkit", "spigot", "paper", "purpur"];

#[derive(Clone, Copy)]
pub enum Kind {
    Plugin,
    Mod,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Plugin => "plugins",
            Kind::Mod => "mods",
        }
    }
}

fn server_type(store: &Store, server: &str) -> Option<String> {
    store.server(server)?.get("serverType")?.as_str().map(str::to_lowercase)
}

/// Decided by the server type, or by the jar's name when the type is unknown.
pub fn supports(store: &Store, server: &str, kind: Kind) -> bool {
    let wanted: &[&str] = match kind {
        Kind::Plugin => &["paper", "spigot", "purpur", "velocity", "waterfall", "bungeecord"],
        Kind::Mod => &["fabric", "forge"],
    };
    if let Some(known) = server_type(store, server) {
        return wanted.contains(&known.as_str());
    }
    let Ok(folder) = server_dir(store, server) else { return false };
    fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten()
            .map(|e| e.file_name().to_string_lossy().to_lowercase())
            .any(|n| n.ends_with(".jar") && wanted.iter().any(|w| n.contains(w)))
    })
}

pub fn list(store: &Store, server: &str, kind: Kind) -> Value {
    let (flag, key) = match kind {
        Kind::Plugin => ("supportsPlugins", "plugins"),
        Kind::Mod => ("supportsMods", "mods"),
    };
    reply((|| {
        if !supports(store, server, kind) {
            return Ok(json!({ key: [], flag: false }));
        }
        let folder = server_dir(store, server)?.join(kind.folder());
        let mut found = Vec::new();
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(meta) = entry.metadata() else { continue };
            if name.ends_with(".jar") && meta.is_file() {
                found.push(json!({ "name": name, "size": meta.len(), "modified": modified(&meta) }));
            }
        }
        found.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(json!({ key: found, flag: true }))
    })())
}

pub fn delete(store: &Store, server: &str, name: &str, kind: Kind) -> Value {
    reply((|| {
        if !valid_name(name) {
            return Err("Invalid file path".into());
        }
        fs::remove_file(server_dir(store, server)?.join(kind.folder()).join(name)).map_err(text)?;
        Ok(json!({}))
    })())
}

/// Percent-encodes one URL part.
fn encode(value: &str) -> String {
    value.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => char::from(b).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

/// Search results, 100 at a time up to `limit`.
pub fn search(kind: Kind, minecraft: Option<&str>, loader: Option<&str>, limit: Option<usize>) -> Result<Vec<Value>> {
    let limit = limit.filter(|l| *l > 0).unwrap_or(200).min(1000);
    let mut facets = vec![json!([match kind {
        Kind::Plugin => "project_type:plugin",
        Kind::Mod => "project_type:mod",
    }])];
    if matches!(kind, Kind::Mod) {
        facets.push(json!([format!("categories:{}", loader.unwrap_or("fabric"))]));
    }
    if let Some(v) = minecraft.filter(|v| !v.is_empty()) {
        facets.push(json!([format!("versions:{v}")]));
    }
    let facets = encode(&Value::Array(facets).to_string());
    let mut hits: Vec<Value> = Vec::new();
    loop {
        let page = download::json(&format!("{MODRINTH}/search?facets={facets}&limit=100&offset={}", hits.len()))?;
        let found = page["hits"].as_array().cloned().unwrap_or_default();
        let count = found.len();
        hits.extend(found);
        let total = page["total_hits"].as_u64().unwrap_or(0);
        if count < 100 || hits.len() >= limit || hits.len() as u64 >= total {
            hits.truncate(limit);
            return Ok(hits);
        }
    }
}

fn newest_version(project: &str, minecraft: Option<&str>, loaders: &[&str]) -> Result<Option<Value>> {
    let mut url = format!("{MODRINTH}/project/{}/version?loaders={}", encode(project), encode(&json!(loaders).to_string()));
    if let Some(v) = minecraft.filter(|v| !v.is_empty()) {
        url.push_str(&format!("&game_versions={}", encode(&json!([v]).to_string())));
    }
    Ok(download::json(&url)?.as_array().and_then(|a| a.first().cloned()))
}

fn save_release(version: &Value, folder: PathBuf) -> Result<Value> {
    let files = version["files"].as_array().ok_or("No download file found for this version")?;
    let jar = files.iter().find(|f| f["primary"] == true)
        .or_else(|| files.iter().find(|f| f["filename"].as_str().is_some_and(|n| n.ends_with(".jar"))))
        .or(files.first())
        .ok_or("No jar file found in this version")?;
    let name = download::safe_file_name(jar["filename"].as_str().ok_or("File without a name")?)?;
    let url = jar["url"].as_str().filter(|u| u.starts_with("https://")).ok_or("No download address")?;
    fs::create_dir_all(&folder).map_err(text)?;
    let path = download::file(url, &folder.join(name))?;
    Ok(json!({ "filename": name, "path": path }))
}

pub fn install_plugin(store: &Store, server: &str, project: &str, minecraft: Option<&str>) -> Value {
    reply((|| {
        if !supports(store, server, Kind::Plugin) {
            return Err("This server type does not support plugins".into());
        }
        // Prefer a build for this Minecraft version, else the newest one.
        let find = |id: &str| -> Result<Option<Value>> {
            Ok(match newest_version(id, minecraft, &PLUGIN_LOADERS)? {
                Some(v) => Some(v),
                None => newest_version(id, None, &PLUGIN_LOADERS)?,
            })
        };
        // A few slugs no longer resolve; their project ids do.
        let known = match project.to_lowercase().as_str() {
            "luckperms" => Some("Vebnzrzj"),
            "worldedit" => Some("1u6JkXh5"),
            "chunky" => Some("fALzjamp"),
            _ => None,
        };
        let version = match (find(project), known) {
            (Ok(Some(v)), _) => v,
            (_, Some(id)) => find(id)?.ok_or("No compatible version found")?,
            (Ok(None), None) => return Err("No compatible version found".into()),
            (Err(e), None) => return Err(e),
        };
        save_release(&version, server_dir(store, server)?.join("plugins"))
    })())
}

pub fn install_mod(store: &Store, server: &str, project: &str, minecraft: Option<&str>) -> Value {
    reply((|| {
        if !supports(store, server, Kind::Mod) {
            return Err("This server type does not support mods".into());
        }
        let loader = if server_type(store, server).as_deref() == Some("forge") { "forge" } else { "fabric" };
        let version = newest_version(project, minecraft, &[loader])?.ok_or("No compatible version found")?;
        save_release(&version, server_dir(store, server)?.join("mods"))
    })())
}

fn plugins_dir(store: &Store, server: &str) -> Result<PathBuf> {
    if !supports(store, server, Kind::Plugin) {
        return Err("This server type does not support plugins".into());
    }
    let folder = server_dir(store, server)?.join("plugins");
    fs::create_dir_all(&folder).map_err(text)?;
    Ok(folder)
}

pub fn install_essentials(store: &Store, server: &str) -> Value {
    reply((|| {
        let folder = plugins_dir(store, server)?;
        let release = download::json("https://api.github.com/repos/EssentialsX/Essentials/releases/latest")?;
        // The main jar is "EssentialsX-2.20.1.jar"; add-ons have a word before the number.
        let asset = release["assets"].as_array().into_iter().flatten()
            .find(|a| {
                a["name"].as_str().and_then(|n| n.strip_prefix("EssentialsX-")?.strip_suffix(".jar"))
                    .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'))
            })
            .ok_or("EssentialsX main jar not found in latest release")?;
        let name = download::safe_file_name(asset["name"].as_str().unwrap_or_default())?;
        let url = asset["browser_download_url"].as_str().ok_or("No download address")?;
        let path = download::file(url, &folder.join(name))?;
        Ok(json!({ "filename": name, "path": path }))
    })())
}

pub fn install_geyser(store: &Store, server: &str, port: Option<u16>) -> Value {
    reply((|| {
        let folder = plugins_dir(store, server)?;
        for (project, name) in [("geyser", "Geyser-Spigot.jar"), ("floodgate", "floodgate-spigot.jar")] {
            let url = format!("https://download.geysermc.org/v2/projects/{project}/versions/latest/builds/latest/downloads/spigot");
            download::file(&url, &folder.join(name))?;
        }
        let config = folder.join("Geyser-Spigot");
        fs::create_dir_all(&config).map_err(text)?;
        let port = port.unwrap_or(25565);
        fs::write(config.join("config.yml"), format!(
            "# Geyser config - auto-generated for Floodgate\n# Bedrock players can join using the port below (default 19132)\nbedrock:\n  port: 19132\n  address: 0.0.0.0\n\nremote:\n  address: 127.0.0.1\n  port: {port}\n\nauth-type: floodgate\n"
        )).map_err(text)?;
        Ok(json!({}))
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_deletes_only_what_the_type_supports() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        let plugins = t.path().join("servers/alpha/plugins");
        fs::create_dir_all(&plugins).unwrap();
        fs::write(plugins.join("a.jar"), "x").unwrap();
        store.patch_server("alpha", json!({ "serverType": "paper" })).unwrap();
        assert_eq!(list(&store, "alpha", Kind::Plugin)["plugins"][0]["name"], "a.jar");
        assert_eq!(list(&store, "alpha", Kind::Mod)["supportsMods"], false);
        assert_eq!(delete(&store, "alpha", "../../x", Kind::Plugin)["success"], false);
        assert_eq!(delete(&store, "alpha", "a.jar", Kind::Plugin)["success"], true);
    }

    #[test]
    #[ignore]
    fn live_modrinth_search_and_installs() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        store.patch_server("p", json!({ "serverType": "paper" })).unwrap();
        store.patch_server("f", json!({ "serverType": "fabric" })).unwrap();
        assert_eq!(search(Kind::Plugin, Some("1.21.1"), None, Some(120)).unwrap().len(), 120);
        assert!(!search(Kind::Mod, Some("1.21.1"), Some("fabric"), Some(10)).unwrap().is_empty());
        for out in [
            install_plugin(&store, "p", "luckperms", Some("1.21.1")),
            install_mod(&store, "f", "fabric-api", Some("1.21.1")),
            install_essentials(&store, "p"),
            install_geyser(&store, "p", None),
        ] {
            assert_eq!(out["success"], true, "{out}");
        }
    }
}
