//! Everything the app does with ARK servers: create, install, start, stop, edit, back up.
use crate::backup;
use crate::game::Game;
use crate::ini::Ini;
use crate::launch::Launch;
use crate::logs;
use crate::machine;
use crate::mods;
use crate::rcon::Rcon;
use crate::settings::{self, File};
use crate::steamcmd::{self, Event};
use crate::store::{self, Server};
use chrono::Local;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Written by the game once players can join.
const READY_MARKER: &str = "advertising for join";

struct Rt {
    pid: u32,
    child: Option<Child>,
    ready: bool,
    stopping: bool,
    log_from: u64,
    last_probe: Instant,
}

#[derive(Default)]
struct InstallData {
    running: bool,
    percent: f32,
    phase: String,
    done_bytes: u64,
    total_bytes: u64,
    error: Option<String>,
    finished: bool,
    log: Vec<String>,
}

struct Install {
    data: Mutex<InstallData>,
    cancel: AtomicBool,
}

/// How long a stop waits at each step. Real values by default; tests shrink them.
#[derive(Clone, Copy)]
struct Timing {
    rcon_tries: u32,
    rcon_gap: Duration,
    exit_wait: Duration,
    polite_wait: Duration,
}

impl Default for Timing {
    fn default() -> Timing {
        Timing { rcon_tries: 4, rcon_gap: Duration::from_secs(4), exit_wait: Duration::from_secs(120), polite_wait: Duration::from_secs(45) }
    }
}

struct Inner {
    timing: Mutex<Timing>,
    root: PathBuf,
    servers: Mutex<Vec<Server>>,
    runtime: Mutex<HashMap<String, Rt>>,
    installs: Mutex<HashMap<String, Arc<Install>>>,
    errors: Mutex<HashMap<String, String>>,
    /// Servers with a restart waiting to start them again; stop, kill and quit cancel it.
    restarting: Mutex<HashSet<String>>,
    /// Servers whose backup is being restored; they must not start meanwhile.
    restoring: Mutex<HashSet<String>>,
    sys: Mutex<System>,
}

#[derive(Clone)]
pub struct Ark {
    inner: Arc<Inner>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn text<E: std::fmt::Display>(e: E) -> String { e.to_string() }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Enc { Utf8, Utf16Le, Utf16Be }

fn sniff(bytes: &[u8]) -> Enc {
    match bytes {
        [0xFF, 0xFE, ..] => Enc::Utf16Le,
        [0xFE, 0xFF, ..] => Enc::Utf16Be,
        _ => Enc::Utf8,
    }
}

/// Unreal can save its ini files as UTF-16 with a byte-order mark. Both forms are read as text.
fn decode(bytes: &[u8]) -> Result<String, String> {
    match sniff(bytes) {
        Enc::Utf8 => String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string()),
        enc => {
            let units: Vec<u16> = bytes[2..].chunks_exact(2)
                .map(|c| if enc == Enc::Utf16Le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
            String::from_utf16(&units).map_err(|e| e.to_string())
        }
    }
}

/// Writes text in the form the file already had, so a UTF-16 file stays UTF-16.
fn encode(text: &str, enc: Enc) -> Vec<u8> {
    match enc {
        Enc::Utf8 => text.as_bytes().to_vec(),
        _ => {
            let le = enc == Enc::Utf16Le;
            let mut out = if le { vec![0xFF, 0xFE] } else { vec![0xFE, 0xFF] };
            for u in text.trim_start_matches('\u{feff}').encode_utf16() { out.extend(if le { u.to_le_bytes() } else { u.to_be_bytes() }); }
            out
        }
    }
}

/// A missing file is an empty one. Anything else that cannot be read is an error, so a file
/// that cannot be read is never rewritten from nothing.
fn read_text(path: &Path) -> Result<String, String> {
    match std::fs::read(path) {
        Ok(b) => decode(&b).map_err(|_| format!("{} is not text Nodexity can read (it is neither UTF-8 nor UTF-16). Nodexity did not change it.", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("Could not read {}: {e}. Nodexity did not change it.", path.display())),
    }
}

/// Atomic text write that keeps the file's existing encoding.
fn write_atomic(path: &Path, data: &str) -> Result<(), String> {
    if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(text)?; }
    let enc = std::fs::read(path).map(|b| sniff(&b)).unwrap_or(Enc::Utf8);
    let tmp = path.with_extension("tmp-nodexity");
    std::fs::write(&tmp, encode(data, enc)).map_err(text)?;
    std::fs::rename(&tmp, path).map_err(text)
}

const PORT_TEXT: &str = "Ports must be between 1 and 65534.";

impl Ark {
    /// `root` holds `servers.json`, `steamcmd/`, `servers/`, `backups/` and `clusters/`.
    pub fn new(root: PathBuf) -> Ark {
        let servers = store::load(&root.join("servers.json"));
        let ark = Ark { inner: Arc::new(Inner {
            timing: Mutex::new(Timing::default()), root, servers: Mutex::new(servers), runtime: Mutex::new(HashMap::new()), installs: Mutex::new(HashMap::new()),
            errors: Mutex::new(HashMap::new()), restarting: Mutex::new(HashSet::new()), restoring: Mutex::new(HashSet::new()), sys: Mutex::new(System::new()),
        }) };
        ark.adopt_running();
        ark
    }

    pub fn root(&self) -> &Path { &self.inner.root }
    fn steam_dir(&self) -> PathBuf { self.root().join("steamcmd") }
    fn backups_dir(&self, id: &str) -> PathBuf { self.root().join("backups").join(id) }

    // ---- servers ----

    pub fn servers(&self) -> Vec<Server> { lock(&self.inner.servers).clone() }

    pub fn server(&self, id: &str) -> Result<Server, String> {
        lock(&self.inner.servers).iter().find(|s| s.id == id).cloned().ok_or_else(|| "That ARK server is gone.".to_string())
    }

    fn persist(&self, servers: &[Server]) -> Result<(), String> {
        store::save(&self.root().join("servers.json"), servers)
    }

    fn change<R>(&self, id: &str, f: impl FnOnce(&mut Server) -> Result<R, String>) -> Result<R, String> {
        let mut all = lock(&self.inner.servers);
        let i = all.iter().position(|s| s.id == id).ok_or("That ARK server is gone.")?;
        let mut copy = all[i].clone();
        let r = f(&mut copy)?;
        let mut next = all.clone();
        next[i] = copy;
        self.persist(&next)?;
        *all = next;
        Ok(r)
    }

