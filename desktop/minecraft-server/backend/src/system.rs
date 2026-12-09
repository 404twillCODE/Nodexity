//! Computer details, server resource use and automatic backups. Ported from `system-info.js`.
use crate::{
    config::Store,
    files::{folder_size, text},
    process::{java_alive, valid_name, Manager},
    servers::copy_folder,
};
use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{json, Map, Value};
use std::{
    fs,
    net::UdpSocket,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use sysinfo::{Components, CpuRefreshKind, Disks, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

const GB: f64 = (1u64 << 30) as f64;
const STAMP: &str = "%Y%m%d-%H%M%S";

fn gb(bytes: u64) -> u64 {
    (bytes as f64 / GB).round() as u64
}

/// The address other computers on the network would use. No packet is sent.
fn local_address() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

fn drives() -> Vec<Value> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for disk in &Disks::new_with_refreshed_list() {
        let (total, free) = (disk.total_space(), disk.available_space());
        let mount = disk.mount_point().to_string_lossy().trim_end_matches('\\').to_string();
        // System mounts that are not somewhere to keep servers.
        let system = ["/boot", "/snap", "/usr/lib", "/run", "/mnt/wsl", "/System/Volumes"].iter().any(|p| mount.starts_with(p));
        if gb(total) == 0 || disk.is_removable() || system {
            continue;
        }
        // macOS and Linux list one device at several mount points.
        let device = (disk.name().to_os_string(), total);
        if !cfg!(windows) && seen.contains(&device) {
            continue;
        }
        seen.push(device);
        let name = disk.name().to_string_lossy().into_owned();
        let label = if cfg!(windows) && !name.is_empty() {
            name
        } else {
            mount.rsplit('/').find(|p| !p.is_empty()).unwrap_or(&mount).to_string()
        };
        let letter = if mount.is_empty() { "/".to_string() } else { mount };
        out.push(json!({ "letter": letter, "label": if label.is_empty() { "/".into() } else { label },
            "totalGB": gb(total), "freeGB": gb(free), "usedGB": gb(total.saturating_sub(free)) }));
    }
    out
}

pub fn info() -> Value {
    let system = System::new_with_specifics(
        RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing()).with_memory(MemoryRefreshKind::everything()),
    );
    let cpus = system.cpus();
    let temperature = Components::new_with_refreshed_list()
        .iter()
        .filter_map(|c| c.temperature())
        .find(|t| *t > 0.0 && *t < 200.0)
        .map(|t| (f64::from(t) * 10.0).round() / 10.0);
    let total = gb(system.total_memory());
    let free = gb(system.available_memory());
    json!({
        "cpu": {
            "model": cpus.first().map_or("Unknown", |c| c.brand().trim()),
            "cores": cpus.len(), "threads": cpus.len(), "tempCelsius": temperature,
        },
        "memory": { "totalGB": total, "freeGB": free, "usedGB": total.saturating_sub(free) },
        "drives": drives(),
        // The names Node used, which the page checks for.
        "platform": match std::env::consts::OS { "windows" => "win32", "macos" => "darwin", other => other },
        "arch": match std::env::consts::ARCH { "x86_64" => "x64", "aarch64" => "arm64", other => other },
        "hostname": System::host_name().unwrap_or_default(),
        "localAddress": local_address(),
    })
}

fn configured_ram(entry: Option<&Map<String, Value>>) -> f64 {
    entry.and_then(|e| e.get("ramGB")?.as_f64()).filter(|r| *r > 0.0).unwrap_or(4.0)
}

/// The process of a server we started, or one left running from before.
fn live_pid(manager: &Manager, name: &str, entry: Option<&Map<String, Value>>) -> Option<u32> {
    manager.pid(name).or_else(|| {
        let pid = u32::try_from(entry?.get("pid")?.as_u64()?).ok()?;
        java_alive(pid).then_some(pid)
    })
}

/// CPU use is measured between two samples, so one `System` is kept alive.
#[derive(Default)]
pub struct Usage {
    state: Mutex<(System, Option<(Instant, Value)>)>,
}

impl Usage {
    fn measure(system: &System, pid: u32, configured: f64) -> Value {
        let root = Pid::from_u32(pid);
        let (mut cpu, mut bytes) = (0.0, 0u64);
        for (id, process) in system.processes() {
            // Linux also lists threads; they would count the same memory again.
            if process.thread_kind().is_none() && (*id == root || process.parent() == Some(root)) {
                cpu += f64::from(process.cpu_usage());
                bytes += process.memory();
            }
        }
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let mb = bytes >> 20;
        json!({ "success": true, "cpu": (cpu / cores).clamp(0.0, 100.0), "ram": mb as f64 / 1024.0, "ramMB": mb, "configuredRAM": configured })
    }

    /// All running servers, re-measured at most once a second.
    pub fn all(&self, manager: &Manager) -> Value {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, value)) = &state.1 {
            if at.elapsed() < Duration::from_secs(1) {
                return value.clone();
            }
        }
        let configs = manager.store.load().unwrap_or_default();
        let running: Vec<(String, u32, f64)> = configs.iter()
            .filter(|(name, _)| !name.starts_with('_'))
            .filter_map(|(name, entry)| {
                let entry = entry.as_object();
                Some((name.clone(), live_pid(manager, name, entry)?, configured_ram(entry)))
            })
            .collect();
        if !running.is_empty() {
            state.0.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_memory());
        }
        let mut servers = Map::new();
        let (mut cpu, mut mb) = (0.0, 0u64);
        for (name, pid, configured) in running {
            let one = Self::measure(&state.0, pid, configured);
            cpu += one["cpu"].as_f64().unwrap_or(0.0);
            mb += one["ramMB"].as_u64().unwrap_or(0);
            servers.insert(name, one);
        }
        let value = json!({ "success": true, "totalCPU": cpu, "totalRAM": mb as f64 / 1024.0, "totalRAMMB": mb,
            "serverUsages": servers, "timestamp": chrono::Utc::now().timestamp_millis() });
        state.1 = Some((Instant::now(), value.clone()));
        value
    }

    /// A stopped server reports the RAM it is configured to use.
    pub fn one(&self, manager: &Manager, name: &str) -> Value {
        if let Some(usage) = self.all(manager)["serverUsages"].get(name) {
            return usage.clone();
        }
        let ram = configured_ram(manager.store.server(name).as_ref());
        json!({ "success": true, "cpu": 0, "ram": ram, "ramMB": (ram * 1024.0) as u64, "configuredRAM": ram })
    }
}

