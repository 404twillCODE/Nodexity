//! Commands that are a straight call into the core.
use nodexity_core::{
    addons::{self, Kind},
    config::Store,
    files,
    process::Manager,
    worlds,
};
use serde_json::{json, Map, Value};
use std::sync::Arc;
use tauri::State;

#[tauri::command(async)]
pub fn get_server_files(store: State<Arc<Store>>, server_name: String, file_path: Option<String>) -> Value {
    files::list(&store, &server_name, file_path.as_deref().unwrap_or(""))
}

#[tauri::command(async)]
pub fn read_server_file(store: State<Arc<Store>>, server_name: String, file_path: String) -> Value {
    files::read_text(&store, &server_name, &file_path)
}

#[tauri::command(async)]
pub fn write_server_file(store: State<Arc<Store>>, server_name: String, file_path: String, content: String) -> Value {
    files::write_text(&store, &server_name, &file_path, &content)
}

#[tauri::command(async)]
pub fn read_server_file_binary(store: State<Arc<Store>>, server_name: String, file_path: String) -> Value {
    files::read_binary(&store, &server_name, &file_path)
}

#[tauri::command(async)]
pub fn write_server_file_binary(store: State<Arc<Store>>, server_name: String, file_path: String, content_base64: String, was_gzipped: Option<bool>) -> Value {
    files::write_binary(&store, &server_name, &file_path, &content_base64, was_gzipped == Some(true))
}

#[tauri::command(async)]
pub fn read_server_file_nbt(store: State<Arc<Store>>, server_name: String, file_path: String) -> Value {
    files::read_nbt(&store, &server_name, &file_path)
}

#[tauri::command(async)]
pub fn write_server_file_nbt(store: State<Arc<Store>>, server_name: String, file_path: String, parsed: Value) -> Value {
    files::write_nbt(&store, &server_name, &file_path, &parsed)
}

#[tauri::command(async)]
pub fn list_worlds(manager: State<Manager>, server_name: String) -> Value {
    // Asked before reading, so a half-moved world is never reported as a finished state.
    let changing = manager.is_changing(&server_name);
    let mut result = worlds::list(&manager.store, &server_name);
    result["changing"] = json!(changing || manager.is_changing(&server_name));
    result
}

#[tauri::command(async)]
pub fn list_world_backups(store: State<Arc<Store>>, server_name: String) -> Value {
    worlds::backups(&store, &server_name)
}

#[tauri::command(async)]
pub fn delete_world(manager: State<Manager>, server_name: String, world_name: String) -> Value {
    manager.while_stopped(&server_name, || worlds::delete(&manager.store, &server_name, &world_name))
}

#[tauri::command(async)]
pub fn create_world(manager: State<Manager>, server_name: String, world_name: String, seed: Option<String>) -> Value {
    manager.while_stopped(&server_name, || worlds::create(&manager.store, &server_name, &world_name, seed.as_deref().unwrap_or("")))
}

#[tauri::command(async)]
pub fn switch_world(manager: State<Manager>, server_name: String, world_name: String) -> Value {
    manager.while_stopped(&server_name, || worlds::switch(&manager.store, &server_name, &world_name))
}

#[tauri::command(async)]
pub fn rename_world(manager: State<Manager>, server_name: String, world_name: String, new_name: String) -> Value {
    manager.while_stopped(&server_name, || worlds::rename(&manager.store, &server_name, &world_name, &new_name))
}

#[tauri::command(async)]
pub fn back_up_world(manager: State<Manager>, server_name: String, world_name: String) -> Value {
    manager.while_stopped(&server_name, || worlds::back_up(&manager.store, &server_name, &world_name))
}

#[tauri::command(async)]
pub fn restore_world_backup(manager: State<Manager>, server_name: String, world_name: String, backup_id: String) -> Value {
    manager.while_stopped(&server_name, || worlds::restore(&manager.store, &server_name, &world_name, &backup_id))
}

#[tauri::command(async)]
pub fn delete_world_backup(manager: State<Manager>, server_name: String, world_name: String, backup_id: String) -> Value {
    manager.one_change(&server_name, || worlds::delete_backup(&manager.store, &server_name, &world_name, &backup_id))
}

#[tauri::command(async)]
pub fn get_server_properties(store: State<Arc<Store>>, server_name: String) -> Value {
    files::properties(&store, &server_name)
}

