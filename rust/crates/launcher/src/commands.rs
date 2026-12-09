//! The one entry point the app uses: `launcher.call("search", args)` → JSON.
//! Every reply is `{ "success": true, ..fields }` or `{ "success": false, "error": "…" }`, the same
//! shape the rest of Nodexity's commands use. Argument names are camelCase.
use crate::{
    engine::{Launcher, Result},
    instances::{self, Content},
    layout::safe_relative,
    loaders, modrinth,
};
use serde_json::{json, Value};
use std::{collections::HashSet, sync::atomic::AtomicBool};

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args[key].as_str().filter(|s| !s.is_empty()).ok_or_else(|| format!("Missing {key}"))
}

fn opt<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args[key].as_str().filter(|s| !s.is_empty())
}

fn with_success(v: Value) -> Value {
    match v {
        Value::Object(mut m) => {
            m.insert("success".into(), json!(true));
            Value::Object(m)
        }
        other => json!({ "success": true, "value": other }),
    }
}

/// An instance as the screens see it, with what is happening to it now.
/// A tracked record, or (when the player added the file by hand) a stand-in made from its kind and name.
fn find_content(i: &instances::Instance, file: &str, kind: Option<&str>) -> Option<instances::Content> {
    i.content.iter().find(|c| c.file == file && kind.map_or(true, |k| c.kind == k)).cloned()
        .or_else(|| kind.map(|k| instances::Content { kind: k.into(), file: file.into(), ..Default::default() }))
}

pub fn instance_json(l: &Launcher, i: &instances::Instance) -> Value {
    let state = if l.is_running(&i.id) { "running" } else if l.is_busy(&i.id) { "busy" } else { "idle" };
    let mut v = serde_json::to_value(i).unwrap_or(Value::Null);
    v["state"] = json!(state);
    v["installed"] = json!(i.version_id.is_some());
    v
}

impl Launcher {
    /// Runs one command. Slow ones start a thread and answer at once; progress comes as events.
    pub fn call(&self, command: &str, args: Value) -> Value {
        match self.dispatch(command, &args) {
            Ok(v) => with_success(v),
            Err(e) => json!({ "success": false, "error": e }),
        }
    }

