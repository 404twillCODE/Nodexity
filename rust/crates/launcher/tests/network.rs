//! Checks against the real, public web services (no account needed): Mojang's version list, Fabric,
//! Forge and NeoForge lists, and Modrinth search. They are ignored by default so ordinary test runs stay
//! offline: run them with `cargo test -p nodexity-launcher --test network -- --ignored`.
//! Everything is written to a throwaway folder.
use nodexity_launcher::{
    http, install, layout::Dirs, loaders, manifest, modrinth,
};
use std::sync::atomic::AtomicBool;

#[test]
#[ignore]
fn mojang_list_and_a_real_version_file_parse_and_plan() {
    let list = manifest::parse_manifest(&http::get_json(manifest::MANIFEST_URL).unwrap()).unwrap();
    assert!(!list.latest_release.is_empty());
    let entry = list.versions.iter().find(|v| v.id == "1.21.1").expect("1.21.1 is listed");
    let dir = tempfile::tempdir().unwrap();
    let dirs = Dirs::new(dir.path());
    install::ensure_version_json(&dirs, &entry.id, &entry.url, entry.sha1.as_deref(), &AtomicBool::new(false)).unwrap();
    let meta = install::load_version(&dirs, "1.21.1").unwrap();
    assert_eq!(manifest::java_major(&meta), 21);
    assert!(meta.main_class.contains("Main"));
    let plan = install::plan(&meta, &dirs, &manifest::Env::current(), "1.21.1");
    assert!(plan.items.len() > 20 && !plan.natives.is_empty(), "{} items", plan.items.len());
    // The game file and libraries, downloaded and hash-checked (assets are left out to keep this small).
    install::fetch_all(plan.items, &AtomicBool::new(false), false, &|_, _| {}).unwrap();
    assert!(dirs.version_jar("1.21.1").is_file());
    install::extract_natives(&plan.natives, &dirs.natives("1.21.1")).unwrap();
    assert!(std::fs::read_dir(dirs.natives("1.21.1")).unwrap().count() > 1);
    // The real argument lists fill in completely.
    let ctx = nodexity_launcher::args::LaunchContext {
        player_name: "Steve".into(), uuid: "u".into(), access_token: "made-up-token-123".into(),
        game_dir: dir.path().join("g"), assets_root: dirs.assets(), assets_index: "17".into(),
        natives_dir: dirs.natives("1.21.1"), library_dir: dirs.libraries(), libraries: plan.classpath.clone(),
        client_jar: dirs.version_jar("1.21.1"), version_name: "1.21.1".into(), version_type: "release".into(),
        memory_mb: 2048, resolution: Some((854, 480)), ..Default::default()
    };
    let argv = nodexity_launcher::args::build(&meta, &ctx, &manifest::Env::current());
    assert!(argv.iter().all(|a| !a.contains("${")), "{argv:?}");
    assert!(argv.contains(&"--width".to_string()) && argv.contains(&meta.main_class));
}

#[test]
#[ignore]
fn loader_lists_and_a_fabric_profile() {
    let fabric = loaders::versions("fabric", "1.21.1").unwrap();
    assert!(!fabric.is_empty());
    let quilt = loaders::versions("quilt", "1.21.1").unwrap();
    assert!(!quilt.is_empty());
    assert!(!loaders::versions("neoforge", "1.21.1").unwrap().is_empty());
    assert!(!loaders::versions("forge", "1.20.1").unwrap().is_empty());
    let dir = tempfile::tempdir().unwrap();
    let dirs = Dirs::new(dir.path());
    let id = loaders::install_profile(&dirs, "fabric", "1.21.1", &fabric[0]).unwrap();
    assert!(id.starts_with("fabric-loader-"), "{id}");
    assert!(dirs.version_json(&id).is_file());
}

#[test]
#[ignore]
fn modrinth_search_versions_and_updates() {
    let found = modrinth::search("sodium", "mod", Some("1.21.1"), Some("fabric"), "relevance", 0).unwrap();
    let hits = found["hits"].as_array().unwrap();
    assert!(!hits.is_empty());
    let id = hits[0]["id"].as_str().unwrap();
    let versions = modrinth::project_versions(id, &["fabric"], Some("1.21.1")).unwrap();
    assert!(!versions.is_empty());
    let file = versions[0].primary_file().unwrap();
    assert!(modrinth::host_allowed(&file.url), "{}", file.url);
    assert!(file.sha512.is_some());
    assert!(modrinth::project(id).unwrap()["title"].is_string());
}