    pub fn create(&self, args: &Value) -> Result<Server, String> {
        let game = args["game"].as_str().and_then(Game::parse).ok_or("Pick ARK: Survival Evolved or Survival Ascended.")?;
        if let Some(why) = game.unsupported_reason() { return Err(why.into()); }
        let name = args["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() { return Err("Give the server a name.".into()); }
        let mut all = lock(&self.inner.servers);
        let ids: Vec<String> = all.iter().map(|s| s.id.clone()).collect();
        let id = store::make_id(&name, &ids);
        let dir = match args["dir"].as_str().map(str::trim).filter(|d| !d.is_empty()) {
            Some(d) => {
                let p = PathBuf::from(d);
                if p.is_relative() { return Err("Pick a full folder path.".into()); }
                let busy = p.exists() && std::fs::read_dir(&p).map(|mut r| r.next().is_some()).unwrap_or(false);
                if busy && !p.join("ShooterGame").exists() { return Err("That folder already has other files in it. Pick an empty folder.".into()); }
                p
            }
            None => self.root().join("servers").join(&id),
        };
        let (port, query, rcon) = store::free_ports(&all);
        let mut l = Launch::new(game);
        let map = args["map"].as_str().unwrap_or("");
        l.map = if game.maps().iter().any(|m| m.0 == map) { map.to_string() } else { game.default_map().to_string() };
        l.session_name = name.clone();
        l.port = port;
        l.query_port = query;
        l.rcon_port = rcon;
        l.max_players = args["maxPlayers"].as_u64().unwrap_or(20).clamp(1, 255) as u32;
        l.server_password = args["serverPassword"].as_str().unwrap_or("").trim().to_string();
        l.admin_password = random_password();
        l.validate()?;
        let colors = ["ember", "moss", "lagoon", "sand", "violet", "rose"];
        let dinos = crate::DINOS;
        let seed = id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into())) as usize;
        let server = Server {
            id: id.clone(), name, dir: dir.to_string_lossy().into_owned(),
            icon: args["icon"].as_str().filter(|i| dinos.contains(i)).unwrap_or(dinos[seed % dinos.len()]).to_string(),
            color: args["color"].as_str().filter(|c| colors.contains(c)).unwrap_or(colors[(seed / 7) % colors.len()]).to_string(),
            created: Local::now().format("%Y-%m-%d %H:%M").to_string(), installed: false, backup_keep: 10, launch: l,
        };
        let mut next = all.clone();
        next.push(server.clone());
        self.persist(&next)?;
        *all = next;
        Ok(server)
    }

