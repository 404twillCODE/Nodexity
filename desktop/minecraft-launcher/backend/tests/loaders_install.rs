//! Installs each mod loader for real (downloads from Mojang, Fabric, Quilt, Forge, NeoForge) and checks
//! the merged launch profile builds a complete command line. No account is used and no game is started.
//! `LAUNCHER_TEST_DIR` keeps the downloads between runs. Run:
//! `cargo test -p nodexity-launcher --test loaders_install -- --ignored --nocapture --test-threads=1`
use nodexity_launcher::{args::{self, LaunchContext}, layout::Dirs, manifest::Env, Launcher};
use serde_json::{json, Value};
use std::{sync::{atomic::AtomicBool, Arc}, time::{Duration, Instant}};

fn ok(v: Value) -> Value {
    assert_eq!(v["success"], json!(true), "{v}");
    v
}

fn install_and_check(loader: &str, mc: &str) {
    let keep = std::env::var("LAUNCHER_TEST_DIR").unwrap_or_else(|_| std::env::temp_dir().join("nodexity-launcher-loaders").to_string_lossy().into());
    let root = std::path::PathBuf::from(keep).join(format!("{loader}-{mc}"));
    let _ = std::fs::remove_dir_all(root.join("launcher/instances"));
    let logs = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let sink = logs.clone();
    let l = Launcher::new(&root, Arc::new(move |_e: &str, p: Value| {
        if p["kind"] == "log" { sink.lock().unwrap().push(p["line"].as_str().unwrap_or("").to_string()); }
    }));
    let made = ok(l.call("create_instance", json!({ "name": "t", "mcVersion": mc, "loader": loader })));
    let id = made["id"].as_str().unwrap().to_string();
    let end = Instant::now() + Duration::from_secs(1500);
    let inst = loop {
        let i = ok(l.call("instance", json!({ "id": id })));
        if i["state"] == "idle" { break i; }
        assert!(Instant::now() < end, "{loader} {mc}: still busy");
        std::thread::sleep(Duration::from_millis(500));
    };
    let tail = || logs.lock().unwrap().iter().rev().take(15).cloned().collect::<Vec<_>>();
    assert_eq!(inst["installed"], json!(true), "{loader} {mc}: not installed: {inst}\n{:#?}", tail());
    println!("{loader} {mc}: installed as {} (loader {})", inst["versionId"], inst["loaderVersion"]);
    let prepared = l.prepare(&id, &AtomicBool::new(false), true).unwrap_or_else(|e| panic!("{loader} {mc}: prepare failed: {e}"));
    let dirs = Dirs::new(&root);
    let ctx = LaunchContext {
        player_name: "Steve".into(), uuid: "u".into(), access_token: "made-up-token-123".into(),
        game_dir: dirs.game_dir(&id), assets_root: dirs.assets(), assets_index: prepared.assets_index.clone(),
        game_assets: prepared.legacy_assets.clone(), natives_dir: prepared.natives_dir.clone(),
        library_dir: dirs.libraries(), libraries: prepared.classpath.clone(), client_jar: dirs.version_jar(mc),
        version_name: prepared.instance.version_id.clone().unwrap(), version_type: "release".into(),
        memory_mb: 2048, ..Default::default()
    };
    let argv = args::build(&prepared.meta, &ctx, &Env::current());
    assert!(argv.iter().all(|a| !a.contains("${")), "{loader} {mc}: unfilled placeholder in {argv:?}");
    assert!(argv.contains(&prepared.meta.main_class), "{loader} {mc}: no main class");
    for p in &prepared.classpath {
        assert!(p.is_file(), "{loader} {mc}: classpath file missing: {}", p.display());
    }
    println!("{loader} {mc}: main class {}, {} classpath entries", prepared.meta.main_class, prepared.classpath.len());
}

#[test] #[ignore] fn quilt_1_20_1() { install_and_check("quilt", "1.20.1"); }
#[test] #[ignore] fn neoforge_1_21_1() { install_and_check("neoforge", "1.21.1"); }
#[test] #[ignore] fn forge_1_20_1() { install_and_check("forge", "1.20.1"); }
#[test] #[ignore] fn forge_1_16_5() { install_and_check("forge", "1.16.5"); }
#[test] #[ignore] fn forge_1_12_2() { install_and_check("forge", "1.12.2"); }
#[test] #[ignore] fn forge_1_8_9() { install_and_check("forge", "1.8.9"); }