    fn dispatch(&self, command: &str, a: &Value) -> Result<Value> {
        let dirs = self.dirs();
        match command {
            "status" => Ok(json!({
                "clientIdSet": !self.client_id().is_empty(),
                "running": self.running_ids(),
                "busy": self.busy_ids(),
                "storage": self.storage_kind(),
                "version": env!("CARGO_PKG_VERSION"),
            })),
            "settings_get" => {
                let mut s = self.settings();
                s["clientIdFromEnvironment"] = json!(std::env::var("NODEXITY_AZURE_CLIENT_ID").is_ok_and(|v| !v.trim().is_empty()));
                Ok(s)
            }
            "settings_set" => self.set_settings(a).map(|_| json!({})),

            // Accounts
            "accounts" => self.accounts_json(),
            "login_start" => self.login_start(),
            "login_cancel" => {
                self.login_cancel();
                Ok(json!({}))
            }
            "select_account" => self.select_account(text(a, "uuid")?).map(|_| json!({})),
            "logout" => self.logout(text(a, "uuid")?).map(|_| json!({})),

            // Game versions
            "game_versions" => {
                let m = self.manifest()?;
                let snapshots = a["snapshots"].as_bool().unwrap_or(false);
                let list: Vec<Value> = m.versions.iter()
                    .filter(|v| snapshots || v.kind == "release")
                    .map(|v| json!({ "id": v.id, "type": v.kind, "released": v.release_time }))
                    .collect();
                Ok(json!({ "versions": list, "latest": m.latest_release }))
            }
            "loader_versions" => {
                let (loader, mc) = (text(a, "loader")?, text(a, "mcVersion")?);
                Ok(json!({ "versions": loaders::versions(loader, mc)? }))
            }
            "loader_games" => Ok(json!({ "games": loaders::supported_games(text(a, "loader")?)? })),

            // Instances
            "instances" => Ok(json!({ "instances": instances::list(dirs).iter().map(|i| instance_json(self, i)).collect::<Vec<_>>() })),
            "instance" => Ok(instance_json(self, &instances::get(dirs, text(a, "id")?)?)),
            "create_instance" => {
                let i = instances::create(dirs, text(a, "name")?, text(a, "mcVersion")?, opt(a, "loader").unwrap_or("vanilla"), opt(a, "loaderVersion"))?;
                let i = instances::update(dirs, &i.id, |i| {
                    instances::apply_changes(i, &json!({ "symbol": a["symbol"], "color": a["color"], "ramMb": a["ramMb"] }));
                    i.clone()
                })?;
                self.install_in_background(&i.id, true)?;
                Ok(instance_json(self, &i))
            }
            "update_instance" => {
                let id = text(a, "id")?;
                instances::update(dirs, id, |i| instances::apply_changes(i, &a["changes"]))?;
                Ok(instance_json(self, &instances::get(dirs, id)?))
            }
            "duplicate_instance" => {
                let id = text(a, "id")?;
                if self.is_running(id) || self.is_busy(id) {
                    return Err("Wait until this instance is idle".into());
                }
                Ok(instance_json(self, &instances::duplicate(dirs, id)?))
            }
            "delete_instance" => {
                let id = text(a, "id")?;
                if self.is_running(id) || self.is_busy(id) {
                    return Err("Stop this instance first".into());
                }
                instances::delete(dirs, id).map(|_| json!({}))
            }
            "install_instance" => self.install_in_background(text(a, "id")?, false).map(|_| json!({})),
            "play" => self.play(text(a, "id")?).map(|_| json!({})),
            "stop" => {
                self.stop(text(a, "id")?);
                Ok(json!({}))
            }
            "get_log" => Ok(json!({ "lines": self.log_lines(text(a, "id")?) })),
            "open_folder" => self.open_folder(text(a, "id")?, opt(a, "what").unwrap_or("")).map(|_| json!({})),

            // Modrinth
            "search" => {
                let kind = opt(a, "projectType").unwrap_or("mod");
                if !["mod", "modpack", "resourcepack", "shader"].contains(&kind) {
                    return Err("Unknown kind of project".into());
                }
                let categories: Vec<String> = a["categories"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).take(8).collect();
                modrinth::search_with(opt(a, "query").unwrap_or(""), kind, opt(a, "mcVersion"), opt(a, "loader"), &categories, opt(a, "index").unwrap_or("relevance"), a["offset"].as_u64().unwrap_or(0).min(10_000) as u32)
            }
            "categories" => Ok(json!({ "categories": modrinth::categories(opt(a, "projectType").unwrap_or("mod"))? })),
            "project" => modrinth::project(text(a, "id")?),
            "project_versions" => {
                let loader = opt(a, "loader").unwrap_or("");
                let kind = opt(a, "projectType").unwrap_or("mod");
                let loaders = if matches!(kind, "mod" | "modpack") { modrinth::loaders_for(loader) } else { vec![] };
                let list = modrinth::project_versions(text(a, "id")?, &loaders, opt(a, "mcVersion"))?;
                Ok(json!({ "versions": list.iter().map(modrinth::VersionInfo::to_json).collect::<Vec<_>>() }))
            }
            "content" => {
                let i = instances::get(dirs, text(a, "id")?)?;
                Ok(json!({ "content": crate::content::all_content(dirs, &i) }))
            }
            "identify_content" => {
                let id = text(a, "id")?;
                self.refuse_while_busy(id)?;
                let n = crate::content::identify(dirs, id)?;
                self.emit(json!({ "kind": "instances" }));
                Ok(json!({ "found": n }))
            }
            "worlds" => {
                instances::get(dirs, text(a, "id")?)?;
                Ok(json!({ "worlds": crate::content::worlds(dirs, text(a, "id")?) }))
            }
            "delete_world" => {
                let id = text(a, "id")?;
                instances::get(dirs, id)?;
                self.refuse_while_busy(id)?;
                crate::content::delete_world(dirs, id, text(a, "name")?).map(|_| json!({}))
            }
            "export_modpack" => self.export_modpack(text(a, "id")?, opt(a, "name"), opt(a, "version")).map(|_| json!({})),
            "check_pack_update" => {
                let i = instances::get(dirs, text(a, "id")?)?;
                let (Some(project), Some(current)) = (&i.pack_project, &i.pack_version) else { return Ok(json!({ "update": null })) };
                let newest = modrinth::project_versions(project, &modrinth::loaders_for(&i.loader), None)?
                    .into_iter().find(|v| v.version_type != "alpha");
                Ok(json!({ "update": newest.filter(|v| &v.id != current).map(|v| v.to_json()) }))
            }
            "add_content" => self.add_content(a),
            "remove_content" => {
                let (id, file) = (text(a, "id")?, text(a, "file")?);
                self.refuse_while_busy(id)?;
                let i = instances::get(dirs, id)?;
                let kind = opt(a, "kind");
                let c = find_content(&i, file, kind).ok_or("That file is not in the list")?;
                modrinth::remove_file(dirs, &i, &c)?;
                instances::update(dirs, id, |i| i.content.retain(|x| !(x.file == c.file && x.kind == c.kind)))?;
                Ok(json!({}))
            }
            "set_content_enabled" => {
                let (id, file) = (text(a, "id")?, text(a, "file")?);
                self.refuse_while_busy(id)?;
                let i = instances::get(dirs, id)?;
                let c = find_content(&i, file, opt(a, "kind")).ok_or("That file is not in the list")?;
                let new = modrinth::set_enabled(dirs, &i, &c, a["enabled"].as_bool().unwrap_or(true))?;
                instances::update(dirs, id, |i| {
                    if let Some(c) = i.content.iter_mut().find(|x| x.file == file && x.kind == c.kind) {
                        c.file = new.clone();
                    }
                })?;
                Ok(json!({ "file": new }))
            }
            "check_updates" => {
                let i = instances::get(dirs, text(a, "id")?)?;
                let found = modrinth::check_updates(&i)?;
                Ok(json!({ "updates": found.iter().map(|(file, v)| json!({ "file": file, "version": v.to_json() })).collect::<Vec<_>>() }))
            }
            "update_content" => self.update_content(text(a, "id")?, text(a, "file")?),
            "import_modpack" => {
                let path = std::path::PathBuf::from(text(a, "path")?);
                if path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() != Some("mrpack") {
                    return Err("Choose a .mrpack file".into());
                }
                Ok(instance_json(self, &self.import_modpack(path, None)?))
            }
            "install_modpack" => self.install_modpack_version(text(a, "versionId")?.to_string()).map(|_| json!({})),
            other => Err(format!("Unknown launcher command: {other}")),
        }
    }

