#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod desktop;
mod selftest;
mod discord;
mod javacmd;
mod parts;
mod playit;
mod updates;
mod window;

use nodexity_core::{config::Store, download, java, process::Manager, servers, system};
use serde_json::{json, Map, Value};
use std::{env, fs, sync::Arc};
use tauri::{Emitter, Manager as _, State};

type Reply<T> = Result<T, String>;

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command(async)]
fn check_text(file_name: String, content: String) -> Option<String> {
    nodexity_core::check::problem(&file_name, &content)
}

#[tauri::command(async)]
fn check_java(store: State<Arc<Store>>) -> Value {
    let found = java::newest(&store);
    json!({ "installed": found.is_some(), "version": found.map(|r| r.version) })
}

#[tauri::command(async)]
fn java_needs(store: State<Arc<Store>>, kind: String, versions: Vec<String>) -> Value {
    json!(java::too_new(&kind, &versions, java::newest(&store).map_or(0, |r| r.major)))
}

#[tauri::command]
fn config_problem(store: State<Arc<Store>>) -> Option<String> {
    store.problem()
}

#[tauri::command]
fn is_setup_complete(store: State<Arc<Store>>) -> bool {
    store.is_setup_complete()
}

#[tauri::command]
fn get_app_settings(store: State<Arc<Store>>) -> Reply<Value> {
    store.app_settings().map_err(text)
}

#[tauri::command]
fn save_app_settings(app: tauri::AppHandle, store: State<Arc<Store>>, settings: Map<String, Value>) -> Reply<Value> {
    let updated = store.save_app_settings(&settings).map_err(text)?;
    desktop::apply_settings(&app, &updated);
    app.emit("app-settings-updated", &updated).map_err(text)?;
    Ok(updated)
}

#[tauri::command]
fn complete_setup(app: tauri::AppHandle, store: State<Arc<Store>>, settings: Option<Map<String, Value>>) -> Reply<Value> {
    store.complete_setup(settings.as_ref()).map_err(text)?;
    let updated = store.app_settings().map_err(text)?;
    desktop::apply_settings(&app, &updated);
    app.emit("app-settings-updated", &updated).map_err(text)?;
    Ok(updated)
}

#[tauri::command]
fn reset_setup(store: State<Arc<Store>>) -> Reply<()> {
    store.reset_setup().map_err(text)
}

#[tauri::command(async)]
fn list_servers(manager: State<Manager>) -> Vec<Value> {
    servers::list(&manager.store, Some(&manager)).unwrap_or_default()
}

#[tauri::command(async)]
fn start_server(manager: State<Manager>, server_name: String, ram_gb: Option<f64>) -> Value {
    manager.start(&server_name, ram_gb)
}

#[tauri::command(async)]
fn stop_server(manager: State<Manager>, server_name: String) -> Value {
    manager.stop(&server_name)
}

#[tauri::command(async)]
fn restart_server(manager: State<Manager>, server_name: String, ram_gb: Option<f64>) -> Value {
    manager.restart(&server_name, ram_gb)
}

#[tauri::command(async)]
fn kill_server(manager: State<Manager>, server_name: String) -> Value {
    manager.kill(&server_name)
}

#[tauri::command(async)]
fn delete_server(manager: State<Manager>, server_name: String) -> Value {
    manager.delete(&server_name)
}

#[tauri::command(async)]
fn send_server_command(manager: State<Manager>, server_name: String, command: String) -> Value {
    manager.send_command(&server_name, &command)
}

#[tauri::command(async)]
fn get_server_logs(manager: State<Manager>, server_name: String, max_lines: Option<usize>) -> Value {
    manager.logs(&server_name, max_lines)
}

#[tauri::command(async)]
fn get_player_count(manager: State<Manager>, server_name: String) -> Value {
    manager.player_count(&server_name)
}

#[tauri::command(async)]
fn find_available_port(manager: State<Manager>, start_port: Option<u32>) -> Option<u16> {
    manager.find_available_port(start_port)
}

