//! Server files, NBT, worlds and `server.properties`. Ported from `file-ops.js`.
use crate::{config::Store, nbt, process::valid_name};
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;

const MAX_UNPACKED: u64 = 256 << 20;

pub fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn reply(result: Result<Value>) -> Value {
    match result {
        Ok(mut value) => {
            value["success"] = json!(true);
            value
        }
        Err(error) => json!({ "success": false, "error": error }),
    }
}

pub fn server_dir(store: &Store, server: &str) -> Result<PathBuf> {
    if !valid_name(server) {
        return Err("Invalid server name".into());
    }
    Ok(store.servers_dir().map_err(text)?.join(server))
}

/// Joins a path from the page onto the server folder, refusing anything that would leave it.
pub fn inside(base: &Path, relative: &str) -> Result<PathBuf> {
    let mut out = base.to_path_buf();
    for part in Path::new(relative).components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return Err("Invalid file path".into()),
        }
    }
    Ok(out)
}

fn target(store: &Store, server: &str, path: &str) -> Result<PathBuf> {
    inside(&server_dir(store, server)?, path)
}

pub fn modified(meta: &fs::Metadata) -> String {
    meta.modified().map(|t| humantime::format_rfc3339_millis(t).to_string()).unwrap_or_default()
}

/// Writes beside the target and renames, so a crash cannot leave half a file.
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(text)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".nodexity-part");
    let part = PathBuf::from(part);
    fs::write(&part, bytes).and_then(|()| fs::rename(&part, path)).map_err(|e| {
        let _ = fs::remove_file(&part);
        e.to_string()
    })
}

pub fn list(store: &Store, server: &str, path: &str) -> Value {
    reply((|| {
        let folder = target(store, server, path)?;
        let mut items = Vec::new();
        for entry in fs::read_dir(folder).map_err(text)?.flatten() {
            let Ok(meta) = fs::metadata(entry.path()) else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = Path::new(path).join(&name).to_string_lossy().replace('\\', "/");
            let kind = if meta.is_dir() { "directory" } else { "file" };
            items.push(json!({ "name": name, "type": kind, "size": meta.len(), "modified": modified(&meta), "path": relative }));
        }
        items.sort_by_key(|i| (i["type"] != "directory", i["name"].as_str().unwrap_or("").to_lowercase()));
        Ok(json!({ "items": items }))
    })())
}

pub fn read_text(store: &Store, server: &str, path: &str) -> Value {
    reply((|| {
        let bytes = fs::read(target(store, server, path)?).map_err(text)?;
        Ok(json!({ "content": String::from_utf8_lossy(&bytes) }))
    })())
}

pub fn write_text(store: &Store, server: &str, path: &str, content: &str) -> Value {
    reply(target(store, server, path).and_then(|p| replace(&p, content.as_bytes())).map(|()| json!({})))
}

fn is_gzip(data: &[u8]) -> bool {
    data.starts_with(&[0x1f, 0x8b])
}

fn gunzip(data: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    GzDecoder::new(data).take(MAX_UNPACKED).read_to_end(&mut out)?;
    Ok(out)
}

fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).map_err(text)?;
    encoder.finish().map_err(text)
}

pub fn read_binary(store: &Store, server: &str, path: &str) -> Value {
    reply((|| {
        let raw = fs::read(target(store, server, path)?).map_err(text)?;
        let unpacked = is_gzip(&raw).then(|| gunzip(&raw).ok()).flatten();
        let was = unpacked.is_some();
        Ok(json!({ "contentBase64": STANDARD.encode(unpacked.unwrap_or(raw)), "wasGzipped": was }))
    })())
}

pub fn write_binary(store: &Store, server: &str, path: &str, base64: &str, gzipped: bool) -> Value {
    reply((|| {
        let mut bytes = STANDARD.decode(base64).map_err(text)?;
        if gzipped {
            bytes = gzip(&bytes)?;
        }
        replace(&target(store, server, path)?, &bytes)?;
        Ok(json!({}))
    })())
}

fn load_nbt(path: &Path) -> Result<(Vec<u8>, bool)> {
    let raw = fs::read(path).map_err(text)?;
    if raw.is_empty() {
        return Err("File is empty".into());
    }
    if is_gzip(&raw) {
        Ok((gunzip(&raw).map_err(text)?, true))
    } else {
        Ok((raw, false))
    }
}

pub fn read_nbt(store: &Store, server: &str, path: &str) -> Value {
    reply((|| {
        let (data, _) = load_nbt(&target(store, server, path)?)?;
        let (tree, format) = nbt::read(&data)?;
        Ok(json!({ "parsed": tree, "type": format }))
    })())
}

/// Saves the edited tree. The format and compression come from the file on disk.
pub fn write_nbt(store: &Store, server: &str, path: &str, parsed: &Value) -> Value {
    reply((|| {
        let path = target(store, server, path)?;
        let (data, packed) = load_nbt(&path)?;
        let (_, format) = nbt::read(&data)?;
        let mut out = nbt::write(parsed, format, &data)?;
        if packed {
            out = gzip(&out)?;
        }
        replace(&path, &out)?;
        Ok(json!({}))
    })())
}

