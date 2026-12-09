//! The optional parts: the Minecraft launcher and the ARK server manager. A part left out of the
//! build answers its commands with a plain message, so the screens never meet a missing command.
use serde_json::{json, Value};
use tauri::{AppHandle, Manager as _};

#[cfg(any(feature = "launcher", feature = "ark"))]
#[cfg(feature = "launcher")]
use tauri::Emitter as _;

/// Creates the parts' state, in the app's data folder.
pub fn setup(app: &AppHandle, data_dir: &std::path::Path) {
    #[cfg(feature = "launcher")]
    {
        let handle = app.clone();
        app.manage(nodexity_launcher::Launcher::new(
            data_dir.to_path_buf(),
            std::sync::Arc::new(move |event: &str, payload: Value| {
                let _ = handle.emit(event, payload);
            }),
        ));
    }
    #[cfg(feature = "ark")]
    app.manage(nodexity_ark::Ark::new(data_dir.join("ark")));
    #[cfg(not(any(feature = "launcher", feature = "ark")))]
    let _ = (app, data_dir);
}

/// Saves and stops the ARK servers this copy started, before the app goes away.
pub fn stop_all(app: &AppHandle) {
    #[cfg(feature = "ark")]
    if let Some(ark) = app.try_state::<nodexity_ark::Ark>() {
        ark.stop_all();
    }
    #[cfg(not(feature = "ark"))]
    let _ = app;
}

/// Which parts this build has, so the screens can hide the others.
#[tauri::command]
pub fn app_parts() -> Value {
    json!({ "minecraft": cfg!(feature = "minecraft"), "launcher": cfg!(feature = "launcher"), "ark": cfg!(feature = "ark") })
}

#[tauri::command(async)]
pub fn launcher_call(app: AppHandle, command: String, args: Option<Value>) -> Value {
    #[cfg(feature = "launcher")]
    if let Some(launcher) = app.try_state::<nodexity_launcher::Launcher>() {
        return launcher.call(&command, args.unwrap_or_default());
    }
    let _ = (app, command, args);
    json!({ "success": false, "error": "The launcher is not part of this copy of Nodexity." })
}

#[tauri::command(async)]
pub fn launcher_pick_pack(window: tauri::WebviewWindow) -> Value {
    use tauri_plugin_dialog::DialogExt;
    match window.dialog().file().set_parent(&window).set_title("Choose a modpack")
        .add_filter("Modrinth modpack", &["mrpack"]).blocking_pick_file().and_then(|p| p.into_path().ok())
    {
        Some(path) => json!({ "success": true, "path": path }),
        None => json!({ "success": false, "canceled": true }),
    }
}

#[tauri::command(async)]
pub fn ark_call(app: AppHandle, name: String, args: Option<Value>) -> Result<Value, String> {
    #[cfg(feature = "ark")]
    if let Some(ark) = app.try_state::<nodexity_ark::Ark>() {
        return nodexity_ark::api::call(&ark, &name, &args.unwrap_or_default());
    }
    let _ = (app, name, args);
    Err("ARK is not part of this copy of Nodexity.".into())
}