/// Output is already pushed for every running server; this only answers whether it is running.
#[tauri::command]
fn setup_log_streaming(manager: State<Manager>, server_name: String) -> Value {
    if manager.is_running(&server_name) {
        json!({ "success": true })
    } else {
        json!({ "success": false, "error": "Server not running" })
    }
}

#[tauri::command]
fn get_server_config(store: State<Arc<Store>>, server_name: String) -> Value {
    store.server(&server_name).map_or(Value::Null, Value::Object)
}

/// Opens one part of the app in a window of its own. From a thread: making a window inside a
/// command can hang on Windows.
#[tauri::command]
fn open_part_window(app: tauri::AppHandle, part: String) {
    std::thread::spawn(move || {
        if let Err(e) = window::open_part(&app, &part) {
            eprintln!("Could not open the {part} window: {e}");
        }
    });
}

#[tauri::command]
fn window_action(window: tauri::WebviewWindow, action: String) -> Reply<()> {
    match action.as_str() {
        "minimize" if window.label() != "main" => window.minimize(),
        "minimize" => desktop::minimize(&window.as_ref().window()),
        "maximize" if window.is_maximized().map_err(text)? => window.unmaximize(),
        "maximize" => window.maximize(),
        "close" => window.close(),
        _ => Ok(()),
    }
    .map_err(text)
}