    pub fn delete(&self, id: &str, files: bool) -> Result<(), String> {
        let server = self.server(id)?;
        if self.is_alive(id) { return Err("Stop the server first.".into()); }
        if self.installing(id) { return Err("It is installing. Cancel that first.".into()); }
        if files {
            let dir = server.dir();
            // Only a folder that looks like an ARK server install, or one Nodexity made.
            if (dir.join("ShooterGame").exists() || dir.starts_with(self.root())) && dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| format!("Could not delete the files: {e}"))?;
            }
            let _ = std::fs::remove_dir_all(self.backups_dir(id));
        }
        let mut all = lock(&self.inner.servers);
        let next: Vec<Server> = all.iter().filter(|s| s.id != id).cloned().collect();
        self.persist(&next)?;
        *all = next;
        lock(&self.inner.errors).remove(id);
        Ok(())
    }

    /// Changes a server's own settings: name, picture, ports, passwords, mods, cluster and so on.
    pub fn update(&self, id: &str, a: &Value) -> Result<Server, String> {
        let others = self.servers();
        let launch_keys = ["map", "sessionName", "port", "queryPort", "rconPort", "rconEnabled", "maxPlayers", "serverPassword", "adminPassword", "mods", "clusterId", "battleye", "extra"];
        if self.is_alive(id) && launch_keys.iter().any(|k| a.get(*k).is_some()) {
            return Err("Stop the server first. These changes apply the next time it starts.".into());
        }
        let root = self.root().to_path_buf();
        self.change(id, |s| {
            if let Some(v) = a["name"].as_str() {
                let v = v.trim();
                if v.is_empty() { return Err("The name cannot be empty.".into()); }
                s.name = v.into();
            }
            if let Some(v) = a["icon"].as_str() { if crate::DINOS.contains(&v) { s.icon = v.into(); } }
            if let Some(v) = a["color"].as_str() { s.color = v.into(); }
            if let Some(v) = a["backupKeep"].as_u64() { s.backup_keep = v.clamp(1, 100) as usize; }
            let l = &mut s.launch;
            if let Some(v) = a["map"].as_str() {
                if !l.game.maps().iter().any(|m| m.0 == v) { return Err("Pick a map from the list.".into()); }
                l.map = v.into();
            }
            if let Some(v) = a["sessionName"].as_str() { l.session_name = v.trim().into(); }
            if let Some(v) = a["port"].as_u64() { l.port = u16::try_from(v).map_err(|_| PORT_TEXT)?; }
            if let Some(v) = a["queryPort"].as_u64() { l.query_port = u16::try_from(v).map_err(|_| PORT_TEXT)?; }
            if let Some(v) = a["rconPort"].as_u64() { l.rcon_port = u16::try_from(v).map_err(|_| PORT_TEXT)?; }
            if let Some(v) = a["rconEnabled"].as_bool() { l.rcon_enabled = v; }
            if let Some(v) = a["maxPlayers"].as_u64() { l.max_players = v.min(1000) as u32; }
            if let Some(v) = a["serverPassword"].as_str() { l.server_password = v.trim().into(); }
            if let Some(v) = a["adminPassword"].as_str() { l.admin_password = v.trim().into(); }
            if let Some(v) = a["battleye"].as_bool() { l.battleye = v; }
            if let Some(v) = a["extra"].as_array() {
                l.extra = v.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|x| !x.is_empty()).collect();
            }
            if let Some(v) = a["mods"].as_array() { l.mods = v.iter().filter_map(|x| x.as_str().map(String::from)).collect(); }
            if let Some(v) = a.get("clusterId") {
                match v.as_str().map(str::trim).filter(|c| !c.is_empty()) {
                    Some(c) => {
                        if let Some(o) = others.iter().find(|o| o.id != id && o.launch.cluster_id.as_deref() == Some(c) && o.game() != l.game) {
                            return Err(format!("The cluster \"{c}\" belongs to {}. Evolved and Ascended servers cannot share a cluster.", o.game().name()));
                        }
                        l.cluster_id = Some(c.into());
                        l.cluster_dir = Some(root.join("clusters").join(c).to_string_lossy().into_owned());
                    }
                    None => { l.cluster_id = None; l.cluster_dir = None; }
                }
            }
            l.validate()?;
            if let Some((o, p)) = store::port_clash(&others, id, l) {
                return Err(format!("Port {p} is already used by your server \"{}\". Pick different ports.", o.name));
            }
            if let Some(dir) = &l.cluster_dir { let _ = std::fs::create_dir_all(dir); }
            Ok(s.clone())
        })
    }

    // ---- install ----

    fn install(&self, id: &str) -> Option<Arc<Install>> { lock(&self.inner.installs).get(id).cloned() }

    fn installing(&self, id: &str) -> bool {
        self.install(id).map(|i| lock(&i.data).running).unwrap_or(false)
    }

    pub fn preflight(&self, game: Game, dir: Option<&str>) -> Value {
        let path = dir.filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| self.root().join("servers"));
        machine::preflight(game, &path)
    }

    pub fn install_state(&self, id: &str) -> Value {
        match self.install(id) {
            None => json!({ "running": false, "finished": false }),
            Some(i) => {
                let d = lock(&i.data);
                json!({ "running": d.running, "finished": d.finished, "percent": d.percent, "phase": d.phase,
                    "doneBytes": d.done_bytes, "totalBytes": d.total_bytes, "error": d.error,
                    "log": d.log.iter().rev().take(40).rev().collect::<Vec<_>>() })
            }
        }
    }

    pub fn cancel_install(&self, id: &str) {
        if let Some(i) = self.install(id) { i.cancel.store(true, Ordering::Relaxed); }
    }

    /// Downloads SteamCMD if needed, then installs or updates the server. Runs in the background.
    pub fn start_install(&self, id: &str) -> Result<(), String> {
        let server = self.server(id)?;
        if let Some(why) = server.game().unsupported_reason() { return Err(why.into()); }
        if self.is_alive(id) { return Err("Stop the server before updating it.".into()); }
        if self.installing(id) { return Err("It is already installing.".into()); }
        let report = machine::preflight(server.game(), &server.dir());
        // An update only needs room for what changed; a first install needs the whole game.
        let enough = if server.installed { report["freeDiskGb"].as_u64().is_none_or(|f| f >= 8) } else { report["canInstall"] == true };
        if !enough {
            let why = report["issues"].as_array().and_then(|a| a.iter().find(|i| i["level"] == "bad"))
                .and_then(|i| i["text"].as_str()).unwrap_or("This computer cannot install it.");
            return Err(why.to_string());
        }
        let state = Arc::new(Install { data: Mutex::new(InstallData { running: true, phase: "Starting".into(), ..Default::default() }), cancel: AtomicBool::new(false) });
        lock(&self.inner.installs).insert(id.to_string(), state.clone());
        lock(&self.inner.errors).remove(id);
        let this = self.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            let result = this.install_job(&id, &server, &state);
            let mut d = lock(&state.data);
            d.running = false;
            d.finished = true;
            match result {
                Ok(()) => { d.percent = 100.0; d.phase = "Done".into(); }
                Err(e) => d.error = Some(e),
            }
        });
        Ok(())
    }

    fn install_job(&self, id: &str, server: &Server, state: &Arc<Install>) -> Result<(), String> {
        let say = |t: &str| {
            let mut d = lock(&state.data);
            d.phase = t.to_string();
            d.log.push(t.to_string());
        };
        let exe = steamcmd::ensure_installed(&self.steam_dir(), &mut |t| say(t))?;
        self.run_steamcmd(id, server, state, &exe)
    }

    /// The part that does not touch the network by itself; tests give it a made-up program.
    fn run_steamcmd(&self, id: &str, server: &Server, state: &Arc<Install>, exe: &Path) -> Result<(), String> {
        // An update of a server that has saves gets a backup first.
        if server.installed && server.saves_dir().is_dir() {
            lock(&state.data).phase = "Backing up before the update".into();
            safety_backup(self, id, server, "before-update")?;
        }
        std::fs::create_dir_all(server.dir()).map_err(text)?;
        let args = steamcmd::install_args(&server.dir(), server.game().app_id());
        let mut last_error = String::new();
        for attempt in 1..=3 {
            if state.cancel.load(Ordering::Relaxed) { return Err("Cancelled.".into()); }
            if attempt > 1 { lock(&state.data).log.push(format!("Trying again ({attempt} of 3)")); }
            let ok = steamcmd::run(exe, &args, &state.cancel, &mut |ev| {
                let mut d = lock(&state.data);
                match ev {
                    Event::Progress(p) => { d.percent = p.percent; d.phase = p.phase; d.done_bytes = p.done_bytes; d.total_bytes = p.total_bytes; }
                    Event::Failure(m) => { last_error = m.clone(); d.log.push(m); }
                    Event::Text(t) => d.log.push(t),
                    Event::Success => d.log.push("Installed.".into()),
                }
                if d.log.len() > 300 { d.log.remove(0); }
            })?;
            if ok && server.exe().exists() {
                self.change(id, |s| { s.installed = true; Ok(()) })?;
                return Ok(());
            }
            if ok { last_error = "SteamCMD finished but the server program is missing.".into(); }
        }
        Err(if last_error.is_empty() { "The install did not finish. See the details below.".into() } else { last_error })
    }

    // ---- process ----

    fn adopt_running(&self) {
        let servers = self.servers();
        let mut sys = lock(&self.inner.sys);
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet));
        let mut rt = lock(&self.inner.runtime);
        for s in &servers {
            let exe = s.exe();
            if !s.installed || rt.contains_key(&s.id) { continue; }
            if let Some(p) = sys.processes().values().find(|p| p.exe().is_some_and(|e| e == exe)) {
                rt.insert(s.id.clone(), Rt { pid: p.pid().as_u32(), child: None, ready: true, stopping: false, log_from: 0, last_probe: Instant::now() });
            }
        }
    }

    fn pid_alive(&self, pid: u32) -> bool {
        let mut sys = lock(&self.inner.sys);
        sys.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true);
        sys.process(Pid::from_u32(pid)).is_some()
    }

    fn is_alive(&self, id: &str) -> bool {
        let pid = {
            let mut rt = lock(&self.inner.runtime);
            let Some(r) = rt.get_mut(id) else { return false };
            if let Some(c) = r.child.as_mut() {
                if c.try_wait().ok().flatten().is_some() {
                    rt.remove(id);
                    return false;
                }
                return true;
            }
            r.pid
        };
        if self.pid_alive(pid) { true } else { lock(&self.inner.runtime).remove(id); false }
    }

    /// stopped, not-installed, installing, starting, running or stopping.
    pub fn status(&self, id: &str) -> &'static str {
        let Ok(server) = self.server(id) else { return "stopped" };
        if self.installing(id) { return "installing"; }
        if !self.is_alive(id) { return if server.installed { "stopped" } else { "not-installed" }; }
        let (stopping, ready, from, probe_due, pid) = {
            let rt = lock(&self.inner.runtime);
            let Some(r) = rt.get(id) else { return "stopped" };
            (r.stopping, r.ready, r.log_from, r.last_probe.elapsed() > Duration::from_secs(10), r.pid)
        };
        if stopping { return "stopping"; }
        if ready { return "running"; }
        // Ready when the log says so, or when the remote console answers. No lock is held while reading.
        let (lines, next) = logs::read_from(&server.log_file(), Some(from));
        let mut now_ready = lines.iter().any(|l| l.text.contains(READY_MARKER));
        let probed = !now_ready && probe_due && server.launch.rcon_enabled;
        if probed {
            now_ready = Rcon::connect("127.0.0.1", server.launch.rcon_port, &server.launch.admin_password, Duration::from_secs(1)).is_ok();
        }
        if let Some(r) = lock(&self.inner.runtime).get_mut(id).filter(|r| r.pid == pid) {
            r.log_from = next;
            if now_ready { r.ready = true; }
            if probed { r.last_probe = Instant::now(); }
        }
        if now_ready { "running" } else { "starting" }
    }

    pub fn start(&self, id: &str) -> Result<(), String> {
        let server = self.server(id)?;
        if let Some(why) = server.game().unsupported_reason() { return Err(why.into()); }
        if self.installing(id) { return Err("It is still installing.".into()); }
        if !server.installed || !server.exe().exists() { return Err("The server is not installed yet. Install it first.".into()); }
        if self.is_alive(id) { return Err("It is already running.".into()); }
        if lock(&self.inner.restoring).contains(id) { return Err("A backup is being restored. Try again in a moment.".into()); }
        server.launch.validate()?;
        let l = &server.launch;
        for (port, what) in [(l.port, "game"), (l.port + 1, "game (raw)"), (l.query_port, "query")] {
            if !machine::udp_free(port) {
                return Err(format!("Port {port} ({what}) is already used by another program. Close it or change this server's ports."));
            }
        }
        if l.rcon_enabled && !machine::tcp_free(l.rcon_port) {
            return Err(format!("Port {} (remote console) is already used by another program.", l.rcon_port));
        }
        self.write_start_files(&server)?;
        let log_from = logs::size(&server.log_file());
        let mut cmd = Command::new(server.exe());
        cmd.current_dir(server.exe().parent().unwrap_or(Path::new("."))).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // No console window, and the launch line exactly as ARK's own batch files write it.
            cmd.creation_flags(0x0800_0000).raw_arg(l.command_line());
        }
        #[cfg(not(windows))]
        cmd.args(l.args());
        let child = cmd.spawn().map_err(|e| format!("The server would not start: {e}"))?;
        lock(&self.inner.errors).remove(id);
        lock(&self.inner.runtime).insert(id.to_string(), Rt { pid: child.id(), child: Some(child), ready: false, stopping: false, log_from, last_probe: Instant::now() });
        Ok(())
    }

    /// Files the game reads at launch that Nodexity owns: the mod list for Evolved.
    fn write_start_files(&self, server: &Server) -> Result<(), String> {
        std::fs::create_dir_all(server.config_dir()).map_err(text)?;
        if server.game() == Game::Ase {
            let path = server.config_dir().join(File::GameUserSettings.file_name());
            let mut ini = Ini::parse(&read_text(&path)?);
            if server.launch.mods.is_empty() {
                ini.remove("ServerSettings", "ActiveMods");
            } else {
                ini.set("ServerSettings", "ActiveMods", &mods::active_mods_value(&server.launch.mods));
            }
            write_atomic(&path, &ini.render())?;
        }
        Ok(())
    }

    fn rcon(&self, server: &Server) -> Result<Rcon, String> {
        if !server.launch.rcon_enabled { return Err("The remote console is turned off for this server.".into()); }
        Rcon::connect("127.0.0.1", server.launch.rcon_port, &server.launch.admin_password, Duration::from_secs(4))
    }

    pub fn command(&self, id: &str, command: &str) -> Result<String, String> {
        let server = self.server(id)?;
        let command = command.trim();
        if command.is_empty() { return Err("Type a command first.".into()); }
        if command.contains(['\n', '\r']) { return Err("One command at a time.".into()); }
        if !self.is_alive(id) { return Err("The server is not running.".into()); }
        let reply = self.rcon(&server)?.exec(command)?;
        // ARK answers a command that prints nothing with this line; it is not a failure.
        Ok(if reply.contains("Server received, But no response") { "Done.".into() } else { reply })
    }

    pub fn players(&self, id: &str) -> Result<Vec<Value>, String> {
        Ok(parse_players(&self.command(id, "ListPlayers")?))
    }

    /// Marks a running server as stopping. False when it is not running or already stopping.
    fn begin_stop(&self, id: &str) -> Option<u32> {
        if !self.is_alive(id) { return None; }
        let mut rt = lock(&self.inner.runtime);
        match rt.get_mut(id) {
            Some(r) if !r.stopping => { r.stopping = true; Some(r.pid) }
            _ => None,
        }
    }

    fn alive_pid(&self, id: &str, pid: u32) -> bool {
        lock(&self.inner.runtime).get(id).is_some_and(|r| r.pid == pid) && self.is_alive(id)
    }

    /// Saves and asks the game to exit through the remote console (retrying while it is busy),
    /// otherwise asks the process politely; it is killed only if it will not leave, and then the
    /// server's error line says so. Tied to the process that was running when it began, so a
    /// server started meanwhile is never touched.
    fn stop_blocking(&self, id: &str, server: &Server, pid: u32) {
        let t = *lock(&self.inner.timing);
        let mut connected = false;
        if server.launch.rcon_enabled {
            for attempt in 0..t.rcon_tries {
                if attempt > 0 { std::thread::sleep(t.rcon_gap); }
                if !self.alive_pid(id, pid) { break; }
                let Ok(mut r) = self.rcon(server) else { continue };
                connected = true;
                let _ = r.exec("SaveWorld");
                let _ = r.exec("DoExit"); // the game may close the connection before it answers
                break;
            }
        }
        let mut forced = None;
        if connected {
            self.wait_gone(id, pid, t.exit_wait);
            if self.alive_pid(id, pid) { forced = Some("did not leave after it was told to save and exit"); }
        } else if self.alive_pid(id, pid) {
            polite_terminate(pid);
            self.wait_gone(id, pid, t.polite_wait);
            if self.alive_pid(id, pid) {
                forced = Some(if server.launch.rcon_enabled { "never answered the remote console and ignored a polite shutdown request" } else { "has the remote console turned off and ignored a polite shutdown request" });
            }
        }
        if let Some(why) = forced {
            self.kill_now(id, Some(pid));
            lock(&self.inner.errors).insert(id.to_string(),
                format!("The server {why}, so it was force-stopped. Anything since its last autosave is lost. Keep the remote console on so it can save before it stops."));
        }
        let mut rt = lock(&self.inner.runtime);
        if rt.get(id).is_some_and(|r| r.pid == pid) { rt.remove(id); }
    }

    fn wait_gone(&self, id: &str, pid: u32, limit: Duration) {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline && self.alive_pid(id, pid) { std::thread::sleep(Duration::from_millis(100)); }
    }

    pub fn stop(&self, id: &str) -> Result<(), String> {
        let server = self.server(id)?;
        lock(&self.inner.restarting).remove(id);
        let Some(pid) = self.begin_stop(id) else { return Ok(()) };
        let this = self.clone();
        let id = id.to_string();
        std::thread::spawn(move || this.stop_blocking(&id, &server, pid));
        Ok(())
    }

    fn kill_now(&self, id: &str, only_pid: Option<u32>) {
        let mut rt = lock(&self.inner.runtime);
        let Some(r) = rt.get_mut(id) else { return };
        if only_pid.is_some_and(|p| p != r.pid) { return; }
        let pid = r.pid;
        match r.child.as_mut() {
            Some(c) => {
                steamcmd::kill(c, pid);
                let _ = c.wait();
            }
            None => {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(0x0800_0000).output();
                }
                #[cfg(not(windows))]
                let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
            }
        }
        rt.remove(id);
    }

    pub fn kill(&self, id: &str) -> Result<(), String> {
        lock(&self.inner.restarting).remove(id);
        self.kill_now(id, None);
        Ok(())
    }

    /// Stop, then start again, all in one background job.
    pub fn restart(&self, id: &str) -> Result<(), String> {
        if !self.is_alive(id) { return self.start(id); }
        let server = self.server(id)?;
        let Some(pid) = self.begin_stop(id) else { return Ok(()) };
        lock(&self.inner.restarting).insert(id.to_string());
        let this = self.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            this.stop_blocking(&id, &server, pid);
            if !lock(&this.inner.restarting).remove(&id) { return; } // stopped or killed meanwhile
            if let Err(e) = this.start(&id) { lock(&this.inner.errors).insert(id, e); }
        });
        Ok(())
    }

    /// For when the app closes: save and stop every running server, waiting for them.
    pub fn stop_all(&self) {
        lock(&self.inner.restarting).clear();
        let ids: Vec<String> = self.servers().into_iter().map(|s| s.id).filter(|id| self.is_alive(id)).collect();
        for id in &ids { let _ = self.stop(id); }
        let deadline = Instant::now() + Duration::from_secs(240);
        while Instant::now() < deadline && ids.iter().any(|id| self.is_alive(id)) { std::thread::sleep(Duration::from_millis(500)); }
    }

    pub fn stats(&self, id: &str) -> Value {
        let Some(pid) = lock(&self.inner.runtime).get(id).map(|r| r.pid) else { return json!({ "running": false }) };
        let mut sys = lock(&self.inner.sys);
        sys.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true);
        match sys.process(Pid::from_u32(pid)) {
            Some(p) => json!({ "running": true, "cpu": (p.cpu_usage() * 10.0).round() / 10.0, "ramMb": p.memory() / 1024 / 1024, "uptime": p.run_time() }),
            None => json!({ "running": false }),
        }
    }

    pub fn logs(&self, id: &str, offset: Option<u64>) -> Result<Value, String> {
        let server = self.server(id)?;
        let (lines, next) = logs::read_from(&server.log_file(), offset);
        Ok(json!({ "lines": lines, "offset": next }))
    }

    /// One server for the screens: its record, state, any problem, and a launch line to show.
    pub fn describe(&self, s: &Server) -> Value {
        let mut v = serde_json::to_value(s).unwrap_or(Value::Null);
        v["status"] = json!(self.status(&s.id));
        v["gameName"] = json!(s.game().name());
        v["error"] = json!(lock(&self.inner.errors).get(&s.id).cloned());
        v["launchLine"] = json!(s.launch.display_line());
        v["modSource"] = json!(s.game().mod_source());
        v["mapName"] = json!(s.game().maps().iter().find(|m| m.0 == s.launch.map).map(|m| m.1).unwrap_or(&s.launch.map));
        v
    }

    // ---- settings files ----

    fn ini_path(&self, server: &Server, file: File) -> PathBuf { server.config_dir().join(file.file_name()) }

    fn read_ini(&self, server: &Server, file: File) -> Result<Ini, String> {
        Ok(Ini::parse(&read_text(&self.ini_path(server, file))?))
    }

    fn write_ini(&self, server: &Server, file: File, ini: &Ini) -> Result<(), String> {
        if self.is_alive(&server.id) {
            return Err("Stop the server first. ARK rewrites its settings files while it shuts down and would undo the change.".into());
        }
        let path = self.ini_path(server, file);
        if path.exists() {
            let _ = std::fs::copy(&path, path.with_extension("ini.nodexity-backup"));
        }
        write_atomic(&path, &ini.render())
    }

    pub fn settings(&self, id: &str) -> Result<Value, String> {
        let server = self.server(id)?;
        let (gus, game) = (self.read_ini(&server, File::GameUserSettings)?, self.read_ini(&server, File::Game)?);
        let items: Vec<Value> = settings::DEFS.iter().map(|d| {
            let ini = if d.file == File::Game { &game } else { &gus };
            let (value, set) = settings::current(d, ini);
            let kind = match d.kind { settings::Kind::Float => "float", settings::Kind::Int => "int", settings::Kind::Bool => "bool", settings::Kind::Text => "text" };
            json!({ "key": d.key, "label": d.label, "group": d.group, "help": d.help, "file": d.file, "kind": kind,
                "default": d.default, "min": d.min, "max": d.max, "value": value, "isSet": set })
        }).collect();
        Ok(json!({ "items": items, "exists": self.ini_path(&server, File::GameUserSettings).exists(), "folder": server.config_dir() }))
    }

    /// `changes` is `{ "Key": "value", ... }`. Everything is checked before anything is written.
    pub fn settings_set(&self, id: &str, changes: &Value) -> Result<(), String> {
        let server = self.server(id)?;
        let map = changes.as_object().ok_or("Nothing to change.")?;
        let (mut gus, mut game) = (self.read_ini(&server, File::GameUserSettings)?, self.read_ini(&server, File::Game)?);
        let (mut touch_gus, mut touch_game) = (false, false);
        for (key, value) in map {
            let def = settings::find(key).ok_or_else(|| format!("Unknown setting {key}."))?;
            let v = match value { Value::String(s) => s.clone(), other => other.to_string() };
            if def.file == File::Game {
                settings::apply(&mut game, def, &v)?;
                touch_game = true;
            } else {
                settings::apply(&mut gus, def, &v)?;
                touch_gus = true;
            }
        }
        if touch_gus { self.write_ini(&server, File::GameUserSettings, &gus)?; }
        if touch_game { self.write_ini(&server, File::Game, &game)?; }
        Ok(())
    }

    pub fn ini_get(&self, id: &str, file: &str) -> Result<String, String> {
        let server = self.server(id)?;
        let file = File::parse(file).ok_or("Unknown file.")?;
        read_text(&self.ini_path(&server, file))
    }

    pub fn ini_put(&self, id: &str, file: &str, body: &str) -> Result<(), String> {
        let server = self.server(id)?;
        let file = File::parse(file).ok_or("Unknown file.")?;
        self.write_ini(&server, file, &Ini::parse(body))
    }

    // ---- backups ----

    pub fn backups(&self, id: &str) -> Result<Value, String> {
        self.server(id)?;
        Ok(json!({ "items": backup::list(&self.backups_dir(id), id), "folder": self.backups_dir(id) }))
    }

    pub fn backup_create(&self, id: &str, label: Option<&str>) -> Result<String, String> {
        let server = self.server(id)?;
        if self.status(id) == "running" {
            // Ask the game to write its world first, so the copy is current.
            if let Ok(mut r) = self.rcon(&server) {
                let _ = r.exec("SaveWorld");
                std::thread::sleep(Duration::from_secs(3));
            }
        }
        let name = backup::create(id, &server.saves_dir(), &server.config_dir(), &self.backups_dir(id), label, Local::now())?;
        backup::prune(&self.backups_dir(id), id, server.backup_keep);
        Ok(name)
    }

    fn backup_file(&self, id: &str, file: &str) -> Result<PathBuf, String> {
        if backup::parse_backup_name(id, file).is_none() { return Err("That is not one of this server's backups.".into()); }
        let p = self.backups_dir(id).join(file);
        if p.exists() { Ok(p) } else { Err("That backup file is gone.".into()) }
    }

    pub fn backup_restore(&self, id: &str, file: &str) -> Result<(), String> {
        let server = self.server(id)?;
        if !lock(&self.inner.restoring).insert(id.to_string()) { return Err("A restore is already running.".into()); }
        if self.is_alive(id) {
            lock(&self.inner.restoring).remove(id);
            return Err("Stop the server before restoring a backup.".into());
        }
        let path = match self.backup_file(id, file) {
            Ok(p) => p,
            Err(e) => { lock(&self.inner.restoring).remove(id); return Err(e); }
        };
        // Keep what is there now, in case this was a mistake.
        let result = safety_backup(self, id, &server, "before-restore")
            .map_err(|e| format!("{e} Nothing was changed."))
            .and_then(|_| backup::restore(&path, &server.saves_dir(), &server.config_dir()));
        lock(&self.inner.restoring).remove(id);
        result
    }

    pub fn backup_delete(&self, id: &str, file: &str) -> Result<(), String> {
        std::fs::remove_file(self.backup_file(id, file)?).map_err(text)
    }

    // ---- network and clusters ----

    pub fn net(&self, id: &str) -> Result<Value, String> {
        let s = self.server(id)?;
        let l = &s.launch;
        let ip = machine::local_address();
        let mut ports = vec![
            json!({ "port": l.port, "proto": "UDP", "what": "Game", "forward": true }),
            json!({ "port": l.port + 1, "proto": "UDP", "what": "Game (raw sockets)", "forward": s.game() == Game::Ase }),
            json!({ "port": l.query_port, "proto": "UDP", "what": "Server list and query", "forward": true }),
        ];
        if l.rcon_enabled {
            ports.push(json!({ "port": l.rcon_port, "proto": "TCP", "what": "Remote console (keep private)", "forward": false }));
        }
        let forward: Vec<String> = ports.iter().filter(|p| p["forward"] == true).map(|p| p["port"].to_string()).collect();
        let safe_name: String = s.name.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect();
        let (firewall_title, firewall) = if cfg!(windows) {
            ("Windows firewall", format!("netsh advfirewall firewall add rule name=\"ARK {safe_name}\" dir=in action=allow protocol=UDP localport={}", forward.join(",")))
        } else {
            ("Firewall (Linux, ufw)", format!("sudo ufw allow {}/udp", forward.join(",")))
        };
        let join = match s.game() {
            Game::Ase => ip.as_ref().map(|ip| format!("{ip}:{}", l.query_port)),
            Game::Asa => ip.as_ref().map(|ip| format!("{ip}:{}", l.port)),
        };
        let how = match s.game() {
            Game::Ase => "In ARK press Tab and type  open ADDRESS:QUERYPORT , or add the address to Favorites in Steam's server browser.",
            Game::Asa => "In ARK: Survival Ascended pick Join Game, Unofficial, and search for the server name. Or use the address with the game port.",
        };
        Ok(json!({ "localAddress": ip, "join": join, "ports": ports, "firewall": firewall, "firewallTitle": firewall_title, "how": how, "game": s.game().id() }))
    }

    pub fn public_address(&self) -> Result<String, String> { machine::public_address() }

    pub fn clusters(&self) -> Value {
        let mut map: Vec<(String, Vec<Server>)> = Vec::new();
        for s in self.servers() {
            if let Some(c) = s.launch.cluster_id.clone() {
                match map.iter_mut().find(|(id, _)| *id == c) { Some((_, v)) => v.push(s), None => map.push((c, vec![s])) }
            }
        }
        json!(map.iter().map(|(id, v)| json!({ "id": id, "dir": self.root().join("clusters").join(id), "game": v[0].game().id(),
            "servers": v.iter().map(|s| json!({ "id": s.id, "name": s.name })).collect::<Vec<_>>() })).collect::<Vec<_>>())
    }
}

