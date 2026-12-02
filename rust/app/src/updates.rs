//! Update commands for the page: check, install, restart, patch notes.
use crate::desktop::Quitting;
use nodexity_core::{config::Store, update};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    process::Command,
    sync::{atomic::Ordering, Arc, Mutex},
};
use tauri::{AppHandle, Manager as _, State};

const NOTES: &str = include_str!("../../../PATCH-NOTES.md");

#[derive(Default)]
pub struct Updates {
    /// Notes for versions this person has not seen yet, worked out once at start.
    unseen: Mutex<Vec<Value>>,
    /// Set after an update is in place: what to start once this copy has stopped.
    restart: Mutex<Option<PathBuf>>,
}

/// The file or app folder an update replaces. `None` where we cannot replace ourselves.
fn target() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::current_exe().ok()
    } else if cfg!(target_os = "macos") {
        let exe = std::env::current_exe().ok()?;
        // A quarantined app runs from a read-only copy that cannot be updated.
        if exe.to_string_lossy().contains("/AppTranslocation/") {
            return None;
        }
        exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
    } else {
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    }
}

fn test_feed() -> Option<String> {
    std::env::var_os("NODEXITY_DATA_DIR")?;
    std::env::var("NODEXITY_UPDATE_FEED").ok()
}

pub fn start(app: &AppHandle) {
    if let Some(target) = target() {
        update::clean_up(&target);
    }
    let store = app.state::<Arc<Store>>();
    let version = app.package_info().version.to_string();
    let unseen = update::unseen(&store.dir, &version, store.is_setup_complete(), NOTES);
    *app.state::<Updates>().unseen.lock().unwrap_or_else(|e| e.into_inner()) = unseen;
}

/// Starts the new copy. Called last, after the servers have stopped.
pub fn restart(app: &AppHandle) {
    let Some(updates) = app.try_state::<Updates>() else { return };
    let Some(path) = updates.restart.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    let started = if cfg!(target_os = "macos") {
        Command::new("open").arg("-n").arg(&path).spawn()
    } else {
        Command::new(&path).spawn()
    };
    if let Err(e) = started {
        eprintln!("Could not start the new version: {e}");
    }
}

#[tauri::command]
pub fn get_app_info(app: AppHandle, updates: State<Updates>) -> Value {
    json!({
        "version": app.package_info().version.to_string(),
        "notes": update::notes(NOTES),
        "unseen": std::mem::take(&mut *updates.unseen.lock().unwrap_or_else(|e| e.into_inner())),
    })
}

#[tauri::command(async)]
pub fn check_for_update(app: AppHandle) -> Value {
    match update::check(&app.package_info().version.to_string(), test_feed().as_deref()) {
        Ok(Some(found)) => json!({ "success": true, "version": found.version, "canInstall": target().is_some() }),
        Ok(None) => json!({ "success": true, "version": null }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

#[tauri::command(async)]
pub fn install_update(app: AppHandle) -> Value {
    let result = (|| {
        let found = update::check(&app.package_info().version.to_string(), test_feed().as_deref())?
            .ok_or("There is no newer version")?;
        let target = target().ok_or("This copy cannot update itself")?;
        update::install(&found, &target)?;
        Ok::<_, String>(target)
    })();
    match result {
        Ok(target) => {
            *app.state::<Updates>().restart.lock().unwrap_or_else(|e| e.into_inner()) = Some(target);
            app.state::<Quitting>().0.store(true, Ordering::SeqCst);
            app.exit(0);
            json!({ "success": true })
        }
        Err(error) => json!({ "success": false, "error": error }),
    }
}

#[tauri::command]
pub fn open_download_page() -> Result<(), String> {
    open::that_detached(update::PAGE).map_err(|e| e.to_string())
}