#[tauri::command(async)]
fn get_versions(kind: String) -> Reply<Vec<String>> {
    download::versions(&kind)
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn create_server(
    store: State<Arc<Store>>,
    server_name: String,
    server_type: Option<String>,
    version: Option<String>,
    ram_gb: Option<f64>,
    port: Option<u64>,
    manual_jar_path: Option<String>,
    display_name: Option<String>,
) -> Value {
    servers::create(&store, servers::NewServer {
        name: &server_name,
        kind: server_type.as_deref().unwrap_or("paper"),
        version: version.as_deref(),
        ram_gb,
        port,
        manual_jar: manual_jar_path.as_deref(),
        display_name: display_name.as_deref(),
    })
}

#[tauri::command(async)]
fn import_server(store: State<Arc<Store>>, source_folder_path: String, server_name: String) -> Value {
    servers::import(&store, &source_folder_path, &server_name)
}

#[tauri::command]
fn update_server_ram(store: State<Arc<Store>>, server_name: String, ram_gb: f64) -> Value {
    servers::update_ram(&store, &server_name, ram_gb)
}

#[tauri::command(async)]
fn update_server_details(store: State<Arc<Store>>, server_name: String, changes: Value) -> Value {
    servers::update_details(&store, &server_name, &changes)
}

#[tauri::command(async)]
fn get_system_info() -> Value {
    system::info()
}

#[tauri::command(async)]
fn get_server_usage(usage: State<system::Usage>, manager: State<Manager>, server_name: String) -> Value {
    usage.one(&manager, &server_name)
}

#[tauri::command(async)]
fn get_all_servers_usage(usage: State<system::Usage>, manager: State<Manager>) -> Value {
    usage.all(&manager)
}

#[tauri::command(async)]
fn get_servers_disk_usage(store: State<Arc<Store>>) -> Value {
    system::disk_usage(&store)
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

fn main() {
    let mut builder = tauri::Builder::default();
    // A second copy would fight over the same servers; it shows the first instead. Test runs
    // use their own data folder and may run beside an installed app, unless they are testing this.
    if env::var_os("NODEXITY_DATA_DIR").is_none() || env::var_os("NODEXITY_TEST_SINGLE_INSTANCE").is_some() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| desktop::show(app)));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .manage(system::Usage::default())
        .manage(desktop::Quitting::default())
        .manage(window::Replacing::default())
        .manage(discord::Bot::default())
        .manage(nodexity_core::playit::Agent::default())
        .manage(javacmd::Downloading::default())
        .manage(updates::Updates::default())
        .on_window_event(desktop::window_event)
        .invoke_handler(tauri::generate_handler![
            javacmd::java_offers, javacmd::install_javas, javacmd::stop_java_download, config_problem, check_text, check_java, java_needs, is_setup_complete, get_app_settings, save_app_settings, complete_setup,
            reset_setup, list_servers, start_server, stop_server, restart_server, kill_server,
            delete_server, send_server_command, get_server_logs, get_player_count,
            find_available_port, setup_log_streaming, get_server_config, get_versions, create_server,
            import_server, update_server_ram, update_server_details, window_action, open_part_window, get_system_info, get_server_usage,
            get_all_servers_usage, get_servers_disk_usage, desktop::show_folder_dialog,
            desktop::select_jar_file, desktop::open_external, desktop::close_prompt_response,
            updates::get_app_info, updates::check_for_update, updates::install_update,
            updates::open_download_page,
            commands::get_server_files,
            commands::read_server_file,
            commands::write_server_file,
            commands::read_server_file_binary,
            commands::write_server_file_binary,
            commands::read_server_file_nbt,
            commands::write_server_file_nbt,
            commands::list_worlds,
            commands::delete_world,
            commands::list_world_backups,
            commands::create_world,
            commands::switch_world,
            commands::rename_world,
            commands::back_up_world,
            commands::restore_world_backup,
            commands::delete_world_backup,
            commands::get_server_properties,
            commands::update_server_properties,
            commands::list_plugins,
            commands::set_plugin_enabled,
            commands::update_plugin,
            commands::check_plugin_updates,
            commands::set_mod_enabled,
            commands::update_mod,
            commands::check_mod_updates,
            commands::list_mods,
            commands::delete_plugin,
            commands::delete_mod,
            commands::check_jar_supports_plugins,
            commands::check_jar_supports_mods,
            commands::install_modrinth_plugin,
            commands::install_modrinth_mod,
            commands::install_essentials,
            commands::install_geyser_floodgate,
            commands::get_modrinth_plugins,
            commands::get_modrinth_mods, smoke_enabled, smoke_report,
            selftest::selftest_log, selftest::selftest_done,
            playit::playit_status, playit::playit_find, playit::playit_pick, playit::playit_start, playit::playit_stop,
            parts::app_parts, parts::launcher_call, parts::launcher_pick_pack, parts::ark_call
        ])
        .setup(|app| {
            let store = Arc::new(Store::from_env());
            let handle = app.handle().clone();
            app.manage(store.clone());
            parts::setup(app.handle(), &store.dir);
            updates::start(app.handle());
            let manager = Manager::new(store.clone(), Arc::new(move |name, kind, data| {
                let _ = handle.emit("server-log", json!({ "serverName": name, "type": kind, "data": data }));
            }));
            app.manage(manager.clone());
            std::thread::spawn(move || loop {
                for problem in system::run_backups(&store, &|name, copy| {
                    manager.while_copying(name, copy);
                }) {
                    eprintln!("Backup failed: {problem}");
                }
                std::thread::sleep(std::time::Duration::from_secs(5 * 60));
            });
            window::create(app.handle(), window::Place::default())?;
            if let Ok(settings) = app.state::<Arc<Store>>().app_settings() {
                desktop::apply_settings(app.handle(), &settings);
            }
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
            // A shutdown or "kill" takes the same path as Quit, so servers are saved and stopped.
            #[cfg(unix)]
            {
                let handle = app.handle().clone();
                ctrlc::set_handler(move || handle.exit(0))?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to run Nodexity")
        .run(|app, event| {
            // A crashed web view's window is being replaced; the app stays.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = &event {
                if app.state::<window::Replacing>().0.load(std::sync::atomic::Ordering::SeqCst) {
                    api.prevent_exit();
                }
            }
            // Covers the close button, the tray's Quit and Cmd+Q.
            if let tauri::RunEvent::Exit = event {
                desktop::stop_all(app);
                parts::stop_all(app);
                playit::stop_all(app);
                // Give up the one-copy lock first, or an updated copy could find us and quit.
                tauri_plugin_single_instance::destroy(app);
                updates::restart(app);
            }
        });
}
