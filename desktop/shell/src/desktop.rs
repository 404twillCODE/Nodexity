//! Window, tray, dialogs, links and quitting: what `main.js` did around the pages.
use nodexity_core::{config::Store, process::Manager};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager as _, State, Url, Window, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

const TRAY: &str = "nodexity";

/// Set once the user has chosen to quit, so closing no longer asks or hides.
#[derive(Default)]
pub struct Quitting(pub AtomicBool);

fn test_run() -> bool {
    std::env::var_os("NODEXITY_DATA_DIR").is_some()
}

fn setting(app: &AppHandle, key: &str) -> bool {
    app.state::<Arc<Store>>().app_settings().is_ok_and(|s| s[key] == true)
}

pub fn apply_settings(app: &AppHandle, settings: &Value) {
    crate::discord::apply(app, settings);
    if settings["minimizeToTray"] != true {
        app.remove_tray_by_id(TRAY);
    }
    // Never register a login item for a run on throwaway data.
    if let Some(start) = settings["startWithWindows"].as_bool().filter(|_| !test_run()) {
        let login = app.autolaunch();
        let result = match (start, login.is_enabled().unwrap_or(false)) {
            (true, false) => login.enable(),
            (false, true) => login.disable(),
            _ => Ok(()),
        };
        if let Err(e) = result {
            eprintln!("Could not change start with the computer: {e}");
        }
    }
}

pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return crate::window::reopen(app);
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "show", "Show Nodexity", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Nodexity")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(cfg!(target_os = "linux")) // Linux reports no clicks.
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show(app),
            "quit" => {
                app.state::<Quitting>().0.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Whether the tray icon is there, making it if need be.
pub fn ensure_tray(app: &AppHandle) -> bool {
    if app.tray_by_id(TRAY).is_some() {
        return true;
    }
    // Linux without an indicator library panics here instead of returning an error.
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_tray(app)));
    let made = matches!(built, Ok(Ok(())));
    if !made {
        eprintln!("Could not create the tray icon");
    }
    made
}

/// Hides to the tray. The window stays if there is no tray to bring it back from.
fn hide_to_tray(window: &Window) {
    if ensure_tray(window.app_handle()) {
        let _ = window.hide();
    }
}

/// The title bar's minimize button. Linux on Wayland does not tell an app it was minimized, so
/// the tray setting is honoured here rather than only on the window event.
pub fn minimize(window: &Window) -> tauri::Result<()> {
    if setting(window.app_handle(), "minimizeToTray") {
        hide_to_tray(window);
        return Ok(());
    }
    window.minimize()
}

pub fn window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    if app.state::<Quitting>().0.load(Ordering::SeqCst) {
        return;
    }
    // A window for one part just closes. Only the main window asks, hides, or takes the rest along.
    if window.label() != "main" {
        return;
    }
    if matches!(event, WindowEvent::Destroyed) && !app.state::<crate::window::Replacing>().0.load(Ordering::SeqCst) {
        for (label, other) in app.webview_windows() {
            if label.starts_with("part-") {
                let _ = other.destroy();
            }
        }
    }
    match event {
        // There is no minimize event; a minimize arrives as a resize.
        WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) && setting(app, "minimizeToTray") => {
            hide_to_tray(window);
        }
        WindowEvent::CloseRequested { api, .. } => {
            if setting(app, "minimizeToTray") {
                api.prevent_close();
                hide_to_tray(window);
            } else if !app.state::<Manager>().running_names().is_empty() {
                api.prevent_close();
                let _ = app.emit_to("main", "close-prompt", ());
            }
        }
        _ => {}
    }
}

#[tauri::command]
pub fn close_prompt_response(app: AppHandle, quitting: State<Quitting>, confirmed: bool) {
    if confirmed {
        quitting.0.store(true, Ordering::SeqCst);
        app.exit(0);
    }
}

/// Stops the servers this copy started before the app goes away. Others may belong to another copy.
pub fn stop_all(app: &AppHandle) {
    let Some(manager) = app.try_state::<Manager>() else { return };
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    let running = manager.running_names();
    let manager = &*manager;
    std::thread::scope(|scope| {
        for name in &running {
            scope.spawn(move || manager.stop_for_exit(name));
        }
    });
    // A world restore or plugin swap cut off halfway would leave files missing, so let it finish.
    while manager.changing() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn picked(path: Option<tauri_plugin_dialog::FilePath>) -> Value {
    match path.and_then(|p| p.into_path().ok()) {
        Some(path) => json!({ "success": true, "path": path }),
        None => json!({ "success": false, "canceled": true }),
    }
}

// Async so the blocking dialog does not run on the main thread, which has to draw it.
#[tauri::command(async)]
pub fn show_folder_dialog(window: tauri::WebviewWindow, options: Option<Value>) -> Value {
    let options = options.unwrap_or_default();
    let mut dialog = window.dialog().file().set_parent(&window).set_title(options["title"].as_str().unwrap_or("Select Folder"));
    if let Some(path) = options["defaultPath"].as_str() {
        dialog = dialog.set_directory(path);
    }
    picked(dialog.blocking_pick_folder())
}

#[tauri::command(async)]
pub fn select_jar_file(window: tauri::WebviewWindow) -> Value {
    picked(
        window.dialog().file().set_parent(&window).set_title("Select Server JAR File")
            .add_filter("JAR Files", &["jar"])
            .add_filter("All Files", &["*"])
            .blocking_pick_file(),
    )
}

fn web_address(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    if !web_address(&url) {
        return Err("Only web links can be opened".into());
    }
    open::that_detached(url).map_err(|e| e.to_string())
}

/// The app's own pages load; any other web page goes to the browser.
pub fn allow_navigation(url: &Url) -> bool {
    let own = matches!(url.host_str(), Some("tauri.localhost" | "localhost")) || !web_address(url.as_str());
    if !own {
        let _ = open::that_detached(url.as_str());
    }
    own
}
