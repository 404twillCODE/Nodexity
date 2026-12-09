//! Bring-your-own playit.gg: find or choose a playit the person already has, run it as a child
//! process of Nodexity, and stop it when the app exits. Nothing here downloads or installs playit.
use nodexity_core::{config::Store, playit};
use serde_json::{json, Map, Value};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Manager as _, State};
use tauri_plugin_dialog::DialogExt;

fn saved_path(store: &Store) -> Option<PathBuf> {
    let settings = store.app_settings().ok()?;
    settings["playitPath"].as_str().filter(|p| !p.is_empty()).map(PathBuf::from)
}

fn remember(store: &Store, path: &str) -> Result<(), String> {
    let mut change = Map::new();
    change.insert("playitPath".into(), json!(path));
    store.save_app_settings(&change).map(|_| ()).map_err(|e| format!("Could not save the choice: {e}"))
}

fn status(agent: &playit::Agent, store: &Store) -> Value {
    let mut status = agent.status(saved_path(store).as_deref());
    status["success"] = json!(true);
    status
}

#[tauri::command(async)]
pub fn playit_status(agent: State<playit::Agent>, store: State<Arc<Store>>) -> Value {
    status(&agent, &store)
}

/// Looks for a playit the person already installed. Saves what it finds.
#[tauri::command(async)]
pub fn playit_find(agent: State<playit::Agent>, store: State<Arc<Store>>) -> Value {
    match playit::find() {
        Some(path) => match remember(&store, &path.display().to_string()) {
            Ok(()) => status(&agent, &store),
            Err(e) => json!({ "success": false, "error": e }),
        },
        None => json!({ "success": false, "error": "Nodexity could not find playit on this computer. Install it from playit.gg, then try again, or choose the file yourself." }),
    }
}

/// Lets the person choose the playit program.
#[tauri::command(async)]
pub fn playit_pick(window: tauri::WebviewWindow, agent: State<playit::Agent>, store: State<Arc<Store>>) -> Value {
    let mut dialog = window.dialog().file().set_parent(&window).set_title("Choose the playit program");
    if cfg!(windows) {
        dialog = dialog.add_filter("Programs", &["exe"]).add_filter("All files", &["*"]);
    }
    let Some(path) = dialog.blocking_pick_file().and_then(|p| p.into_path().ok()) else {
        return json!({ "success": false, "canceled": true });
    };
    if !path.is_file() {
        return json!({ "success": false, "error": "That is not a file. Choose the playit program itself." });
    }
    match remember(&store, &path.display().to_string()) {
        Ok(()) => status(&agent, &store),
        Err(e) => json!({ "success": false, "error": e }),
    }
}

#[tauri::command(async)]
pub fn playit_start(agent: State<playit::Agent>, store: State<Arc<Store>>) -> Value {
    let Some(path) = saved_path(&store) else {
        return json!({ "success": false, "error": "Nodexity does not know where playit is yet. Do step 2 first." });
    };
    match agent.start(&path) {
        Ok(()) => status(&agent, &store),
        Err(e) => json!({ "success": false, "error": e }),
    }
}

#[tauri::command(async)]
pub fn playit_stop(agent: State<playit::Agent>, store: State<Arc<Store>>) -> Value {
    agent.stop();
    status(&agent, &store)
}

/// On exit the agent goes with the app.
pub fn stop_all(app: &AppHandle) {
    if let Some(agent) = app.try_state::<playit::Agent>() {
        agent.stop();
    }
}
