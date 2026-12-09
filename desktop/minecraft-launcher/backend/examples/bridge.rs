//! A tiny local web bridge for looking at the launcher screens in a browser against the REAL backend.
//! It is a test tool, not part of the app. `POST /call` {command,args} runs `Launcher::call`;
//! `GET /events?since=N` returns the events after the first N. Data goes to the folder given.
//! Run: `cargo run -p nodexity-launcher --example bridge -- <data dir> <port>`
use nodexity_launcher::Launcher;
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::TcpListener, sync::{Arc, Mutex}};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("data dir");
    let data_dir = dir.clone();
    let port = args.next().unwrap_or("4178".into());
    let events: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
    let sink = events.clone();
    let l = Arc::new(Launcher::new(dir, Arc::new(move |_e: &str, p: Value| sink.lock().unwrap().push(p))));
    let server = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    println!("bridge on {port}");
    for conn in server.incoming().flatten() {
        let (l, events, data_dir) = (l.clone(), events.clone(), data_dir.clone());
        std::thread::spawn(move || {
            let mut conn = conn;
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head, body) = loop {
                let n = conn.read(&mut chunk).unwrap_or(0);
                if n == 0 { return; }
                buf.extend_from_slice(&chunk[..n]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..p]).to_string();
                    let want = head.lines().find_map(|h| h.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    while buf.len() < p + 4 + want {
                        let n = conn.read(&mut chunk).unwrap_or(0);
                        if n == 0 { break; }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    break (head, buf[p + 4..].to_vec());
                }
            };
            let first = head.lines().next().unwrap_or("").to_string();
            let out = if first.starts_with("OPTIONS") {
                String::new()
            } else if first.contains("/spam") {
                // A stand-in "game" that prints a lot, to watch how the log screen copes.
                let id = first.split("id=").nth(1).and_then(|s| s.split([' ', '&']).next()).unwrap_or("x").to_string();
                let mut cmd = if cfg!(windows) {
                    let mut c = std::process::Command::new("cmd");
                    c.args(["/C", "for /L %i in (1,1,5000) do @echo [12:00:00] [Render thread/INFO]: line %i of the spam"]);
                    c
                } else {
                    let mut c = std::process::Command::new("sh");
                    c.args(["-c", "i=1; while [ $i -le 5000 ]; do echo \"[12:00:00] [Render thread/INFO]: line $i of the spam\"; i=$((i+1)); done"]);
                    c
                };
                let _ = &mut cmd;
                json!({ "ok": l.supervise_detached(&id, cmd).is_ok() }).to_string()
            } else if first.contains("/crash") {
                // A stand-in game that leaves a crash report and exits with an error.
                let id = first.split("id=").nth(1).and_then(|s| s.split([' ', '&']).next()).unwrap_or("x").to_string();
                let reports = nodexity_launcher::layout::Dirs::new(std::path::Path::new(&data_dir)).game_dir(&id).join("crash-reports");
                let _ = std::fs::create_dir_all(&reports);
                let _ = std::fs::write(reports.join("crash-test.txt"), "---- Minecraft Crash Report ----
Description: Ticking entity
");
                let mut c = std::process::Command::new(if cfg!(windows) { "cmd" } else { "sh" });
                c.args([if cfg!(windows) { "/C" } else { "-c" }, "exit 3"]);
                json!({ "ok": l.supervise_detached(&id, c).is_ok() }).to_string()
            } else if first.contains("/call") {
                let v: Value = serde_json::from_slice(&body).unwrap_or(json!({}));
                l.call(v["command"].as_str().unwrap_or(""), v["args"].clone()).to_string()
            } else {
                let since = first.split("since=").nth(1).and_then(|s| s.split(' ').next()).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                let all = events.lock().unwrap();
                json!({ "next": all.len(), "events": all.iter().skip(since).collect::<Vec<_>>() }).to_string()
            };
            let _ = write!(conn, "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", out.len(), out);
        });
    }
}
