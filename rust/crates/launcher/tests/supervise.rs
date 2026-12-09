//! Process supervision without a real game or account: a stand-in program is run the way the game is.
use nodexity_launcher::{layout::Dirs, Launcher};
use serde_json::{json, Value};
use std::{process::Command, sync::{Arc, Mutex}, time::{Duration, Instant}};

type Events = Arc<Mutex<Vec<Value>>>;

fn launcher(dir: &std::path::Path) -> (Launcher, Events) {
    let events: Events = Arc::new(Mutex::new(vec![]));
    let sink = events.clone();
    (Launcher::new(dir, Arc::new(move |_e: &str, p: Value| sink.lock().unwrap().push(p))), events)
}

fn shell(script: &str) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", script]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        c
    }
}

fn wait_for(events: &Events, state: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(e) = events.lock().unwrap().iter().find(|e| e["kind"] == "state" && e["state"] == state) {
            return e.clone();
        }
        assert!(Instant::now() < end, "no {state} event: {:?}", events.lock().unwrap());
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_clean_exit_is_stopped_not_crashed_and_lines_reach_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let (l, events) = launcher(dir.path());
    l.supervise_detached("a", shell("echo hello from the game")).unwrap();
    wait_for(&events, "running");
    wait_for(&events, "stopped");
    assert!(l.log_lines("a").iter().any(|x| x.contains("hello from the game")));
    assert!(!events.lock().unwrap().iter().any(|e| e["state"] == "crashed"));
}

#[test]
fn a_failing_exit_is_a_crash_and_names_the_reason_from_the_report() {
    let dir = tempfile::tempdir().unwrap();
    let (l, events) = launcher(dir.path());
    let reports = Dirs::new(dir.path()).game_dir("b").join("crash-reports");
    std::fs::create_dir_all(&reports).unwrap();
    // A report from an earlier run must not be blamed.
    std::fs::write(reports.join("crash-old.txt"), "Description: Last week's problem\n").unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let slow = if cfg!(windows) { "ping -n 3 127.0.0.1 > nul & exit 3" } else { "sleep 2; exit 3" };
    l.supervise_detached("b", shell(slow)).unwrap();
    std::fs::write(reports.join("crash-2026.txt"), "---- Minecraft Crash Report ----\nTime: now\nDescription: Exception in server tick loop\n").unwrap();
    let e = wait_for(&events, "crashed");
    let message = e["message"].as_str().unwrap();
    assert!(message.contains("Exception in server tick loop") && !message.contains("Last week"), "{message}");
}

#[test]
fn a_crash_without_a_report_still_gives_the_exit_code() {
    let dir = tempfile::tempdir().unwrap();
    let (l, events) = launcher(dir.path());
    l.supervise_detached("c", shell("exit 7")).unwrap();
    let e = wait_for(&events, "crashed");
    assert!(e["message"].as_str().unwrap().contains("code 7"));
}

#[test]
fn stop_ends_a_running_process_and_is_not_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let (l, events) = launcher(dir.path());
    let long = if cfg!(windows) { let mut c = Command::new("ping"); c.args(["-n", "60", "127.0.0.1"]); c } else { let mut c = Command::new("sleep"); c.arg("60"); c };
    l.supervise_detached("d", long).unwrap();
    wait_for(&events, "running");
    assert!(l.call("play", json!({ "id": "d" }))["success"] == json!(false));
    l.call("stop", json!({ "id": "d" }));
    wait_for(&events, "stopped");
    assert!(!events.lock().unwrap().iter().any(|e| e["state"] == "crashed"));
}
