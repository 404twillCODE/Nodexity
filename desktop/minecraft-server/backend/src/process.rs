//! Running servers: start, stop, console. Ported from `server-lifecycle.js`.
use crate::{config::Store, java};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System};

/// Receives console output: `(server, "stdout" | "stderr", text)`.
pub type LogSink = Arc<dyn Fn(&str, &str, &str) + Send + Sync>;

struct Running {
    pid: u32,
    stdin: ChildStdin,
}

#[derive(Default)]
struct State {
    running: HashMap<String, Running>,
    starting: HashSet<String>,
    /// Stopped servers whose worlds or add-ons are being changed.
    held: HashSet<String>,
    /// Servers an automatic backup is copying right now. They may still start and stop.
    copying: HashSet<String>,
    players: HashMap<String, (u32, u32)>,
    names: HashMap<String, Vec<String>>,
    /// Answers to `list` still owed to the app itself, which are not shown.
    polled: HashMap<String, Poll>,
}

#[derive(Clone, Copy, Default)]
struct Poll {
    owed: u8,
    /// Old servers and EssentialsX put the names on the lines after the count: how many are
    /// still to come, and when the count was seen.
    follow: Option<(u32, Instant)>,
}

/// A plugin's log line saying the console ran `/list`, like "[Essentials] CONSOLE issued server command: /list".
fn is_list_echo(line: &str) -> bool {
    let text = strip_formatting(line.trim_end());
    text.rsplit_once("issued server command: ").is_some_and(|(_, command)| command.trim().eq_ignore_ascii_case("/list"))
}

/// The names on a line that continues a `list` answer, or `None` if it is something else.
fn follow_names(line: &str) -> Option<Vec<String>> {
    let text = strip_formatting(line.trim_end());
    let body = text.rsplit_once("]: ").map_or(text.as_str(), |(_, body)| body).trim();
    // EssentialsX writes "default: Alex, [AFK] ~Sam". A group is one word, so
    // "Alex lost connection: Disconnected" is not taken for one.
    let list = match body.split_once(": ") {
        Some((group, list)) if !group.contains(' ') => list,
        Some(_) => return None,
        None => body,
    };
    let mut names = Vec::new();
    for entry in list.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let bare = entry.rsplit(']').next().unwrap_or(entry).trim().trim_start_matches('~');
        names.push(split_names(bare).into_iter().next().filter(|n| n == bare)?);
    }
    Some(names)
}

#[derive(Clone)]
pub struct Manager {
    pub store: Arc<Store>,
    state: Arc<Mutex<State>>,
    sink: LogSink,
}

/// Lets go of a held server when dropped.
struct Release<'a>(&'a Manager, &'a str);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.state().held.remove(self.1);
    }
}

/// A server name is one folder name. Anything else could reach outside the servers folder.
pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name != "." && name != ".." && !name.starts_with('_') && !name.contains(['/', '\\', ':', '\0'])
}

fn failure(message: impl Into<String>) -> Value {
    json!({ "success": false, "error": message.into() })
}

fn processes(pid: Option<u32>) -> System {
    let mut system = System::new();
    let only;
    let which = match pid {
        Some(p) => {
            only = [Pid::from_u32(p)];
            ProcessesToUpdate::Some(&only)
        }
        None => ProcessesToUpdate::All,
    };
    system.refresh_processes_specifics(which, true, ProcessRefreshKind::nothing());
    system
}

/// A saved PID counts only while it is still a Java process: PIDs get reused.
pub fn java_alive(pid: u32) -> bool {
    processes(Some(pid))
        .process(Pid::from_u32(pid))
        .is_some_and(|p| p.name().to_string_lossy().to_lowercase().contains("java"))
}

/// Asks a server we have no console for to save and exit, as Ctrl+C would. `false` if it could
/// not be asked.
#[cfg(unix)]
fn ask_to_stop(pid: u32) -> bool {
    processes(Some(pid)).process(Pid::from_u32(pid)).and_then(|p| p.kill_with(Signal::Term)) == Some(true)
}

