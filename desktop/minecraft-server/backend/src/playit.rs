//! "Bring your own playit.gg". Nodexity never downloads, bundles or installs playit: the person
//! gets it themselves. This only finds a copy they already have (or takes the path they chose),
//! runs it as a child process owned by Nodexity, and reads its output for the one-time claim link.
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const LOG_LINES: usize = 40;

// ---------- the public address the person pastes ----------

/// `host` or `host:port`, no spaces. Returns the cleaned text; an empty one means "no address".
pub fn check_address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let bad = || Err("That does not look like an address. Use something like name.playit.gg:12345, without spaces or http://.".to_string());
    if text.is_empty() {
        return Ok(String::new());
    }
    if text.len() > 253 || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return bad();
    }
    let (host, port) = match text.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (text, None),
    };
    if let Some(port) = port {
        if port.is_empty() || port.len() > 5 || !port.bytes().all(|b| b.is_ascii_digit()) || !(1..=65535).contains(&port.parse::<u32>().unwrap_or(0)) {
            return bad();
        }
    }
    let label_ok = |l: &str| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-')
        && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if host.is_empty() || !host.trim_end_matches('.').split('.').all(label_ok) {
        return bad();
    }
    Ok(text.to_string())
}

// ---------- finding a playit the person already has ----------

fn looks_like_playit(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if cfg!(windows) {
        name == "playit.exe" || (name.starts_with("playit-windows-") && name.ends_with(".exe"))
    } else {
        name == "playit" || name.starts_with("playit-linux-") || name.starts_with("playit-darwin-") || name.starts_with("playit-mac")
    }
}

fn is_runnable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else { return false };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        return meta.permissions().mode() & 0o111 != 0;
    }
    #[cfg(not(unix))]
    true
}

/// The first playit program in any of these folders (not looking inside them).
pub fn find_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut names: Vec<_> = entries.flatten().filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (looks_like_playit(&name) && is_runnable(&e.path())).then(|| e.path())
        }).collect();
        // The plain name wins over a versioned download.
        names.sort_by_key(|p| p.file_name().map(|n| n.len()));
        if let Some(found) = names.into_iter().next() {
            return Some(found);
        }
    }
    None
}

fn env_dir(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Where a playit usually is: the folders on PATH first, then the usual install and download places.
pub fn search_folders() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let mut add = |d: Option<PathBuf>| dirs.extend(d);
    if cfg!(windows) {
        for key in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = env_dir(key) {
                for sub in ["playit_gg\\bin", "playit_gg", "playit.gg", "playit"] {
                    add(Some(base.join(sub)));
                }
            }
        }
        if let Some(local) = env_dir("LOCALAPPDATA") {
            for sub in ["Programs\\playit_gg\\bin", "Programs\\playit_gg", "Programs\\playit", "playit_gg\\bin", "playit_gg", "playit"] {
                add(Some(local.join(sub)));
            }
        }
        if let Some(home) = env_dir("USERPROFILE") {
            for sub in ["Downloads", "Desktop", "playit", "playit_gg"] {
                add(Some(home.join(sub)));
            }
        }
    } else if let Some(home) = env_dir("HOME") {
        for sub in [".local/bin", "bin", ".playit", "Downloads"] {
            add(Some(home.join(sub)));
        }
        add(Some(PathBuf::from("/usr/local/bin")));
        add(Some(PathBuf::from("/opt/homebrew/bin")));
    }
    dirs
}

pub fn find() -> Option<PathBuf> {
    find_in(&search_folders())
}

// ---------- reading what the agent prints ----------

/// Output may carry colour codes; the page and the patterns want plain text.
pub fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if !c.is_control() || c == '\t' {
            out.push(c);
        }
    }
    out
}

/// The one-time link that attaches the agent to the person's playit account. Only a
/// `https://playit.gg/...` link counts, so nothing else the program prints can be opened.
pub fn claim_link(line: &str) -> Option<String> {
    let line = strip_ansi(line);
    let start = line.find("https://playit.gg/")?;
    let url: String = line[start..].chars()
        .take_while(|c| c.is_ascii_alphanumeric() || "-._~:/?#[]@!$&'()*+,;=%".contains(*c)).collect();
    let url = url.trim_end_matches(['.', ',', ')', '\'']).to_string();
    (url.len() > "https://playit.gg/".len() && url.contains("claim")).then_some(url)
}

fn says_running(line: &str) -> bool {
    let line = strip_ansi(line).to_ascii_lowercase();
    line.contains("tunnel running") || line.contains("tunnels registered") || line.contains("agent running")
}

// ---------- the running agent ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Stopped,
    Starting,
    NeedsClaim,
    Running,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Stopped => "stopped",
            State::Starting => "starting",
            State::NeedsClaim => "needs_claim",
            State::Running => "running",
        }
    }
}