/// Asks a process to shut down the normal way. On Windows that is a close request without force;
/// elsewhere SIGTERM. A console program without a window may ignore it, which is why the caller waits.
fn polite_terminate(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill").args(["/PID", &pid.to_string()]).creation_flags(0x0800_0000).output();
    }
    #[cfg(not(windows))]
    let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).output();
}

/// Backs up before something that replaces files. Nothing to back up is fine; a failure is not.
fn safety_backup(ark: &Ark, id: &str, server: &Server, label: &str) -> Result<(), String> {
    match backup::create(id, &server.saves_dir(), &server.config_dir(), &ark.backups_dir(id), Some(label), Local::now()) {
        Ok(_) => Ok(()),
        Err(e) if e.starts_with("There is nothing") => Ok(()),
        Err(e) => Err(format!("Could not back up the current world first: {e}")),
    }
}

pub fn parse_players(out: &str) -> Vec<Value> {
    out.lines().filter_map(|l| {
        let (n, rest) = l.trim().split_once('.')?;
        n.trim().parse::<u32>().ok()?;
        let (name, id) = rest.rsplit_once(',')?;
        Some(json!({ "name": name.trim(), "id": id.trim() }))
    }).collect()
}

/// 16 letters and digits from the system's random seed. Good enough for a local console password.
pub fn random_password() -> String {
    use std::hash::{BuildHasher, Hasher};
    const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut out = String::new();
    while out.len() < 16 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_usize(out.len());
        out.push(CHARS[(h.finish() % CHARS.len() as u64) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_parse() {
        let p = parse_players("0. Ann, 76561198000000001\n1. Bob the Great, 76561198000000002\n");
        assert_eq!(p.len(), 2);
        assert_eq!(p[1]["name"], "Bob the Great");
        assert!(parse_players("No Players Connected ").is_empty());
    }

    #[test]
    fn utf16_files_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("GameUserSettings.ini");
        let mut bytes = vec![0xFF, 0xFE];
        for u in "[ServerSettings]\r\nSessionName=Caf\u{e9} \u{1F995}\r\n".encode_utf16() { bytes.extend(u.to_le_bytes()); }
        std::fs::write(&p, &bytes).unwrap();
        let text = read_text(&p).unwrap();
        assert!(text.contains("Caf\u{e9} \u{1F995}"));
        let mut ini = Ini::parse(&text);
        ini.set("ServerSettings", "XPMultiplier", "2.0");
        write_atomic(&p, &ini.render()).unwrap();
        let after = std::fs::read(&p).unwrap();
        assert_eq!(&after[..2], &[0xFF, 0xFE]);
        let back = read_text(&p).unwrap();
        assert!(back.contains("XPMultiplier=2.0") && back.contains("\u{1F995}"));
        std::fs::write(&p, [0xC3, 0x28]).unwrap();
        assert!(read_text(&p).unwrap_err().contains("did not change"));
        assert_eq!(decode(&encode("a\u{e9}", Enc::Utf16Be)).unwrap(), "a\u{e9}");
    }

    fn fast() -> Timing {
        Timing { rcon_tries: 1, rcon_gap: Duration::from_millis(10), exit_wait: Duration::from_millis(300), polite_wait: Duration::from_millis(300) }
    }

    /// A long-lived stand-in for a game process, registered as if the manager had started it.
    fn fake_running(ark: &Ark, id: &str) -> u32 {
        #[cfg(windows)]
        let child = Command::new("ping").args(["-n", "120", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        #[cfg(not(windows))]
        let child = Command::new("sleep").arg("120").spawn().unwrap();
        let pid = child.id();
        lock(&ark.inner.runtime).insert(id.to_string(), Rt { pid, child: Some(child), ready: true, stopping: false, log_from: 0, last_probe: Instant::now() });
        pid
    }

    #[test]
    fn stop_without_the_remote_console_says_it_had_to_force() {
        let tmp = tempfile::tempdir().unwrap();
        let (ark, s) = make(tmp.path());
        ark.update(&s.id, &json!({ "rconEnabled": false })).unwrap();
        *lock(&ark.inner.timing) = fast();
        let pid = fake_running(&ark, &s.id);
        assert!(ark.is_alive(&s.id));
        let server = ark.server(&s.id).unwrap();
        assert_eq!(ark.begin_stop(&s.id), Some(pid));
        ark.stop_blocking(&s.id, &server, pid);
        assert!(!ark.is_alive(&s.id));
        let note = lock(&ark.inner.errors).get(&s.id).cloned().unwrap_or_default();
        assert!(note.contains("force-stopped"), "{note}");
    }

    #[test]
    fn a_stop_or_kill_during_a_restart_keeps_the_server_down() {
        let tmp = tempfile::tempdir().unwrap();
        let (ark, s) = make(tmp.path());
        ark.update(&s.id, &json!({ "rconEnabled": false })).unwrap();
        *lock(&ark.inner.timing) = fast();
        fake_running(&ark, &s.id);
        ark.restart(&s.id).unwrap();
        assert!(lock(&ark.inner.restarting).contains(&s.id));
        ark.kill(&s.id).unwrap(); // the user changed their mind
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if !lock(&ark.inner.restarting).contains(&s.id) && !ark.is_alive(&s.id) { break; }
        }
        std::thread::sleep(Duration::from_millis(500));
        assert!(!ark.is_alive(&s.id));
        // start() on this uninstalled server would have left an error behind.
        let late = lock(&ark.inner.errors).get(&s.id).cloned().unwrap_or_default();
        assert!(!late.contains("not installed"), "restart still ran start(): {late}");
    }

    #[test]
    fn servers_in_one_cluster_share_its_folder_and_name() {
        let tmp = tempfile::tempdir().unwrap();
        let (ark, a) = make(tmp.path());
        let b = ark.create(&json!({ "name": "Second", "game": a.launch.game.id() })).unwrap();
        for id in [&a.id, &b.id] { ark.update(id, &json!({ "clusterId": "home" })).unwrap(); }
        let (la, lb) = (ark.server(&a.id).unwrap().launch, ark.server(&b.id).unwrap().launch);
        let pick = |l: &crate::launch::Launch| l.args().into_iter().filter(|x| x.starts_with("-cluster") || x.starts_with("-ClusterDir")).collect::<Vec<_>>();
        assert_eq!(pick(&la).len(), 2);
        assert_eq!(pick(&la), pick(&lb));
        assert!(pick(&la)[1].ends_with("home"));
        assert_ne!(la.port, lb.port, "each server still gets its own ports");
        assert_eq!(ark.clusters()[0]["servers"].as_array().map(|v| v.len()), Some(2));
        ark.update(&b.id, &json!({ "clusterId": "" })).unwrap();
        assert!(pick(&ark.server(&b.id).unwrap().launch).is_empty());
    }

    #[test]
    fn password_shape() {
        let a = random_password();
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(a, random_password());
    }

    fn make(tmp: &Path) -> (Ark, Server) {
        let ark = Ark::new(tmp.to_path_buf());
        let s = ark.create(&json!({ "name": "Test Island", "game": if cfg!(windows) { "asa" } else { "ase" }, "maxPlayers": 10 })).unwrap();
        (ark, s)
    }

    #[test]
    fn create_update_settings_backup_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let (ark, s) = make(tmp.path());
        assert_eq!(s.id, "test-island");
        assert_eq!(ark.status(&s.id), "not-installed");
        assert_eq!(Ark::new(tmp.path().to_path_buf()).servers().len(), 1);
        let second = ark.create(&json!({ "name": "Second", "game": s.game().id() })).unwrap();
        assert_ne!(second.launch.port, s.launch.port);
        assert!(ark.update(&second.id, &json!({ "port": s.launch.port })).unwrap_err().contains("already used by your server"));
        let u = ark.update(&s.id, &json!({ "sessionName": "Renamed", "mods": ["931874"], "clusterId": "home", "extra": ["-NoTransferFromFiltering"] })).unwrap();
        assert_eq!(u.launch.cluster_id.as_deref(), Some("home"));
        assert!(ark.update(&s.id, &json!({ "sessionName": "bad?" })).is_err());

        // Settings on a file that has unknown keys and comments that must survive.
        std::fs::create_dir_all(s.config_dir()).unwrap();
        std::fs::write(s.config_dir().join("GameUserSettings.ini"), "[ServerSettings]\n; keep\nOddKey=1\nXPMultiplier=2.0\n").unwrap();
        ark.settings_set(&s.id, &json!({ "TamingSpeedMultiplier": "5", "ServerPVE": true, "EggHatchSpeedMultiplier": 10 })).unwrap();
        let text = ark.ini_get(&s.id, "gameusersettings").unwrap();
        assert!(text.contains("; keep") && text.contains("OddKey=1") && text.contains("TamingSpeedMultiplier=5.0") && text.contains("ServerPVE=True"));
        assert!(ark.ini_get(&s.id, "game").unwrap().contains("EggHatchSpeedMultiplier=10.0"));
        assert!(ark.settings_set(&s.id, &json!({ "XPMultiplier": "-3" })).is_err());
        assert_eq!(ark.ini_get(&s.id, "gameusersettings").unwrap(), text);
        let view = ark.settings(&s.id).unwrap();
        assert!(view["items"].as_array().unwrap().iter().any(|i| i["key"] == "XPMultiplier" && i["value"] == "2.0" && i["isSet"] == true));

        // Backups.
        std::fs::create_dir_all(s.saves_dir()).unwrap();
        std::fs::write(s.saves_dir().join("world.ark"), b"w").unwrap();
        let name = ark.backup_create(&s.id, Some("manual")).unwrap();
        assert!(name.ends_with("_manual.zip"));
        std::fs::write(s.saves_dir().join("world.ark"), b"changed").unwrap();
        ark.backup_restore(&s.id, &name).unwrap();
        assert_eq!(std::fs::read(s.saves_dir().join("world.ark")).unwrap(), b"w");
        assert!(ark.backup_restore(&s.id, "../evil.zip").is_err());
        assert!(ark.backups(&s.id).unwrap()["items"].as_array().unwrap().len() >= 2);

        assert!(ark.net(&s.id).unwrap()["firewall"].as_str().unwrap().contains("7777"));
        assert_eq!(ark.clusters().as_array().unwrap().len(), 1);
        ark.delete(&s.id, true).unwrap();
        assert!(!s.dir().exists());
        assert_eq!(ark.servers().len(), 1);
    }

    #[test]
    fn guard_rails_before_install() {
        let tmp = tempfile::tempdir().unwrap();
        let (ark, s) = make(tmp.path());
        assert!(ark.start(&s.id).unwrap_err().contains("not installed"));
        assert_eq!(ark.install_state(&s.id)["running"], false);
        assert!(ark.command(&s.id, "ListPlayers").unwrap_err().contains("not running"));
        assert!(ark.stop(&s.id).is_ok());
    }

    /// The install job with a made-up steamcmd that writes the server program, then fails once.
    #[test]
    fn install_job_with_a_fake_steamcmd() {
        let tmp = tempfile::tempdir().unwrap();
        let (ark, s) = make(tmp.path());
        let rel = s.game().exe_relative();
        let parent = Path::new(rel).parent().unwrap().to_string_lossy().into_owned();
        #[cfg(windows)]
        let (fake, body) = (tmp.path().join("fake.cmd"), format!(
            "@echo off\r\necho  Update state (0x61) downloading, progress: 50.00 (5 / 10)\r\nmkdir \"%~2\\{}\"\r\necho x> \"%~2\\{}\"\r\necho Success! App 'x' fully installed.\r\n",
            parent.replace('/', "\\"), rel.replace('/', "\\")));
        #[cfg(not(windows))]
        let (fake, body) = (tmp.path().join("fake.sh"), format!(
            "#!/bin/sh\necho ' Update state (0x61) downloading, progress: 50.00 (5 / 10)'\nmkdir -p \"$2/{parent}\"\necho x > \"$2/{rel}\"\necho \"Success! App 'x' fully installed.\"\n"));
        std::fs::write(&fake, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let state = Arc::new(Install { data: Mutex::new(InstallData { running: true, ..Default::default() }), cancel: AtomicBool::new(false) });
        ark.run_steamcmd(&s.id, &s, &state, &fake).unwrap();
        assert!(ark.server(&s.id).unwrap().installed);
        assert_eq!(lock(&state.data).percent, 50.0);
        assert_eq!(ark.status(&s.id), "stopped");
    }
}