pub fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else { return 0 };
    entries.flatten().map(|e| match e.file_type() {
        Ok(t) if t.is_dir() => folder_size(&e.path()),
        _ => e.metadata().map_or(0, |m| m.len()),
    }).sum()
}

pub fn list_worlds(store: &Store, server: &str) -> Value {
    reply((|| {
        let mut worlds = Vec::new();
        for entry in fs::read_dir(server_dir(store, server)?).map_err(text)?.flatten() {
            let path = entry.path();
            if !path.join("level.dat").is_file() {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else { continue };
            worlds.push(json!({ "name": entry.file_name().to_string_lossy(), "size": folder_size(&path), "modified": modified(&meta) }));
        }
        Ok(json!({ "worlds": worlds }))
    })())
}

pub fn delete_world(store: &Store, server: &str, world: &str) -> Value {
    reply((|| {
        if !valid_name(world) {
            return Err("Invalid world path".into());
        }
        let path = server_dir(store, server)?.join(world);
        if !path.join("level.dat").is_file() {
            return Err("Not a valid world directory (no level.dat found).".into());
        }
        fs::remove_dir_all(path).map_err(text)?;
        Ok(json!({}))
    })())
}

fn property_key(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    line.split_once('=').map(|(k, v)| (k.trim(), v.trim()))
}

pub fn properties(store: &Store, server: &str) -> Value {
    reply((|| {
        let content = fs::read_to_string(target(store, server, "server.properties")?).map_err(text)?;
        let map: Map<String, Value> = content.lines().filter_map(property_key).map(|(k, v)| (k.into(), json!(v))).collect();
        Ok(json!({ "properties": map }))
    })())
}

pub fn update_properties(store: &Store, server: &str, changes: &Map<String, Value>) -> Value {
    reply((|| {
        let path = target(store, server, "server.properties")?;
        let content = fs::read_to_string(&path).map_err(text)?;
        let plain = |v: &Value| v.as_str().map_or_else(|| v.to_string(), String::from).replace(['\r', '\n'], " ");
        let mut left = changes.clone();
        let mut lines: Vec<String> = content.lines().map(|line| {
            match property_key(line).and_then(|(k, _)| left.shift_remove(k).map(|v| (k, v))) {
                Some((k, v)) => format!("{k}={}", plain(&v)),
                None => line.to_string(),
            }
        }).collect();
        lines.extend(left.iter().map(|(k, v)| format!("{k}={}", plain(v))));
        replace(&path, format!("{}\n", lines.join("\n")).as_bytes())?;
        Ok(json!({}))
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Store, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        let server = t.path().join("servers/alpha");
        fs::create_dir_all(server.join("world")).unwrap();
        (t, store, server)
    }

    #[test]
    fn stays_inside_the_server_folder() {
        let (_t, store, _server) = setup();
        for bad in ["../servers.json", "world/../../x", "/etc/passwd", "C:\\Windows\\x"] {
            let out = write_text(&store, "alpha", bad, "x");
            // A drive letter is only a path prefix on Windows.
            if cfg!(windows) || !bad.starts_with("C:") {
                assert_eq!(out["success"], false, "{bad}");
            }
        }
        assert_eq!(list(&store, "..", "")["success"], false);
    }

    #[test]
    fn edits_files_properties_and_worlds() {
        let (_t, store, server) = setup();
        assert_eq!(write_text(&store, "alpha", "server.properties", "#c\nmotd=a\nserver-port=1\n")["success"], true);
        let changes = json!({ "motd": "b=c", "max-players": 5 });
        assert_eq!(update_properties(&store, "alpha", changes.as_object().unwrap())["success"], true);
        assert_eq!(fs::read_to_string(server.join("server.properties")).unwrap(), "#c\nmotd=b=c\nserver-port=1\nmax-players=5\n");
        assert_eq!(properties(&store, "alpha")["properties"]["motd"], "b=c");
        assert_eq!(list(&store, "alpha", "")["items"][0]["name"], "world");

        assert_eq!(delete_world(&store, "alpha", "world")["success"], false);
        fs::write(server.join("world/level.dat"), "x").unwrap();
        assert_eq!(list_worlds(&store, "alpha")["worlds"][0]["size"], 1);
        assert_eq!(delete_world(&store, "alpha", "world")["success"], true);
    }

    #[test]
    fn saves_edited_nbt_back_into_a_gzipped_file() {
        let (_t, store, server) = setup();
        let tree = json!({ "type": "compound", "name": "", "value": { "n": { "type": "int", "value": 1 } } });
        fs::write(server.join("level.dat"), gzip(&nbt::write(&tree, "big", &[]).unwrap()).unwrap()).unwrap();
        let mut parsed = read_nbt(&store, "alpha", "level.dat")["parsed"].clone();
        parsed["value"]["n"]["value"] = json!(42);
        assert_eq!(write_nbt(&store, "alpha", "level.dat", &parsed)["success"], true);
        assert!(is_gzip(&fs::read(server.join("level.dat")).unwrap()));
        assert_eq!(read_nbt(&store, "alpha", "level.dat")["parsed"]["value"]["n"]["value"], 42);
    }
}
