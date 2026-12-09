//! Starts a real Java process (a tiny stand-in server) and drives it like a Minecraft server.
use nodexity_core::{config::Store, process::Manager};
use serde_json::json;
use std::{
    fs,
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const FAKE: &str = r#"
public class Fake {
    public static void main(String[] args) throws Exception {
        System.out.println("[INFO]: Done (0.1s)! For help, type help");
        var in = new java.io.BufferedReader(new java.io.InputStreamReader(System.in));
        String line;
        while ((line = in.readLine()) != null) {
            if (line.equals("stop")) { System.out.println("Stopping server"); return; }
            if (line.equals("list")) System.out.println("[INFO]: There are 1 of a max of 7 players online: x");
            else System.out.println("got " + line);
        }
    }
}
"#;

/// `jar` is often not on PATH even when `java` is, so ask Java where it lives.
fn jar_tool() -> std::path::PathBuf {
    let out = Command::new("java").args(["-XshowSettings:properties", "-version"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    let home = text.lines().find_map(|l| l.trim().strip_prefix("java.home = ")).unwrap();
    std::path::Path::new(home).join("bin").join("jar")
}

fn wait_for(what: &str, check: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !check() {
        assert!(Instant::now() < until, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn start_command_stop_kill_delete() {
    let t = tempfile::tempdir().unwrap();
    let server = t.path().join("servers").join("alpha");
    fs::create_dir_all(&server).unwrap();
    fs::write(t.path().join("Fake.java"), FAKE).unwrap();
    let run = |tool: &str, args: &[&str]| Command::new(tool).args(args).current_dir(t.path()).status();
    if !run("javac", &["--release", "17", "Fake.java"]).is_ok_and(|s| s.success()) {
        assert!(std::env::var_os("CI").is_none(), "CI must have a JDK");
        eprintln!("SKIPPED: no JDK");
        return;
    }
    let jar = server.join("server.jar");
    let packed = run(jar_tool().to_str().unwrap(), &["--create", "--file", jar.to_str().unwrap(), "--main-class", "Fake", "Fake.class"]);
    assert!(packed.unwrap().success());

    let store = Arc::new(Store::new(t.path()));
    store.patch_server("alpha", json!({ "serverType": "manual", "ramGB": 1 })).unwrap();
    let seen = Arc::new(Mutex::new(String::new()));
    let sink = seen.clone();
    let manager = Manager::new(store.clone(), Arc::new(move |_, _, text| sink.lock().unwrap().push_str(text)));
    let status = || store.server("alpha").unwrap()["status"].clone();

    let started = manager.start("alpha", None);
    assert_eq!(started["success"], true, "{started}");
    wait_for("RUNNING", || status() == "RUNNING");
    assert_eq!(manager.start("alpha", None)["error"], "Server is already running");
    manager.send_command("alpha", "say hi");
    wait_for("command echo", || seen.lock().unwrap().contains("got say hi"));
    let players = manager.player_count("alpha");
    assert_eq!((players["online"].as_u64(), players["max"].as_u64()), (Some(1), Some(7)), "{players}");
    // The answer to the app's own question stays out of the console.
    assert!(!seen.lock().unwrap().contains("players online"));

    assert_eq!(manager.stop("alpha")["success"], true);
    assert!(!manager.is_running("alpha"));
    assert_eq!(status(), "STOPPED");
    assert!(manager.logs("alpha", None)["lines"].to_string().contains("Stopping server"));

    assert_eq!(manager.restart("alpha", None)["success"], true);
    let pid = manager.pid("alpha").unwrap();
    assert_eq!(manager.kill("alpha")["success"], true);
    wait_for("process gone", || !nodexity_core::process::java_alive(pid));

    assert_eq!(manager.delete("..")["success"], false);
    assert_eq!(manager.delete("alpha")["success"], true);
    assert!(!server.exists() && store.server("alpha").is_none());
}