/// The server has a hidden console of its own, which is joined just long enough to send Ctrl+C.
/// Not possible while this program has a console itself.
#[cfg(windows)]
fn ask_to_stop(pid: u32) -> bool {
    use std::ffi::c_void;
    type Handler = unsafe extern "system" fn(u32) -> i32;
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
        fn FreeConsole() -> i32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
    }
    // The event reaches everything on the console, this program included. A handler stays in
    // place however late the event arrives, and unlike the "ignore" switch is not passed on to
    // servers started afterwards.
    unsafe extern "system" fn stay(event: u32) -> i32 {
        i32::from(event <= 1)
    }
    // Input, output and error. Joining a console can replace them.
    const STANDARD: [u32; 3] = [-10i32 as u32, -11i32 as u32, -12i32 as u32];
    // A process can only be joined to one console at a time.
    static JOINED: Mutex<()> = Mutex::new(());
    let _one = JOINED.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: console calls; the only buffer is passed with its own length.
    unsafe {
        let before = STANDARD.map(|which| GetStdHandle(which));
        if AttachConsole(pid) == 0 {
            return false;
        }
        // A process number can be reused, say by Java run by hand in a terminal. Everything on
        // that terminal would get the Ctrl+C, so only a console of the server's own will do.
        let mut list = [0u32; 64];
        let count = GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) as usize;
        let system = processes(None);
        let ours = |mut p: Pid| {
            for _ in 0..16 {
                if p.as_u32() == pid {
                    return true;
                }
                match system.process(p).and_then(|found| found.parent()) {
                    Some(parent) => p = parent,
                    None => break,
                }
            }
            false
        };
        let own_console = (1..=list.len()).contains(&count)
            && list[..count].iter().all(|&p| p == std::process::id() || ours(Pid::from_u32(p)));
        let sent = own_console && SetConsoleCtrlHandler(Some(stay), 1) != 0 && GenerateConsoleCtrlEvent(0, 0) != 0;
        if sent {
            thread::sleep(Duration::from_millis(500));
        }
        FreeConsole();
        for (which, handle) in STANDARD.into_iter().zip(before) {
            SetStdHandle(which, handle);
        }
        sent
    }
}

fn kill_tree(pid: u32) {
    let system = processes(None);
    let mut targets = vec![Pid::from_u32(pid)];
    let mut index = 0;
    while index < targets.len() {
        let parent = targets[index];
        for (child, p) in system.processes() {
            if p.parent() == Some(parent) && p.thread_kind().is_none() && !targets.contains(child) {
                targets.push(*child);
            }
        }
        index += 1;
    }
    for target in targets.iter().rev() {
        if let Some(p) = system.process(*target) {
            if p.kill_with(Signal::Kill).is_none() {
                p.kill();
            }
        }
    }
}