fn server_names(configs: &Map<String, Value>) -> impl Iterator<Item = &String> {
    configs.keys().filter(|k| !k.starts_with('_') && valid_name(k))
}

pub fn disk_usage(store: &Store) -> Value {
    let (Ok(configs), Ok(servers)) = (store.load(), store.servers_dir()) else {
        return json!({ "success": false, "error": "Could not read the server list" });
    };
    let mut sizes = Map::new();
    let mut total = 0;
    for name in server_names(&configs) {
        let path = configs[name]["path"].as_str().filter(|p| !p.is_empty()).map_or_else(|| servers.join(name), PathBuf::from);
        let size = folder_size(&path);
        total += size;
        sizes.insert(name.clone(), json!(size));
    }
    json!({ "success": true, "totalSize": total, "totalSizeGB": total as f64 / GB, "serverSizes": sizes })
}

/// Finished backups only, newest first.
fn backups_in(folder: &Path) -> Vec<(String, NaiveDateTime)> {
    let mut found: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let when = NaiveDateTime::parse_from_str(&name, STAMP).ok()?;
            Some((name, when))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found
}

fn back_up(source: &Path, folder: &Path, keep: usize) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(text)?;
    // A backups folder inside the server would copy itself for ever.
    if folder.canonicalize().map_err(text)?.starts_with(source.canonicalize().map_err(text)?) {
        return Err("The backups folder is inside the server folder".into());
    }
    let stamp = Local::now().format(STAMP).to_string();
    // Copied under another name so a half-finished backup is never counted or kept.
    let part = folder.join(format!("{stamp}.part"));
    if let Err(e) = copy_folder(source, &part).and_then(|()| fs::rename(&part, folder.join(&stamp))) {
        let _ = fs::remove_dir_all(&part);
        return Err(e.to_string());
    }
    for (old, _) in backups_in(folder).into_iter().skip(keep) {
        let _ = fs::remove_dir_all(folder.join(old));
    }
    Ok(())
}

/// Backs up every server whose newest backup is older than the chosen interval.
pub fn run_backups(store: &Store, guard: &dyn Fn(&str, &mut dyn FnMut())) -> Vec<String> {
    let mut failed = Vec::new();
    if !store.is_setup_complete() {
        return failed;
    }
    let (Ok(settings), Ok(configs), Ok(servers)) = (store.app_settings(), store.load(), store.servers_dir()) else {
        return failed;
    };
    if settings["autoBackup"] != true {
        return failed;
    }
    let backups = settings["backupsDirectory"].as_str().filter(|d| !d.is_empty()).map_or_else(|| store.dir.join("backups"), PathBuf::from);
    let hours = settings["backupInterval"].as_f64().unwrap_or(24.0).max(1.0);
    let keep = settings["maxBackups"].as_u64().unwrap_or(10).max(1) as usize;
    for name in server_names(&configs) {
        let source = servers.join(name);
        if !source.is_dir() {
            continue;
        }
        let folder = backups.join(name);
        let recent = backups_in(&folder).first()
            .and_then(|(_, when)| Local.from_local_datetime(when).earliest())
            .is_some_and(|when| ((Local::now() - when).num_seconds() as f64) < hours * 3600.0);
        if !recent {
            // The guard skips a server whose files are being changed; the next round catches it.
            guard(&name, &mut || {
                if let Err(e) = back_up(&source, &folder, keep) {
                    failed.push(format!("{name}: {e}"));
                }
            });
        }
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_this_computer() {
        let info = info();
        assert!(info["cpu"]["cores"].as_u64().unwrap() > 0, "{info}");
        assert!(info["memory"]["totalGB"].as_u64().unwrap() > 0, "{info}");
        assert!(!info["drives"].as_array().unwrap().is_empty(), "{info}");
    }

    #[test]
    fn backs_up_once_per_interval_and_keeps_the_newest() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path());
        let server = t.path().join("servers/alpha");
        fs::create_dir_all(server.join("world")).unwrap();
        fs::write(server.join("world/level.dat"), "abc").unwrap();
        store.complete_setup(None).unwrap();
        store.save_app_settings(json!({ "autoBackup": true, "maxBackups": 2 }).as_object().unwrap()).unwrap();
        store.patch_server("alpha", json!({ "ramGB": 2 })).unwrap();
        let folder = t.path().join("backups/alpha");
        for old in ["20200101-000000", "20210101-000000", "notes"] {
            fs::create_dir_all(folder.join(old)).unwrap();
        }

        assert!(run_backups(&store, &|_, copy| copy()).is_empty());
        assert!(run_backups(&store, &|_, copy| copy()).is_empty());
        let kept = backups_in(&folder);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[1].0, "20210101-000000");
        assert!(folder.join(&kept[0].0).join("world/level.dat").is_file());
        assert!(folder.join("notes").is_dir());
        assert_eq!(disk_usage(&store)["serverSizes"]["alpha"], 3);
    }
}
