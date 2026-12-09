//! What this computer can do: free disk and memory, its address, and whether a port is free.
use crate::game::Game;
use serde_json::{json, Value};
use std::net::{TcpListener, UdpSocket};
use std::path::Path;
use sysinfo::{Disks, MemoryRefreshKind, RefreshKind, System};

const GB: u64 = 1024 * 1024 * 1024;

/// Free bytes on the drive that holds `path` (which need not exist yet).
pub fn free_disk(path: &Path) -> Option<u64> {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        if !probe.pop() { break; }
    }
    let probe = std::fs::canonicalize(&probe).unwrap_or(probe);
    let probe_text = norm(&probe.to_string_lossy());
    let disks = Disks::new_with_refreshed_list();
    disks.iter()
        .filter(|d| probe_text.starts_with(&norm(&d.mount_point().to_string_lossy())))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

fn norm(p: &str) -> String {
    let p = p.strip_prefix(r"\\?\").unwrap_or(p);
    p.replace('\\', "/").to_lowercase()
}

pub fn memory() -> (u64, u64) {
    let sys = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::everything()));
    (sys.total_memory(), sys.available_memory())
}

/// Plain-words checks before an install. `bad` stops it; `warn` only says so.
pub fn preflight(game: Game, dir: &Path) -> Value {
    let (total_ram, free_ram) = memory();
    let free = free_disk(dir);
    let need = game.disk_gb();
    let mut issues: Vec<Value> = Vec::new();
    if let Some(why) = game.unsupported_reason() {
        issues.push(json!({ "level": "bad", "text": why }));
    }
    match free {
        Some(f) if f < need * GB => issues.push(json!({ "level": "bad",
            "text": format!("{} needs about {need} GB of free disk space. That drive has {} GB free. Pick another folder or free some space.", game.name(), f / GB) })),
        None => issues.push(json!({ "level": "warn", "text": "Could not tell how much disk space is free there." })),
        _ => {}
    }
    let need_ram = game.ram_gb();
    if total_ram < need_ram * GB {
        issues.push(json!({ "level": "warn",
            "text": format!("{} servers want {need_ram} GB of memory or more while running. This computer has {} GB, so it may crash or lag.", game.name(), total_ram / GB) }));
    } else if free_ram < need_ram * GB {
        issues.push(json!({ "level": "warn",
            "text": format!("Only {} GB of memory is free right now. Close other programs before starting a {} server.", free_ram / GB, game.name()) }));
    }
    let can = !issues.iter().any(|i| i["level"] == "bad");
    json!({ "game": game.id(), "needDiskGb": need, "freeDiskGb": free.map(|f| f / GB), "needRamGb": need_ram,
        "totalRamGb": total_ram / GB, "freeRamGb": free_ram / GB, "issues": issues, "canInstall": can })
}

/// The address other computers on the network would use. No packet is sent.
pub fn local_address() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

/// Whether nothing else is using this port right now.
pub fn udp_free(port: u16) -> bool { UdpSocket::bind(("0.0.0.0", port)).is_ok() }
pub fn tcp_free(port: u16) -> bool { TcpListener::bind(("0.0.0.0", port)).is_ok() }

/// The public address, asked from a lookup service. Only called when the user presses the button.
pub fn public_address() -> Result<String, String> {
    let mut r = ureq::get("https://api.ipify.org").call().map_err(|_| "Could not look up the public address. Check the internet connection.".to_string())?;
    let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let t = text.trim();
    if t.len() > 45 || !t.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':') { return Err("The lookup service gave an odd answer.".into()); }
    Ok(t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_and_ports() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(free_disk(&tmp.path().join("not/yet/here")).is_some());
        let s = UdpSocket::bind("0.0.0.0:0").unwrap();
        let held = s.local_addr().unwrap().port();
        assert!(!udp_free(held));
        assert_eq!(norm(r"\\?\C:\Users\A"), "c:/users/a");
    }

    #[test]
    fn preflight_shape() {
        let tmp = tempfile::tempdir().unwrap();
        let r = preflight(Game::Ase, tmp.path());
        assert_eq!(r["game"], "ase");
        assert!(r["needDiskGb"].as_u64().unwrap() >= 30);
        assert!(r["totalRamGb"].is_number());
    }
}
