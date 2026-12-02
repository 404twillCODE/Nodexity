#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use nodexity_core::{config::Store, java, servers};
use serde_json::{json, Map, Value};
use std::{env, fs};
use tauri::{Emitter, State, WebviewUrl, WebviewWindowBuilder};

type Reply<T> = Result<T, String>;

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command(async)]
fn check_java(store: State<Store>) -> Value {
    let found = java::newest(&store);
    json!({ "installed": found.is_some(), "version": found.map(|r| r.version) })
}

#[tauri::command]
fn is_setup_complete(store: State<Store>) -> bool {
    store.is_setup_complete()
}

#[tauri::command]
fn get_app_settings(store: State<Store>) -> Reply<Value> {
    store.app_settings().map_err(text)
}

#[tauri::command]
fn save_app_settings(app: tauri::AppHandle, store: State<Store>, settings: Map<String, Value>) -> Reply<Value> {
    let updated = store.save_app_settings(&settings).map_err(text)?;
    app.emit("app-settings-updated", &updated).map_err(text)?;
    Ok(updated)
}

#[tauri::command]
fn complete_setup(app: tauri::AppHandle, store: State<Store>, settings: Option<Map<String, Value>>) -> Reply<Value> {
    store.complete_setup(settings.as_ref()).map_err(text)?;
    let updated = store.app_settings().map_err(text)?;
    app.emit("app-settings-updated", &updated).map_err(text)?;
    Ok(updated)
}

#[tauri::command]
fn reset_setup(store: State<Store>) -> Reply<()> {
    store.reset_setup().map_err(text)
}

#[tauri::command(async)]
fn list_servers(store: State<Store>) -> Vec<Value> {
    servers::list(&store).unwrap_or_default()
}

#[tauri::command]
fn window_action(window: tauri::WebviewWindow, action: String) -> Reply<()> {
    match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" if window.is_maximized().map_err(text)? => window.unmaximize(),
        "maximize" => window.maximize(),
        "close" => window.close(),
        _ => Ok(()),
    }
    .map_err(text)
}

/// CI start check: when `NODEXITY_SMOKE_FILE` is set, the page reports what it rendered and the app exits.
#[tauri::command]
fn smoke_enabled() -> bool {
    env::var_os("NODEXITY_SMOKE_FILE").is_some()
}

#[tauri::command]
fn smoke_report(app: tauri::AppHandle, report: Value) -> Reply<()> {
    let file = env::var_os("NODEXITY_SMOKE_FILE").ok_or("not a smoke run")?;
    fs::write(file, report.to_string()).map_err(text)?;
    app.exit(0);
    Ok(())
}

/// `NODEXITY_TEST_WINDOW=x,y,width,height` in physical pixels, for local test runs.
fn test_window() -> Option<[i32; 4]> {
    let v = env::var("NODEXITY_TEST_WINDOW").ok()?;
    let parts: Vec<i32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    parts.try_into().ok()
}

fn main() {
    tauri::Builder::default()
        .manage(Store::from_env())
        .invoke_handler(tauri::generate_handler![
            check_java, is_setup_complete, get_app_settings, save_app_settings, complete_setup,
            reset_setup, list_servers, window_action, smoke_enabled, smoke_report
        ])
        .setup(|app| {
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Nodexity")
                .inner_size(1400.0, 900.0)
                .min_inner_size(1200.0, 700.0)
                .decorations(false)
                .visible(false)
                .initialization_script(include_str!("shim.js"))
                .build()?;
            if let Some([x, y, w, h]) = test_window() {
                window.set_min_size(None::<tauri::Size>)?;
                window.set_position(tauri::PhysicalPosition::new(x, y))?;
                window.set_size(tauri::PhysicalSize::new(w as u32, h as u32))?;
            }
            window.show()?;
            if let Some(file) = env::var_os("NODEXITY_SMOKE_FILE") {
                // A page that never reports must fail the check instead of hanging it.
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(90));
                    if !std::path::Path::new(&file).exists() {
                        handle.exit(1);
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Nodexity");
}