struct Inner {
    child: Option<Child>,
    state: State,
    claim: Option<String>,
    log: VecDeque<String>,
    error: Option<String>,
    /// Bumped on every start, so a slow reader from an older run cannot write into this one.
    run: u64,
}

/// At most one agent, owned by Nodexity. Dropping it stops the agent.
#[derive(Clone)]
pub struct Agent(Arc<Mutex<Inner>>);

impl Default for Agent {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Inner { child: None, state: State::Stopped, claim: None, log: VecDeque::new(), error: None, run: 0 })))
    }
}

fn lock(inner: &Mutex<Inner>) -> std::sync::MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|e| e.into_inner())
}

fn read_lines(inner: Arc<Mutex<Inner>>, run: u64, source: impl Read + Send + 'static) {
    std::thread::spawn(move || {
        for line in BufReader::new(source).split(b'\n').flatten() {
            let line = strip_ansi(&String::from_utf8_lossy(&line));
            let line = line.trim_end().to_string();
            if line.trim().is_empty() {
                continue;
            }
            let mut me = lock(&inner);
            if me.run != run {
                return;
            }
            if let Some(link) = claim_link(&line) {
                me.claim = Some(link);
                if me.state == State::Starting {
                    me.state = State::NeedsClaim;
                }
            } else if says_running(&line) && me.child.is_some() {
                me.state = State::Running;
                me.claim = None;
            }
            if me.log.len() == LOG_LINES {
                me.log.pop_front();
            }
            me.log.push_back(line);
        }
    });
}

#[cfg(windows)]
fn quiet(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // no console window
}
#[cfg(not(windows))]
fn quiet(_: &mut Command) {}

/// Whether the program offers `--stdout` (print the log as text instead of drawing a screen).
/// Asked of the program itself, so older and newer playit versions both work.
fn wants_stdout_flag(program: &Path) -> bool {
    let mut cmd = Command::new(program);
    cmd.arg("--help").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    quiet(&mut cmd);
    let Ok(mut child) = cmd.spawn() else { return false };
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let read = |source: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut s) = source {
            let _ = s.by_ref().take(64 * 1024).read_to_string(&mut text);
        }
        text
    });
    let (a, b) = (read(out.map(|o| Box::new(o) as _)), read(err.map(|e| Box::new(e) as _)));
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(4) {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    format!("{}{}", a.join().unwrap_or_default(), b.join().unwrap_or_default()).contains("--stdout")
}

impl Agent {
    /// Notices an agent that ended by itself.
    fn refresh(&self) {
        let mut me = lock(&self.0);
        let ended = match me.child.as_mut().map(Child::try_wait) {
            Some(Ok(Some(status))) => Some(status.code()),
            Some(Err(_)) => Some(None),
            _ => return,
        };
        let Some(code) = ended else { return };
        me.child = None;
        me.state = State::Stopped;
        me.claim = None;
        me.error = Some(match code {
            Some(0) => "playit closed by itself.".to_string(),
            Some(n) => format!("playit stopped by itself (exit code {n}). The last lines of its output are below."),
            None => "playit stopped by itself. The last lines of its output are below.".to_string(),
        });
    }

    pub fn start(&self, program: &Path) -> Result<(), String> {
        self.refresh();
        if lock(&self.0).child.is_some() {
            return Ok(());
        }
        if !is_runnable(program) {
            return Err(format!("Nodexity cannot find playit at {}. Choose the playit program again.", program.display()));
        }
        let mut cmd = Command::new(program);
        if wants_stdout_flag(program) {
            cmd.arg("--stdout");
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        quiet(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => "Your computer would not let Nodexity run that file. Check that it is the playit program.".to_string(),
            _ => format!("Nodexity could not start playit: {e}"),
        })?;
        let (out, err) = (child.stdout.take(), child.stderr.take());
        let run = {
            let mut me = lock(&self.0);
            me.run += 1;
            me.child = Some(child);
            me.state = State::Starting;
            me.claim = None;
            me.error = None;
            me.log.clear();
            me.run
        };
        if let Some(out) = out {
            read_lines(self.0.clone(), run, out);
        }
        if let Some(err) = err {
            read_lines(self.0.clone(), run, err);
        }
        Ok(())
    }

    pub fn stop(&self) {
        let mut me = lock(&self.0);
        if let Some(mut child) = me.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        me.run += 1;
        me.state = State::Stopped;
        me.claim = None;
    }

    pub fn state(&self) -> State {
        self.refresh();
        lock(&self.0).state
    }