    pub(crate) fn refuse_while_busy(&self, id: &str) -> Result<()> {
        if self.is_running(id) || self.is_busy(id) {
            return Err("Stop the game (or wait for it to finish getting ready) before changing its files".into());
        }
        Ok(())
    }

    /// Installs one mod, pack or shader version and what it needs.
    fn add_content(&self, a: &Value) -> Result<Value> {
        let dirs = self.dirs();
        let (id, version_id, kind) = (text(a, "id")?, text(a, "versionId")?, text(a, "kind")?);
        self.refuse_while_busy(id)?;
        let instance = instances::get(dirs, id)?;
        modrinth::folder_for(kind)?;
        let root = modrinth::version(version_id)?;
        let title = opt(a, "title").unwrap_or(&root.name).to_string();
        let plan = if kind == "mod" {
            modrinth::plan_for_instance(root, &instance)?
        } else {
            modrinth::Plan { install: vec![root], already_have: vec![] }
        };
        let stop = AtomicBool::new(false);
        let mut added = Vec::new();
        let mut records: Vec<Content> = Vec::new();
        for (n, v) in plan.install.iter().enumerate() {
            let t = if n == 0 { title.clone() } else { v.name.clone() };
            let c = modrinth::install_file(dirs, &instance, v, kind, &t, n > 0, &stop)?;
            added.push(t);
            records.push(c);
        }
        instances::update(dirs, id, |i| {
            for c in records {
                // A newer file for a project replaces the older one.
                if let Some(old) = i.content.iter().position(|o| o.project_id.is_some() && o.project_id == c.project_id) {
                    let old = i.content.remove(old);
                    if old.file != c.file {
                        let _ = modrinth::remove_file(dirs, &instances::Instance { id: id.to_string(), ..Default::default() }, &old);
                    }
                }
                i.content.push(c);
            }
        })?;
        Ok(json!({ "added": added }))
    }