fn strip_formatting(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => while chars.next().is_some_and(|c| c != 'm') {},
            '§' => {
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

/// "There are 2 of a max of 20 players online" and the "2/20 players online" variants.
pub fn parse_player_count(line: &str) -> Option<(u32, u32)> {
    let line = strip_formatting(line).to_lowercase();
    if !line.contains("player") || !line.contains("online") {
        return None;
    }
    let body = line.rsplit_once("]: ").map_or(line.as_str(), |(_, b)| b);
    // "out of maximum" is how EssentialsX words it.
    if !(body.contains("of a max of") || body.contains("out of maximum") || body.contains('/')) {
        return None;
    }
    let mut numbers = body.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok());
    let (online, next) = (numbers.next()?, numbers.next()?);
    // EssentialsX with hidden players says "1/1 out of maximum 20".
    let max = if body.contains("out of maximum") { numbers.last().unwrap_or(next) } else { next };
    Some((online, max))
}

/// The names after "players online:".
fn split_names(text: &str) -> Vec<String> {
    strip_formatting(text).split(',').map(str::trim)
        .filter(|n| !n.is_empty() && n.len() <= 32 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .map(str::to_string).collect()
}

fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join(" ")
}

#[derive(Default)]
struct Output {
    tail: String,
    ready: bool,
}

impl Manager {
    pub fn new(store: Arc<Store>, sink: LogSink) -> Self {
        Self { store, state: Arc::default(), sink }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.state().running.contains_key(name)
    }

    pub fn running_names(&self) -> Vec<String> {
        self.state().running.keys().cloned().collect()
    }

    pub fn pid(&self, name: &str) -> Option<u32> {
        self.state().running.get(name).map(|r| r.pid)
    }

    fn stored_pid(&self, name: &str) -> Option<u32> {
        self.store.server(name)?.get("pid")?.as_u64().and_then(|p| u32::try_from(p).ok())
    }

    pub fn server_path(&self, name: &str) -> io::Result<PathBuf> {
        if !valid_name(name) {
            return Err(io::Error::other("Invalid server name"));
        }
        Ok(match self.store.server(name).and_then(|c| c.get("path").and_then(Value::as_str).map(PathBuf::from)) {
            Some(p) => p,
            None => self.store.servers_dir()?.join(name),
        })
    }

    /// Runs a change to a stopped server's files, keeping it stopped until the change is done.
    pub fn while_stopped(&self, name: &str, change: impl FnOnce() -> Value) -> Value {
        let busy = self.stored_pid(name).is_some_and(java_alive);
        {
            let mut state = self.state();
            if busy || state.running.contains_key(name) || state.starting.contains(name) {
                return failure("Stop the server first");
            }
            if state.copying.contains(name) {
                return failure("An automatic backup of this server is running. Try again in a moment.");
            }
            if !state.held.insert(name.to_string()) {
                return failure("Another change to this server is still running");
            }
        }
        // Released even if the change panics.
        let _release = Release(self, name);
        change()
    }

    /// Whether any server's files are in the middle of being changed.
    pub fn changing(&self) -> bool {
        !self.state().held.is_empty()
    }

    pub fn is_changing(&self, name: &str) -> bool {
        self.state().held.contains(name)
    }

    /// Like `while_stopped`, for changes that leave the server's own folder alone: it may be
    /// running, but no other change may be under way.
    pub fn one_change(&self, name: &str, change: impl FnOnce() -> Value) -> Value {
        if !self.state().held.insert(name.to_string()) {
            return failure("Another change to this server is still running");
        }
        let _release = Release(self, name);
        change()
    }

    /// Runs a backup copy unless the server's files are being changed; `false` means skipped.
    pub fn while_copying(&self, name: &str, copy: &mut dyn FnMut()) -> bool {
        {
            let mut state = self.state();
            if state.held.contains(name) || !state.copying.insert(name.to_string()) {
                return false;
            }
        }
        copy();
        self.state().copying.remove(name);
        true
    }

    pub fn start(&self, name: &str, ram_gb: Option<f64>) -> Value {
        {
            let mut state = self.state();
            if state.held.contains(name) {
                return failure("Wait for the change to this server's files to finish");
            }
            if !state.starting.insert(name.to_string()) {
                return failure("Server is already starting");
            }
        }
        let result = self.start_inner(name, ram_gb).unwrap_or_else(|error| {
            if self.store.server(name).is_some() && !self.is_running(name) && !self.stored_pid(name).is_some_and(java_alive) {
                let _ = self.store.patch_server(name, json!({ "status": "STOPPED", "pid": null, "lastStartError": error }));
            }
            failure(error)
        });
        self.state().starting.remove(name);
        result
    }

    fn start_inner(&self, name: &str, ram_gb: Option<f64>) -> Result<Value, String> {
        let text = |e: io::Error| e.to_string();
        let path = self.server_path(name).map_err(text)?;
        if !path.is_dir() {
            return Err("Server directory not found. Please create the server first.".into());
        }
        let cfg = Value::Object(self.store.server(name).unwrap_or_default());
        if self.is_running(name) || self.stored_pid(name).is_some_and(java_alive) {
            return Err("Server is already running".into());
        }
        let jar = cfg["jarFile"].as_str().map(String::from).or_else(|| {
            fs::read_dir(&path).ok()?.flatten().map(|f| f.file_name().to_string_lossy().into_owned())
                .find(|f| f.ends_with(".jar") && !f.to_lowercase().contains("fabric-installer"))
        });
        let jar = jar.map(|j| path.join(j)).filter(|j| j.is_file())
            .ok_or("Server jar not found. Please create the server first.")?;

        let kind = cfg["serverType"].as_str().unwrap_or("");
        let version = cfg["version"].as_str().unwrap_or("");
        let minimum = java::required_major(kind, version);
        let runtimes = java::installed(&self.store);
        let configured = java::configured(&self.store);
        let selected = java::choose(&runtimes, minimum, configured.as_deref()).ok_or_else(|| {
            let found: Vec<String> = runtimes.iter().map(|r| format!("Java {}", r.major)).collect();
            let found = if found.is_empty() { "no Java runtime".into() } else { found.join(", ") };
            let kind = if kind.is_empty() { "Minecraft" } else { kind };
            format!("{kind} {version} requires Java {} or newer. Found {found}. Open Settings, then Java, to download it.", minimum.max(8))
        })?;

        let ram = ram_gb.filter(|r| r.is_finite() && *r > 0.0)
            .or_else(|| cfg["ramGB"].as_f64().filter(|r| *r > 0.0)).unwrap_or(4.0);
        let ram_mb = (ram * 1024.0).round() as u64;
        let logs = path.join("logs");
        fs::create_dir_all(&logs).map_err(text)?;
        let log = Arc::new(Mutex::new(fs::File::create(logs.join("nodexity-startup.log")).map_err(text)?));
        let _ = writeln!(log.lock().unwrap(), "[Nodexity] Starting with Java {}", selected.version);

        let mut command = Command::new(&selected.path);
        command.arg(format!("-Xms{ram_mb}M")).arg(format!("-Xmx{ram_mb}M")).arg("-jar").arg(&jar).arg("nogui")
            .current_dir(jar.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // no console window
        }
        let mut child = command.spawn().map_err(text)?;
        let pid = child.id();
        let stdin = child.stdin.take().ok_or("no stdin")?;
        self.state().running.insert(name.to_string(), Running { pid, stdin });
        let saved = self.store.patch_server(name, json!({
            "status": "STARTING", "ramGB": number(ram), "pid": pid,
            "javaVersion": selected.version, "javaPath": selected.path, "lastStartError": null,
        }));
        if let Err(e) = saved {
            kill_tree(pid);
            let _ = child.wait();
            self.state().running.remove(name);
            return Err(e.to_string());
        }

        let output = Arc::new(Mutex::new(Output::default()));
        let readers = [
            child.stdout.take().map(|s| self.pump(name, "stdout", pid, s, output.clone(), log.clone())),
            child.stderr.take().map(|s| self.pump(name, "stderr", pid, s, output.clone(), log.clone())),
        ];
        let exit = Arc::new(Mutex::new(None::<String>));
        let (this, name_owned, exit_out) = (self.clone(), name.to_string(), exit.clone());
        thread::spawn(move || {
            let status = child.wait().ok();
            // Helpers started by Java can hold the pipes open, so do not wait on them for ever.
            let deadline = Instant::now() + Duration::from_secs(2);
            while readers.iter().flatten().any(|r| !r.is_finished()) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(20));
            }
            let (ready, tail) = {
                let o = output.lock().unwrap();
                (o.ready, o.tail.clone())
            };
            let code = status.and_then(|s| s.code());
            let message = (!ready || code != Some(0)).then(|| {
                let code = code.map(|c| format!(" (code {c})")).unwrap_or_default();
                let details = last_lines(&tail, 5);
                let details = if details.is_empty() { "See logs/nodexity-startup.log for details.".into() } else { details };
                format!("Server exited{code}. {details}")
            });
            if this.stored_pid(&name_owned) == Some(pid) {
                let _ = this.store.patch_server(&name_owned, json!({ "status": "STOPPED", "pid": null, "lastStartError": message }));
            }
            // Drop it from the running list only after the file is saved, so `stop` returns settled.
            let mut state = this.state();
            if state.running.get(&name_owned).is_some_and(|r| r.pid == pid) {
                state.running.remove(&name_owned);
                state.players.remove(&name_owned);
                state.names.remove(&name_owned);
                state.polled.remove(&name_owned);
            }
            drop(state);
            *exit_out.lock().unwrap() = Some(message.unwrap_or_else(|| "Server stopped before startup completed.".into()));
        });

        // Report success once the process has survived long enough to be believable.
        let until = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < until {
            if let Some(error) = exit.lock().unwrap().clone() {
                return Ok(failure(error));
            }
            thread::sleep(Duration::from_millis(30));
        }
        Ok(json!({ "success": true, "pid": pid }))
    }

    fn pump(
        &self,
        name: &str,
        stream: &'static str,
        pid: u32,
        mut source: impl Read + Send + 'static,
        output: Arc<Mutex<Output>>,
        log: Arc<Mutex<fs::File>>,
    ) -> thread::JoinHandle<()> {
        let (this, name) = (self.clone(), name.to_string());
        thread::spawn(move || {
            let mut buffer = [0u8; 8192];
            let mut pending: Vec<u8> = Vec::new();
            loop {
                let read = match source.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                pending.extend_from_slice(&buffer[..read]);
                // Hand on whole lines, so a character or a "Done (" is never cut in half.
                let end = match pending.iter().rposition(|b| *b == b'\n') {
                    Some(end) => end + 1,
                    None if pending.len() >= 16_000 => pending.len(),
                    None => continue,
                };
                let chunk = String::from_utf8_lossy(&pending[..end]).into_owned();
                pending.drain(..end);
                let shown = this.take_output(&name, stream, pid, &chunk, &output);
                let _ = log.lock().unwrap().write_all(shown.as_bytes());
            }
            if !pending.is_empty() {
                let chunk = String::from_utf8_lossy(&pending).into_owned();
                let shown = this.take_output(&name, stream, pid, &chunk, &output);
                let _ = log.lock().unwrap().write_all(shown.as_bytes());
            }
        })
    }

    /// Reads the player list out of a chunk and returns it without the answers the app itself
    /// asked for, which would otherwise fill the console every few seconds.
    fn take_players(&self, name: &str, chunk: &str) -> String {
        let mut state = self.state();
        let mut shown = String::with_capacity(chunk.len());
        for line in chunk.split_inclusive('\n') {
            let mut poll = state.polled.get(name).copied().unwrap_or_default();
            if let Some((left, since)) = poll.follow.take() {
                // Only lines that arrive with the answer, and only as many names as it counted.
                let found = follow_names(line).filter(|names| since.elapsed() < Duration::from_millis(300)
                    && (names.is_empty() == (left == 0)) && names.len() <= left as usize);
                if let Some(names) = found {
                    let left = left - names.len() as u32;
                    poll.follow = (left > 0).then_some((left, since));
                    state.names.entry(name.to_string()).or_default().extend(names);
                    state.polled.insert(name.to_string(), poll);
                    continue;
                }
                state.polled.insert(name.to_string(), poll);
            }
            if poll.owed > 0 && is_list_echo(line) {
                // A plugin (EssentialsX) logging the app's own `list`: it arrives before the answer.
                continue;
            }
            let Some(count) = parse_player_count(line) else {
                shown.push_str(line);
                continue;
            };
            let names = line.split_once("players online").map_or_else(Vec::new, |(_, rest)| split_names(rest.trim_start_matches([':', '.']).trim()));
            let more = count.0 > 0 && names.is_empty();
            state.players.insert(name.to_string(), count);
            state.names.insert(name.to_string(), names);
            if poll.owed > 0 {
                // 1.12 follows even an empty list with an empty line.
                let old = line.contains('/') && line.trim_end().ends_with("players online:");
                let follow = (more || (count.0 == 0 && old)).then(|| (count.0, Instant::now()));
                state.polled.insert(name.to_string(), Poll { owed: poll.owed - 1, follow });
            } else {
                shown.push_str(line);
            }
        }
        shown
    }

    fn take_output(&self, name: &str, stream: &str, pid: u32, chunk: &str, output: &Mutex<Output>) -> String {
        let became_ready = {
            let mut o = output.lock().unwrap();
            o.tail.push_str(chunk);
            let mut cut = o.tail.len().saturating_sub(16_000);
            while !o.tail.is_char_boundary(cut) {
                cut += 1;
            }
            o.tail.drain(..cut);
            let ready = !o.ready && chunk.contains("Done (");
            o.ready |= ready;
            ready
        };
        let shown = self.take_players(name, chunk);
        if became_ready && self.pid(name) == Some(pid) {
            let _ = self.store.patch_server(name, json!({ "status": "RUNNING", "lastStartError": null }));
        }
        if !shown.is_empty() {
            (self.sink)(name, stream, &shown);
        }
        shown
    }

    pub fn send_command(&self, name: &str, command: &str) -> Value {
        let mut state = self.state();
        let Some(running) = state.running.get_mut(name) else {
            return failure("Server is not running");
        };
        match writeln!(running.stdin, "{}", command.trim_end()).and_then(|()| running.stdin.flush()) {
            Ok(()) => json!({ "success": true }),
            Err(e) => failure(e.to_string()),
        }
    }

    fn wait_gone(&self, name: &str, pid: u32, limit: Duration) -> bool {
        let until = Instant::now() + limit;
        while self.pid(name) == Some(pid) {
            if Instant::now() > until {
                return false;
            }
            thread::sleep(Duration::from_millis(50));
        }
        true
    }

    /// `patience` is how long to wait after `stop` before killing; `None` kills at once.
    fn end(&self, name: &str, patience: Option<Duration>) -> Value {
        match self.pid(name) {
            Some(pid) => {
                if patience.is_some() {
                    let _ = self.send_command(name, "stop");
                }
                if !patience.is_some_and(|limit| self.wait_gone(name, pid, limit)) {
                    kill_tree(pid);
                    self.wait_gone(name, pid, Duration::from_secs(5));
                }
                self.state().running.remove(name);
            }
            // Left over from an earlier run of the app.
            None => {
                if let Some(pid) = self.stored_pid(name).filter(|p| java_alive(*p)) {
                    let stopped = patience.is_some_and(|limit| {
                        if !ask_to_stop(pid) {
                            return false;
                        }
                        let until = Instant::now() + limit;
                        while java_alive(pid) && Instant::now() < until {
                            thread::sleep(Duration::from_millis(200));
                        }
                        !java_alive(pid)
                    });
                    if !stopped {
                        kill_tree(pid);
                        thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        }
        self.state().players.remove(name);
        if self.store.server(name).is_some() {
            if let Err(e) = self.store.patch_server(name, json!({ "status": "STOPPED", "pid": null })) {
                return failure(e.to_string());
            }
        }
        json!({ "success": true })
    }

    pub fn stop(&self, name: &str) -> Value {
        self.end(name, Some(Duration::from_secs(10)))
    }

    /// For quitting and updating, where killing a world that is still saving would damage it.
    pub fn stop_for_exit(&self, name: &str) -> Value {
        self.end(name, Some(Duration::from_secs(90)))
    }

    pub fn kill(&self, name: &str) -> Value {
        self.end(name, None)
    }

    pub fn restart(&self, name: &str, ram_gb: Option<f64>) -> Value {
        let stopped = self.stop(name);
        if stopped["success"] != true {
            return stopped;
        }
        thread::sleep(Duration::from_secs(1));
        self.start(name, ram_gb)
    }

    pub fn delete(&self, name: &str) -> Value {
        let path = match self.store.servers_dir() {
            Ok(dir) if valid_name(name) => dir.join(name),
            _ => return failure("Invalid server name"),
        };
        {
            let mut state = self.state();
            if state.copying.contains(name) {
                return failure("An automatic backup of this server is running. Try again in a moment.");
            }
            // Held until the delete is over, so no change can begin underneath it.
            if !state.held.insert(name.to_string()) {
                return failure("Wait for the change to this server's files to finish");
            }
        }
        let _release = Release(self, name);
        if self.is_running(name) || self.stored_pid(name).is_some_and(java_alive) {
            self.kill(name);
        }
        if path.exists() {
            if let Err(e) = fs::remove_dir_all(&path) {
                return failure(e.to_string());
            }
        }
        match self.store.update(|c| c.shift_remove(name)) {
            Ok(_) => json!({ "success": true }),
            Err(e) => failure(e.to_string()),
        }
    }

    pub fn logs(&self, name: &str, max_lines: Option<usize>) -> Value {
        let logs = match self.server_path(name) {
            Ok(p) => p.join("logs"),
            Err(e) => return failure(e.to_string()),
        };
        let bytes = fs::read(logs.join("nodexity-startup.log")).or_else(|_| fs::read(logs.join("latest.log")));
        let content = String::from_utf8_lossy(&bytes.unwrap_or_default()).into_owned();
        let lines: Vec<&str> = content.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty()).collect();
        json!({ "success": true, "lines": lines[lines.len().saturating_sub(max_lines.unwrap_or(1000))..] })
    }

    pub fn player_count(&self, name: &str) -> Value {
        let Ok(path) = self.server_path(name) else { return failure("Invalid server name") };
        let max = fs::read_to_string(path.join("server.properties")).ok()
            .and_then(|p| p.lines().find_map(|l| l.strip_prefix("max-players=")?.trim().parse().ok()))
            .unwrap_or(20u32);
        // Proxies have no `list` command, so asking would only print an error each time.
        let proxy = self.store.server(name).is_some_and(|c| c.get("serverType").and_then(Value::as_str)
            .is_some_and(|t| ["velocity", "waterfall", "bungeecord"].contains(&t)));
        // Asked before the server is ready, the answers would all arrive at once later.
        let ready = self.store.server(name).is_some_and(|c| c.get("status").and_then(Value::as_str) == Some("RUNNING"));
        if proxy || !ready || !self.is_running(name) {
            return json!({ "success": true, "online": 0, "max": max });
        }
        {
            // Capped, so a server that words its answer differently cannot hide many later ones.
            let mut state = self.state();
            let poll = state.polled.entry(name.to_string()).or_default();
            poll.owed = (poll.owed + 1).min(2);
        }
        let _ = self.send_command(name, "list");
        thread::sleep(Duration::from_millis(1200));
        let state = self.state();
        let (online, max) = state.players.get(name).copied().unwrap_or((0, max));
        let names = state.names.get(name).cloned().unwrap_or_default();
        json!({ "success": true, "online": online, "max": max, "names": names })
    }

    pub fn find_available_port(&self, start: Option<u32>) -> Option<u16> {
        let start = start.filter(|p| (1..=65535).contains(p)).unwrap_or(25565);
        let used: HashSet<u64> = self.store.load().ok()?.values().filter_map(|c| c["port"].as_u64()).collect();
        (start..start + 50)
            .filter_map(|p| u16::try_from(p).ok())
            .find(|p| !used.contains(&u64::from(*p)) && TcpListener::bind(("0.0.0.0", *p)).is_ok())
    }
}

/// Whole numbers stay whole in `servers.json`, as JavaScript wrote them.
pub fn number(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_echo_of_its_own_list() {
        assert!(is_list_echo("[19:54:01 INFO]: [Essentials] CONSOLE issued server command: /list"));
        assert!(is_list_echo("[19:54:01 INFO]: [Essentials] CONSOLE issued server command: /LIST\n"));
        assert!(!is_list_echo("[19:54:01 INFO]: [Essentials] CONSOLE issued server command: /list all"));
        assert!(!is_list_echo("[19:54:01 INFO]: [Essentials] CONSOLE issued server command: /stop"));
        assert!(!is_list_echo("[19:54:01 INFO]: There are 0 of a max of 20 players online:"));
    }

    #[test]
    fn reads_player_counts() {
        assert_eq!(parse_player_count("[12:00:00 INFO]: There are 2 of a max of 20 players online: a, b"), Some((2, 20)));
        assert_eq!(parse_player_count("§a3/40 players online"), Some((3, 40)));
        assert_eq!(parse_player_count("[12:00:00 INFO]: Done"), None);
        assert_eq!(parse_player_count("[12:00:00 INFO]: There are 0 out of maximum 20 players online."), Some((0, 20)));
        assert_eq!(split_names(" Alex, .Sam_2"), ["Alex", ".Sam_2"]);
        assert!(split_names("<Alex> hi").is_empty());
        assert_eq!(follow_names("[12:00:00 INFO]: default: Alex, [AFK] ~Sam").unwrap(), ["Alex", "Sam"]);
        assert_eq!(follow_names("[12:00:00 INFO]: Alex lost connection: Disconnected"), None);
        assert_eq!(parse_player_count("There are 1/1 out of maximum 20 players online."), Some((1, 20)));
    }

    #[test]
    fn refuses_names_that_leave_the_folder() {
        for bad in ["", "..", "a/b", "a\\b", "C:", "_appSettings"] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(valid_name("My Server"));
    }
}
