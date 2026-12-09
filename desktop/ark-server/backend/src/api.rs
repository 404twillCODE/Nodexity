//! One entry point for the UI: `call(&ark, "start", &json!({"id": ".."}))`. Every reply is JSON.
use crate::game::Game;
use crate::mods;
use crate::Ark;
use serde_json::{json, Value};

fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a[k].as_str().ok_or_else(|| format!("Missing {k}."))
}

fn ok() -> Value { json!({ "ok": true }) }

/// Slow calls (RCON, backups, the address lookup) block, so the app runs this on a worker
/// thread, never on the UI's. SteamCMD runs in its own thread and `install` returns at once.
pub fn call(ark: &Ark, name: &str, a: &Value) -> Result<Value, String> {
    let id = a["id"].as_str().unwrap_or("");
    Ok(match name {
        "overview" => json!({
            "games": ([Game::Ase, Game::Asa]).iter().map(|g| json!({ "id": g.id(), "name": g.name(), "supported": g.supported_here(),
                "reason": g.unsupported_reason(), "needDiskGb": g.disk_gb(), "needRamGb": g.ram_gb(), "modSource": g.mod_source(),
                "maps": g.maps().iter().map(|m| json!({ "id": m.0, "name": m.1 })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
            "dinos": crate::DINOS, "steamcmd": crate::steamcmd::exe_path(&ark.root().join("steamcmd")).exists(),
            "servers": ark.servers().iter().map(|x| ark.describe(x)).collect::<Vec<_>>(),
            "clusters": ark.clusters(), "root": ark.root(),
        }),
        "server" => ark.describe(&ark.server(id)?),
        "preflight" if a["id"].is_string() => {
            let server = ark.server(id)?;
            ark.preflight(server.game(), server.dir().to_str())
        }
        "preflight" => ark.preflight(Game::parse(s(a, "game")?).ok_or("Unknown game.")?, a["dir"].as_str()),
        "create" => ark.describe(&ark.create(a)?),
        "update" => ark.describe(&ark.update(id, a)?),
        "delete" => { ark.delete(id, a["files"].as_bool().unwrap_or(false))?; ok() }
        "install" => { ark.start_install(id)?; ok() }
        "install_state" => ark.install_state(id),
        "cancel_install" => { ark.cancel_install(id); ok() }
        "start" => { ark.start(id)?; ok() }
        "stop" => { ark.stop(id)?; ok() }
        "restart" => { ark.restart(id)?; ok() }
        "kill" => { ark.kill(id)?; ok() }
        "stats" => json!({ "status": ark.status(id), "stats": ark.stats(id) }),
        "logs" => ark.logs(id, a["offset"].as_u64())?,
        "command" => json!({ "reply": ark.command(id, s(a, "command")?)? }),
        "players" => json!({ "players": ark.players(id)? }),
        "settings" => ark.settings(id)?,
        "settings_set" => { ark.settings_set(id, &a["changes"])?; ok() }
        "ini_get" => json!({ "text": ark.ini_get(id, s(a, "file")?)? }),
        "ini_put" => { ark.ini_put(id, s(a, "file")?, s(a, "text")?)?; ok() }
        "mods_parse" => json!({ "ids": mods::parse_ids(s(a, "text")?) }),
        "backups" => ark.backups(id)?,
        "backup_create" => json!({ "file": ark.backup_create(id, a["label"].as_str())? }),
        "backup_restore" => { ark.backup_restore(id, s(a, "file")?)?; ok() }
        "backup_delete" => { ark.backup_delete(id, s(a, "file")?)?; ok() }
        "net" => ark.net(id)?,
        "public_address" => json!({ "address": ark.public_address()? }),
        other => return Err(format!("Unknown ARK call: {other}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches() {
        let tmp = tempfile::tempdir().unwrap();
        let ark = Ark::new(tmp.path().to_path_buf());
        let o = call(&ark, "overview", &json!({})).unwrap();
        assert_eq!(o["games"].as_array().unwrap().len(), 2);
        assert!(call(&ark, "nope", &json!({})).is_err());
        assert!(call(&ark, "create", &json!({ "name": "", "game": "ase" })).is_err());
        assert_eq!(call(&ark, "mods_parse", &json!({ "text": "1234567 abc" })).unwrap()["ids"][0], "1234567");
    }
}