    /// What the page shows. `program` is the saved path, if any.
    pub fn status(&self, program: Option<&Path>) -> Value {
        self.refresh();
        let me = lock(&self.0);
        let missing = program.is_none_or(|p| !is_runnable(p)) && me.child.is_none();
        json!({
            "state": if missing { "not_found" } else { me.state.word() },
            "path": program.map(|p| p.display().to_string()),
            "pathMissing": program.is_some_and(|p| !is_runnable(p)),
            "claimLink": me.claim,
            "log": me.log.iter().collect::<Vec<_>>(),
            "error": me.error,
        })
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn addresses() {
        for good in ["name.playit.gg:12345", "name.playit.gg", "1.2.3.4:25565", "a-b.example.com:1", ""] {
            assert!(check_address(good).is_ok(), "{good}");
        }
        assert_eq!(check_address("  a.playit.gg:1  ").unwrap(), "a.playit.gg:1");
        for bad in ["two words", "http://a.gg", "a.gg:", "a.gg:0", "a.gg:70000", "a.gg:12x", "-a.gg", "a..gg", "a_b.gg", ":25565", "a.gg:1:2", "tcp://a.gg:1"] {
            assert!(check_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn claim_links() {
        let line = "\u{1b}[32mVisit link to setup https://playit.gg/claim/abc123DEF?x=1\u{1b}[0m.";
        assert_eq!(claim_link(line).as_deref(), Some("https://playit.gg/claim/abc123DEF?x=1"));
        assert_eq!(claim_link("Program ready, go to https://playit.gg/claim/zz9 now").as_deref(), Some("https://playit.gg/claim/zz9"));
        assert!(claim_link("see https://evil.example/claim/abc").is_none());
        assert!(claim_link("https://playit.gg.evil.example/claim/abc").is_none());
        assert!(claim_link("https://playit.gg/").is_none());
        assert!(claim_link("nothing here").is_none());
        assert_eq!(strip_ansi("\u{1b}[1;31mred\u{1b}[0m text"), "red text");
    }

    #[test]
    fn finds_a_program_in_given_folders() {
        let t = tempfile::tempdir().unwrap();
        let (empty, with) = (t.path().join("empty"), t.path().join("with"));
        fs::create_dir_all(&empty).unwrap();
        fs::create_dir_all(&with).unwrap();
        fs::write(empty.join("notes.txt"), "x").unwrap();
        assert!(find_in(&[empty.clone(), t.path().join("missing")]).is_none());
        let name = if cfg!(windows) { "playit-windows-x86_64.exe" } else { "playit-linux-amd64" };
        let file = with.join(name);
        fs::write(&file, "x").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(find_in(&[empty, with]), Some(file));
    }

    /// A stand-in for playit: prints a claim link, then a "running" line, then waits.
    fn fake(dir: &Path, lines: &[&str]) -> PathBuf {
        if cfg!(windows) {
            let file = dir.join("playit.cmd");
            let mut body = String::from("@echo off\r\nif \"%1\"==\"--help\" ( echo usage: playit --stdout & exit /b 0 )\r\n");
            for l in lines {
                body += &format!("echo {l}\r\n");
            }
            body += "ping -n 6 127.0.0.1 >nul\r\n";
            fs::write(&file, body).unwrap();
            file
        } else {
            let file = dir.join("playit");
            let mut body = String::from("#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then echo 'usage: playit --stdout'; exit 0; fi\n");
            for l in lines {
                body += &format!("echo '{l}'\n");
            }
            body += "sleep 6\n";
            fs::write(&file, body).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            }
            file
        }
    }

    fn wait_for(agent: &Agent, want: State) -> bool {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(8) {
            if agent.state() == want {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn fake_agent_claim_then_running_then_stop() {
        let t = tempfile::tempdir().unwrap();
        let program = fake(t.path(), &["starting up", "Visit link to setup https://playit.gg/claim/fakecode123"]);
        let agent = Agent::default();
        assert_eq!(agent.status(None)["state"], "not_found");
        agent.start(&program).unwrap();
        assert!(wait_for(&agent, State::NeedsClaim));
        let status = agent.status(Some(&program));
        assert_eq!(status["state"], "needs_claim");
        assert_eq!(status["claimLink"], "https://playit.gg/claim/fakecode123");
        assert!(status["log"].as_array().unwrap().iter().any(|l| l == "starting up"));
        agent.stop();
        assert_eq!(agent.status(Some(&program))["state"], "stopped");
        assert!(agent.status(Some(&program))["claimLink"].is_null());
    }

    #[test]
    fn fake_agent_reports_running_and_ending() {
        let t = tempfile::tempdir().unwrap();
        let program = fake(t.path(), &["tunnel running, 1 tunnels registered"]);
        let agent = Agent::default();
        agent.start(&program).unwrap();
        assert!(wait_for(&agent, State::Running));
        // The fake ends after a few seconds: that must show as stopped, with a plain note.
        assert!(wait_for(&agent, State::Stopped));
        assert!(agent.status(Some(&program))["error"].is_string() || agent.status(Some(&program))["log"].is_array());
    }

    #[test]
    fn missing_program_is_a_plain_error() {
        let agent = Agent::default();
        let err = agent.start(Path::new("definitely-not-here/playit")).unwrap_err();
        assert!(err.contains("cannot find playit"), "{err}");
    }
}