    fn update_content(&self, id: &str, file: &str) -> Result<Value> {
        let dirs = self.dirs();
        self.refuse_while_busy(id)?;
        let instance = instances::get(dirs, id)?;
        let found = modrinth::check_updates(&instance)?;
        let (_, newer) = found.into_iter().find(|(f, _)| f == file).ok_or("That is already the newest version")?;
        let old = instance.content.iter().find(|c| c.file == file).cloned().ok_or("That file is not in the list")?;
        let plan = modrinth::plan_for_instance(newer, &instance)?;
        let stop = AtomicBool::new(false);
        let mut records = Vec::new();
        for (n, v) in plan.install.iter().enumerate() {
            let title = if n == 0 { old.title.clone() } else { v.name.clone() };
            records.push(modrinth::install_file(dirs, &instance, v, &old.kind, &title, n > 0, &stop)?);
        }
        let replaced: HashSet<Option<String>> = records.iter().map(|r| r.project_id.clone()).collect();
        if safe_relative(&old.file).is_some() && !records.iter().any(|r| r.file == old.file) {
            modrinth::remove_file(dirs, &instance, &old)?;
        }
        instances::update(dirs, id, |i| {
            i.content.retain(|c| !replaced.contains(&c.project_id));
            i.content.extend(records);
        })?;
        Ok(json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn launcher() -> (tempfile::TempDir, Launcher) {
        let t = tempfile::tempdir().unwrap();
        let l = Launcher::new(t.path(), Arc::new(|_, _| {}));
        (t, l)
    }

    #[test]
    fn replies_have_the_usual_shape() {
        let (_t, l) = launcher();
        let bad = l.call("nonsense", json!({}));
        assert_eq!((bad["success"].clone(), bad["error"].as_str().unwrap().contains("Unknown")), (json!(false), true));
        let missing = l.call("instance", json!({}));
        assert_eq!(missing["success"], false);
        let status = l.call("status", json!({}));
        assert_eq!(status["success"], true);
    }

    #[test]
    fn instance_commands_work_without_a_network() {
        let (_t, l) = launcher();
        let made = instances::create(l.dirs(), "Pack", "1.20.1", "fabric", None).unwrap();
        let listed = l.call("instances", json!({}));
        assert_eq!(listed["instances"][0]["id"], made.id.as_str());
        assert_eq!(listed["instances"][0]["state"], "idle");
        let updated = l.call("update_instance", json!({ "id": made.id, "changes": { "name": "Renamed", "ramMb": 3072 } }));
        assert_eq!((updated["name"].as_str(), updated["ramMb"].as_u64()), (Some("Renamed"), Some(3072)));
        let dup = l.call("duplicate_instance", json!({ "id": made.id }));
        assert_eq!(dup["success"], true);
        assert_eq!(l.call("delete_instance", json!({ "id": dup["id"] }))["success"], true);
        // Installing something that is not listed is refused before anything is fetched.
        assert_eq!(l.call("add_content", json!({ "id": made.id, "versionId": "x", "kind": "datapack" }))["success"], false);
        assert_eq!(l.call("import_modpack", json!({ "path": "evil.zip" }))["success"], false);
        assert_eq!(l.call("search", json!({ "projectType": "plugin" }))["success"], false);
        assert_eq!(l.call("open_folder", json!({ "id": made.id, "what": "../.." }))["success"], false);
    }

    #[test]
    fn content_can_be_switched_off_and_removed() {
        let (_t, l) = launcher();
        let made = instances::create(l.dirs(), "Mods", "1.20.1", "fabric", None).unwrap();
        let mods = l.dirs().game_dir(&made.id).join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a.jar"), "x").unwrap();
        instances::update(l.dirs(), &made.id, |i| i.content.push(Content { kind: "mod".into(), file: "a.jar".into(), title: "A".into(), ..Default::default() })).unwrap();
        let off = l.call("set_content_enabled", json!({ "id": made.id, "file": "a.jar", "enabled": false }));
        assert_eq!(off["file"], "a.jar.disabled");
        assert!(mods.join("a.jar.disabled").is_file() && !mods.join("a.jar").exists());
        let on = l.call("set_content_enabled", json!({ "id": made.id, "file": "a.jar.disabled", "enabled": true }));
        assert_eq!(on["file"], "a.jar");
        assert_eq!(l.call("remove_content", json!({ "id": made.id, "file": "a.jar" }))["success"], true);
        assert!(!mods.join("a.jar").exists());
        assert!(instances::get(l.dirs(), &made.id).unwrap().content.is_empty());
    }
}