#[tauri::command(async)]
pub fn update_server_properties(store: State<Arc<Store>>, server_name: String, properties: Map<String, Value>) -> Value {
    files::update_properties(&store, &server_name, &properties)
}

#[tauri::command(async)]
pub fn set_plugin_enabled(manager: State<Manager>, server_name: String, plugin_name: String, enabled: bool) -> Value {
    manager.while_stopped(&server_name, || addons::set_enabled(&manager.store, &server_name, &plugin_name, Kind::Plugin, enabled))
}

#[tauri::command(async)]
pub fn update_plugin(manager: State<Manager>, server_name: String, plugin_name: String) -> Value {
    manager.while_stopped(&server_name, || addons::update(&manager.store, &server_name, &plugin_name, Kind::Plugin))
}

#[tauri::command(async)]
pub fn check_plugin_updates(store: State<Arc<Store>>, server_name: String) -> Value {
    addons::check_updates(&store, &server_name, Kind::Plugin)
}

#[tauri::command(async)]
pub fn set_mod_enabled(manager: State<Manager>, server_name: String, mod_name: String, enabled: bool) -> Value {
    manager.while_stopped(&server_name, || addons::set_enabled(&manager.store, &server_name, &mod_name, Kind::Mod, enabled))
}

#[tauri::command(async)]
pub fn update_mod(manager: State<Manager>, server_name: String, mod_name: String) -> Value {
    manager.while_stopped(&server_name, || addons::update(&manager.store, &server_name, &mod_name, Kind::Mod))
}

#[tauri::command(async)]
pub fn check_mod_updates(store: State<Arc<Store>>, server_name: String) -> Value {
    addons::check_updates(&store, &server_name, Kind::Mod)
}

#[tauri::command(async)]
pub fn list_plugins(store: State<Arc<Store>>, server_name: String) -> Value {
    addons::list(&store, &server_name, Kind::Plugin)
}

#[tauri::command(async)]
pub fn list_mods(store: State<Arc<Store>>, server_name: String) -> Value {
    addons::list(&store, &server_name, Kind::Mod)
}

#[tauri::command(async)]
pub fn delete_plugin(store: State<Arc<Store>>, server_name: String, plugin_name: String) -> Value {
    addons::delete(&store, &server_name, &plugin_name, Kind::Plugin)
}

#[tauri::command(async)]
pub fn delete_mod(store: State<Arc<Store>>, server_name: String, mod_name: String) -> Value {
    addons::delete(&store, &server_name, &mod_name, Kind::Mod)
}

#[tauri::command(async)]
pub fn check_jar_supports_plugins(store: State<Arc<Store>>, server_name: String) -> Value {
    json!({ "supportsPlugins": addons::supports(&store, &server_name, Kind::Plugin) })
}

#[tauri::command(async)]
pub fn check_jar_supports_mods(store: State<Arc<Store>>, server_name: String) -> Value {
    json!({ "supportsMods": addons::supports(&store, &server_name, Kind::Mod) })
}

#[tauri::command(async)]
pub fn install_modrinth_plugin(store: State<Arc<Store>>, server_name: String, project_id: String, minecraft_version: Option<String>) -> Value {
    addons::install_plugin(&store, &server_name, &project_id, minecraft_version.as_deref())
}

#[tauri::command(async)]
pub fn install_modrinth_mod(store: State<Arc<Store>>, server_name: String, project_id: String, minecraft_version: Option<String>) -> Value {
    addons::install_mod(&store, &server_name, &project_id, minecraft_version.as_deref())
}

#[tauri::command(async)]
pub fn install_essentials(store: State<Arc<Store>>, server_name: String) -> Value {
    addons::install_essentials(&store, &server_name)
}

#[tauri::command(async)]
pub fn install_geyser_floodgate(store: State<Arc<Store>>, server_name: String, server_port: Option<u16>) -> Value {
    addons::install_geyser(&store, &server_name, server_port)
}

#[tauri::command(async)]
pub fn get_modrinth_plugins(minecraft_version: Option<String>, limit: Option<usize>) -> Result<Vec<Value>, String> {
    addons::search(Kind::Plugin, minecraft_version.as_deref(), None, limit)
}

#[tauri::command(async)]
pub fn get_modrinth_mods(minecraft_version: Option<String>, loader: Option<String>, limit: Option<usize>) -> Result<Vec<Value>, String> {
    addons::search(Kind::Mod, minecraft_version.as_deref(), loader.as_deref(), limit)
}
