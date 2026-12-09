//! The Java download screen's commands.
use nodexity_core::{config::Store, javaget};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{AppHandle, Emitter, State};

/// One download run at a time; the second flag asks it to stop.
#[derive(Default)]
pub struct Downloading(AtomicBool, AtomicBool);

#[tauri::command]
pub fn stop_java_download(busy: State<Downloading>) {
    busy.1.store(true, Ordering::SeqCst);
}

/// Clears the flag however the download run ends.
struct Running<'a>(&'a AtomicBool);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Each version Nodexity can download, whether it already has it, and its size; and whether a
/// download is running.
#[tauri::command(async)]
pub fn java_offers(store: State<Arc<Store>>, busy: State<Downloading>) -> Value {
    // Held while tidying, so a download cannot begin in a folder being removed.
    if !busy.0.swap(true, Ordering::SeqCst) {
        let running = Running(&busy.0);
        javaget::tidy(&store);
        drop(running);
    }
    // A Java already on the computer counts, not only the ones Nodexity downloaded.
    let present = nodexity_core::java::installed(&store);
    let rows: Vec<Value> = javaget::MAJORS.iter().map(|&major| {
        if javaget::have(&store, major) {
            return json!({ "major": major, "installed": true });
        }
        if let Some(found) = present.iter().find(|r| r.major == major) {
            return json!({ "major": major, "installed": true, "found": found.version });
        }
        match javaget::offer(major) {
            Ok(o) => json!({ "major": major, "installed": false, "size": o.size, "publisher": o.publisher }),
            Err(error) => json!({ "major": major, "installed": false, "error": error }),
        }
    }).collect();
    json!({ "rows": rows, "busy": busy.0.load(Ordering::SeqCst) })
}

#[tauri::command(async)]
pub fn install_javas(app: AppHandle, store: State<Arc<Store>>, busy: State<Downloading>, majors: Vec<u32>) -> Value {
    if busy.0.swap(true, Ordering::SeqCst) {
        return json!({ "success": false, "error": "Java is already being downloaded." });
    }
    let running = Running(&busy.0);
    busy.1.store(false, Ordering::SeqCst);
    // One that fails does not stop the others.
    let results: Vec<Value> = majors.iter().map(|&major| {
        let wanted = || if busy.1.load(Ordering::SeqCst) { Err(javaget::STOPPED.to_string()) } else { javaget::offer(major) };
        let result = wanted().and_then(|offer| {
            let tell = |done: u64| {
                let _ = app.emit("java-progress", json!({ "major": major, "done": done, "total": offer.size }));
            };
            tell(0);
            javaget::install(&store, &offer, &tell, &busy.1)
        });
        let _ = app.emit("java-progress", json!({ "major": major, "finished": true, "error": result.as_ref().err() }));
        json!({ "major": major, "success": result.is_ok(), "error": result.err() })
    }).collect();
    drop(running);
    // A screen opened during the run reloads its list on this.
    let _ = app.emit("java-progress", json!({ "all": true }));
    json!({ "success": results.iter().all(|r| r["success"] == true), "results": results })
}
