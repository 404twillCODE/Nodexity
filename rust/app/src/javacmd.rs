//! The Java download screen's commands.
use nodexity_core::{config::Store, javaget};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{AppHandle, Emitter, State};

/// One download run at a time.
#[derive(Default)]
pub struct Downloading(AtomicBool);

/// Each version Nodexity can download, whether it already has it, and its size.
#[tauri::command(async)]
pub fn java_offers(store: State<Arc<Store>>) -> Value {
    let rows: Vec<Value> = javaget::MAJORS.iter().map(|&major| {
        if javaget::have(&store, major) {
            return json!({ "major": major, "installed": true });
        }
        match javaget::offer(major) {
            Ok(o) => json!({ "major": major, "installed": false, "size": o.size, "publisher": o.publisher }),
            Err(error) => json!({ "major": major, "installed": false, "error": error }),
        }
    }).collect();
    json!(rows)
}

#[tauri::command(async)]
pub fn install_javas(app: AppHandle, store: State<Arc<Store>>, busy: State<Downloading>, majors: Vec<u32>) -> Value {
    if busy.0.swap(true, Ordering::SeqCst) {
        return json!({ "success": false, "error": "Java is already being downloaded." });
    }
    // One that fails does not stop the others.
    let results: Vec<Value> = majors.iter().map(|&major| {
        let result = javaget::offer(major).and_then(|offer| {
            let tell = |done: u64| {
                let _ = app.emit("java-progress", json!({ "major": major, "done": done, "total": offer.size }));
            };
            tell(0);
            javaget::install(&store, &offer, &tell)
        });
        let _ = app.emit("java-progress", json!({ "major": major, "finished": true, "error": result.as_ref().err() }));
        json!({ "major": major, "success": result.is_ok(), "error": result.err() })
    }).collect();
    busy.0.store(false, Ordering::SeqCst);
    json!({ "success": results.iter().all(|r| r["success"] == true), "results": results })
}
