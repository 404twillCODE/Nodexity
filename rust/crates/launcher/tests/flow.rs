//! End to end through the same entry point the app uses (`Launcher::call`), against the real Mojang,
//! Fabric and Modrinth services, with no account. Everything is written to a throwaway folder.
//! Run: `cargo test -p nodexity-launcher --test flow -- --ignored --nocapture`
use nodexity_launcher::{http, Launcher};
use serde_json::{json, Value};
use std::{io::Write, sync::{Arc, Mutex}, time::{Duration, Instant}};

fn ok(v: Value) -> Value {
    assert_eq!(v["success"], json!(true), "{v}");
    v
}

fn wait_idle(l: &Launcher, id: &str, secs: u64) -> Value {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let i = ok(l.call("instance", json!({ "id": id })));
        if i["state"] == "idle" {
            return i;
        }
        assert!(Instant::now() < end, "still busy: {i}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[test]
#[ignore]
fn create_install_search_add_import_and_play_without_account() {
    let dir = tempfile::tempdir().unwrap();
    let events: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
    let sink = events.clone();
    let l = Launcher::new(dir.path(), Arc::new(move |_e: &str, p: Value| sink.lock().unwrap().push(p)));

    // Create a Fabric instance: files install in the background.
    let loaders = ok(l.call("loader_versions", json!({ "loader": "fabric", "mcVersion": "1.20.1" })));
    println!("loader versions: {}", loaders.to_string().chars().take(160).collect::<String>());
    let made = ok(l.call("create_instance", json!({ "name": "Test one", "mcVersion": "1.20.1", "loader": "fabric" })));
    let id = made["id"].as_str().unwrap().to_string();
    let inst = wait_idle(&l, &id, 900);
    assert_eq!(inst["installed"], json!(true), "{inst}");
    let kinds: Vec<String> = events.lock().unwrap().iter().map(|e| e["kind"].as_str().unwrap_or("").to_string()).collect();
    assert!(kinds.iter().any(|k| k == "progress") && kinds.iter().any(|k| k == "state"), "{kinds:?}");
    println!("installed: {}", inst["versionId"]);

    // Play without a signed-in account gives a clear message.
    let play = l.call("play", json!({ "id": id }));
    assert_eq!(play["success"], json!(false));
    println!("play without account: {}", play["error"]);
    assert!(!play["error"].as_str().unwrap().is_empty());

    // Search and install a mod (Lithium) with its dependencies.
    let found = ok(l.call("search", json!({ "query": "lithium", "projectType": "mod", "mcVersion": "1.20.1", "loader": "fabric" })));
    let hit = found["hits"].as_array().expect("hits")[0].clone();
    println!("first hit: {}", hit["title"]);
    let pid = hit["project_id"].as_str().or(hit["id"].as_str()).unwrap().to_string();
    let vs = ok(l.call("project_versions", json!({ "id": pid, "projectType": "mod", "mcVersion": "1.20.1", "loader": "fabric" })));
    let version = vs["versions"][0].clone();
    let vid = version["id"].as_str().unwrap().to_string();
    ok(l.call("add_content", json!({ "id": id, "versionId": vid, "kind": "mod", "title": hit["title"] })));
    let content = ok(l.call("content", json!({ "id": id })));
    let list = content["content"].as_array().unwrap();
    assert!(!list.is_empty(), "{content}");
    let file = list[0]["file"].as_str().unwrap().to_string();
    assert!(dir.path().join("launcher/instances").join(&id).join("game/mods").join(&file).is_file());
    // Switch it off and on again, check for updates, then remove it.
    let off = ok(l.call("set_content_enabled", json!({ "id": id, "file": file, "enabled": false })));
    assert!(off["file"].as_str().unwrap().ends_with(".disabled"));
    let on = ok(l.call("set_content_enabled", json!({ "id": id, "file": off["file"], "enabled": true })));
    assert_eq!(on["file"].as_str().unwrap(), file);
    ok(l.call("check_updates", json!({ "id": id })));
    ok(l.call("remove_content", json!({ "id": id, "file": file })));
    assert!(ok(l.call("content", json!({ "id": id })))["content"].as_array().unwrap().is_empty());

    // Build a small .mrpack holding that same mod, and import it.
    let full = http::get_json(&format!("https://api.modrinth.com/v2/version/{vid}")).unwrap();
    let f = full["files"].as_array().unwrap().iter().find(|f| f["primary"] == true).unwrap_or(&full["files"][0]).clone();
    let index = json!({
        "formatVersion": 1, "game": "minecraft", "versionId": "1.0.0", "name": "Tiny pack",
        "files": [{ "path": format!("mods/{}", f["filename"].as_str().unwrap()), "hashes": f["hashes"],
            "downloads": [f["url"]], "fileSize": f["size"], "env": { "client": "required", "server": "optional" } }],
        "dependencies": { "minecraft": "1.20.1", "fabric-loader": loaders["versions"][0].as_str().or(loaders["versions"][0]["version"].as_str()).unwrap() }
    });
    let pack = dir.path().join("tiny.mrpack");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&pack).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    z.start_file("modrinth.index.json", opts).unwrap();
    z.write_all(index.to_string().as_bytes()).unwrap();
    z.start_file("overrides/config/hello.txt", opts).unwrap();
    z.write_all(b"hi").unwrap();
    z.finish().unwrap();
    let imported = ok(l.call("import_modpack", json!({ "path": pack.to_string_lossy() })));
    let pid2 = imported["id"].as_str().unwrap().to_string();
    let done = wait_idle(&l, &pid2, 900);
    assert_eq!(done["installed"], json!(true), "{done}");
    let game = dir.path().join("launcher/instances").join(&pid2).join("game");
    assert!(game.join("config/hello.txt").is_file());
    assert!(std::fs::read_dir(game.join("mods")).unwrap().count() == 1);
    let all = ok(l.call("instances", json!({})));
    assert_eq!(all["instances"].as_array().unwrap().len(), 2);
    // A wrong file type is refused.
    assert_eq!(l.call("import_modpack", json!({ "path": "x.zip" }))["success"], json!(false));
    println!("OK: {} events", events.lock().unwrap().len());
}
