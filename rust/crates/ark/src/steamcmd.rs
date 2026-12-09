//! SteamCMD: fetch it from Valve, run it anonymously, and turn its output into progress.
//!
//! ARK's dedicated servers are free tools that Valve allows anonymous download of. Nothing from
//! Valve is bundled with Nodexity: SteamCMD and the server files come straight from Valve's
//! servers onto the user's disk when they choose to install.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
pub const DOWNLOAD_URL: &str = "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip";
#[cfg(not(windows))]
pub const DOWNLOAD_URL: &str = "https://steamcdn-a.akamaihd.net/client/installer/steamcmd_linux.tar.gz";

pub fn exe_name() -> &'static str {
    if cfg!(windows) { "steamcmd.exe" } else { "steamcmd.sh" }
}

pub fn exe_path(root: &Path) -> PathBuf {
    root.join(exe_name())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    /// Plain words: "Downloading", "Checking files", ...
    pub phase: String,
    /// 0 to 100.
    pub percent: f32,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Progress(Progress),
    Success,
    Failure(String),
    Text(String),
}

fn phase_words(raw: &str) -> String {
    let r = raw.trim().to_ascii_lowercase();
    let words = if r.contains("download") { "Downloading" }
        else if r.contains("verif") { "Checking files" }
        else if r.contains("commit") { "Writing files" }
        else if r.contains("preallocat") { "Reserving disk space" }
        else if r.contains("reconfig") { "Preparing" }
        else { return raw.trim().to_string() };
    words.to_string()
}

/// One line of SteamCMD output. Lines that mean nothing return `Text`.
pub fn parse_line(line: &str) -> Event {
    let l = line.trim();
    // " Update state (0x61) downloading, progress: 45.12 (123456 / 456789)"
    if let Some(rest) = l.strip_prefix("Update state (") {
        if let Some((_, after)) = rest.split_once(") ") {
            if let Some((phase, tail)) = after.split_once(", progress:") {
                let tail = tail.trim();
                let (pct, sizes) = tail.split_once(' ').unwrap_or((tail, ""));
                let percent = pct.parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0);
                let (mut done, mut total) = (0, 0);
                if let Some(inner) = sizes.trim().strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                    if let Some((a, b)) = inner.split_once('/') {
                        done = a.trim().parse().unwrap_or(0);
                        total = b.trim().parse().unwrap_or(0);
                    }
                }
                return Event::Progress(Progress { phase: phase_words(phase), percent, done_bytes: done, total_bytes: total });
            }
        }
    }
    if l.starts_with("Success! App") && l.contains("fully installed") {
        return Event::Success;
    }
    let lower = l.to_ascii_lowercase();
    if lower.starts_with("error!") || lower.starts_with("error:") || lower.contains("failed to install app") {
        return Event::Failure(explain_error(l));
    }
    Event::Text(l.to_string())
}

fn explain_error(l: &str) -> String {
    let lower = l.to_ascii_lowercase();
    if lower.contains("0x202") || lower.contains("0x602") || lower.contains("disk write") || lower.contains("not enough disk") {
        "Steam says the disk is full or cannot be written to. Free space on that drive and try again.".into()
    } else if lower.contains("no subscription") {
        "Steam would not give out this server anonymously.".into()
    } else if lower.contains("timeout") || lower.contains("no connection") {
        "Steam could not be reached. Check the internet connection and try again.".into()
    } else {
        l.to_string()
    }
}

/// Checks the arguments for one install run. Pure, so it can be tested.
pub fn install_args(dir: &Path, app_id: u32) -> Vec<String> {
    vec![
        "+force_install_dir".into(), dir.to_string_lossy().into_owned(),
        "+login".into(), "anonymous".into(),
        "+app_update".into(), app_id.to_string(), "validate".into(),
        "+quit".into(),
    ]
}

/// Splits a stream on both `\n` and `\r`: SteamCMD redraws its progress line with `\r`.
pub struct LineSplitter {
    buf: Vec<u8>,
}

impl LineSplitter {
    pub fn new() -> Self { LineSplitter { buf: Vec::new() } }
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for &b in bytes {
            if b == b'\n' || b == b'\r' {
                if !self.buf.is_empty() {
                    out.push(String::from_utf8_lossy(&self.buf).into_owned());
                    self.buf.clear();
                }
            } else {
                self.buf.push(b);
            }
        }
        out
    }
    pub fn finish(&mut self) -> Option<String> {
        (!self.buf.is_empty()).then(|| { let s = String::from_utf8_lossy(&self.buf).into_owned(); self.buf.clear(); s })
    }
}

impl Default for LineSplitter { fn default() -> Self { Self::new() } }

fn command(exe: &Path, args: &[String]) -> Command {
    let mut c = Command::new(exe);
    if let Some(dir) = exe.parent() { c.current_dir(dir); }
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

/// Runs the program, sends each output line to `on_event`, and stops it when `cancel` is set.
/// Returns whether SteamCMD reported success.
pub fn run(exe: &Path, args: &[String], cancel: &AtomicBool, on_event: &mut dyn FnMut(Event)) -> Result<bool, String> {
    let mut child = command(exe, args).spawn().map_err(|e| format!("Could not start SteamCMD: {e}"))?;
    let child_id = child.id();
    let mut stdout = child.stdout.take().ok_or("no output")?;
    let mut stderr = child.stderr.take();
    // stderr is read on its own thread so a full pipe can never stall the program.
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let err_thread = stderr.take().map(|mut s| {
        let errors = errors.clone();
        std::thread::spawn(move || {
            let mut split = LineSplitter::new();
            let mut chunk = [0u8; 2048];
            while let Ok(n) = s.read(&mut chunk) {
                if n == 0 { break; }
                errors.lock().unwrap().extend(split.push(&chunk[..n]));
            }
        })
    });
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    let reader = std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = stdout.read(&mut chunk) {
            if n == 0 || tx.send(chunk[..n].to_vec()).is_err() { break; }
        }
    });
    let mut split = LineSplitter::new();
    let mut success = false;
    let mut failed = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            kill(&mut child, child_id);
            let _ = child.wait();
            let _ = reader.join();
            return Err("Cancelled.".into());
        }
        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(bytes) => {
                for line in split.push(&bytes) {
                    let ev = parse_line(&line);
                    match &ev { Event::Success => success = true, Event::Failure(_) => failed = true, _ => {} }
                    on_event(ev);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Some(line) = split.finish() { on_event(parse_line(&line)); }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = reader.join();
    if let Some(t) = err_thread { let _ = t.join(); }
    for line in errors.lock().unwrap().iter() { on_event(Event::Text(line.clone())); }
    // SteamCMD exits with 7 after updating itself on first run; only its own words count.
    let _ = status;
    Ok(success && !failed)
}

pub fn kill(child: &mut Child, id: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill").args(["/PID", &id.to_string(), "/T", "/F"]).creation_flags(0x0800_0000).output();
    }
    #[cfg(not(windows))]
    let _ = id;
    let _ = child.kill();
}

/// Downloads and unpacks SteamCMD into `root` if it is not there yet.
pub fn ensure_installed(root: &Path, on_text: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let exe = exe_path(root);
    if exe.exists() { return Ok(exe); }
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    on_text("Downloading SteamCMD from Valve");
    let mut response = ureq::get(DOWNLOAD_URL).call().map_err(|e| format!("Could not download SteamCMD: {e}"))?;
    let mut bytes = Vec::new();
    response.body_mut().as_reader().take(100 * 1024 * 1024).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    unpack(&bytes, root)?;
    if !exe.exists() { return Err("SteamCMD was downloaded but its program was not inside.".into()); }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["steamcmd.sh", "linux32/steamcmd"] {
            let p = root.join(name);
            if let Ok(m) = std::fs::metadata(&p) {
                let mut perm = m.permissions();
                perm.set_mode(0o755);
                let _ = std::fs::set_permissions(&p, perm);
            }
        }
    }
    Ok(exe)
}

pub fn unpack(bytes: &[u8], root: &Path) -> Result<(), String> {
    if bytes.starts_with(b"PK") {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
            let Some(rel) = f.enclosed_name() else { continue };
            let target = root.join(rel);
            if f.is_dir() { std::fs::create_dir_all(&target).map_err(|e| e.to_string())?; continue; }
            if let Some(p) = target.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
            let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut out).map_err(|e| e.to_string())?;
            out.flush().ok();
        }
        Ok(())
    } else {
        let gz = flate2::read::GzDecoder::new(bytes);
        tar::Archive::new(gz).unpack(root).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_lines() {
        let e = parse_line(" Update state (0x61) downloading, progress: 45.12 (1234567 / 2736000)");
        assert_eq!(e, Event::Progress(Progress { phase: "Downloading".into(), percent: 45.12, done_bytes: 1234567, total_bytes: 2736000 }));
        match parse_line("Update state (0x81) verifying update, progress: 99.50 (10 / 20)") {
            Event::Progress(p) => assert_eq!((p.phase.as_str(), p.percent), ("Checking files", 99.5)),
            other => panic!("{other:?}"),
        }
        match parse_line("Update state (0x3) reconfiguring, progress: 0.00 (0 / 0)") {
            Event::Progress(p) => assert_eq!(p.phase, "Preparing"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn parses_results_and_noise() {
        assert_eq!(parse_line("Success! App '376030' fully installed."), Event::Success);
        assert!(matches!(parse_line("Error! App '376030' state is 0x202 after update job."), Event::Failure(m) if m.contains("disk")));
        assert!(matches!(parse_line("ERROR! Failed to install app '1' (No subscription)"), Event::Failure(m) if m.contains("anonymously")));
        assert_eq!(parse_line("Logging in user 'anonymous' to Steam Public...OK"), Event::Text("Logging in user 'anonymous' to Steam Public...OK".into()));
    }

    #[test]
    fn splits_on_carriage_returns() {
        let mut s = LineSplitter::new();
        assert_eq!(s.push(b"one\rtw"), vec!["one"]);
        assert_eq!(s.push(b"o\r\nthree"), vec!["two"]);
        assert_eq!(s.finish(), Some("three".into()));
    }

    #[test]
    fn builds_install_args() {
        let a = install_args(Path::new("D:\\ark"), 376030);
        assert_eq!(a, ["+force_install_dir", "D:\\ark", "+login", "anonymous", "+app_update", "376030", "validate", "+quit"]);
    }

    /// A made-up steamcmd: prints SteamCMD-style lines and creates a file in the install folder.
    fn fake_steamcmd(dir: &Path, fail: bool) -> PathBuf {
        #[cfg(windows)]
        {
            let p = dir.join("fake.cmd");
            let body = if fail {
                "@echo off\r\necho Error! App '376030' state is 0x202 after update job.\r\n".to_string()
            } else {
                "@echo off\r\necho Logging in user 'anonymous' to Steam Public...OK\r\necho  Update state (0x61) downloading, progress: 10.00 (100 / 1000)\r\necho  Update state (0x61) downloading, progress: 100.00 (1000 / 1000)\r\nmkdir \"%~2\\ShooterGame\\Binaries\\Win64\"\r\necho x> \"%~2\\ShooterGame\\Binaries\\Win64\\ShooterGameServer.exe\"\r\necho Success! App '376030' fully installed.\r\n".to_string()
            };
            std::fs::write(&p, body).unwrap();
            p
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join("fake.sh");
            let body = if fail {
                "#!/bin/sh\necho \"Error! App '376030' state is 0x202 after update job.\"\n".to_string()
            } else {
                "#!/bin/sh\necho \"Logging in user 'anonymous' to Steam Public...OK\"\nprintf ' Update state (0x61) downloading, progress: 10.00 (100 / 1000)\\r'\nprintf ' Update state (0x61) downloading, progress: 100.00 (1000 / 1000)\\n'\nmkdir -p \"$2/ShooterGame/Binaries/Linux\"\necho x > \"$2/ShooterGame/Binaries/Linux/ShooterGameServer\"\necho \"Success! App '376030' fully installed.\"\n".to_string()
            };
            std::fs::write(&p, body).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        }
    }

    #[test]
    fn runs_a_fake_steamcmd() {
        let tmp = tempfile::tempdir().unwrap();
        let install = tmp.path().join("server");
        let exe = fake_steamcmd(tmp.path(), false);
        let mut events = Vec::new();
        let cancel = AtomicBool::new(false);
        let ok = run(&exe, &install_args(&install, 376030), &cancel, &mut |e| events.push(e)).unwrap();
        assert!(ok);
        assert!(events.iter().any(|e| matches!(e, Event::Progress(p) if p.percent == 100.0)));
        assert!(install.join("ShooterGame").exists());

        let exe = fake_steamcmd(tmp.path(), true);
        let mut events = Vec::new();
        assert!(!run(&exe, &install_args(&install, 376030), &cancel, &mut |e| events.push(e)).unwrap());
        assert!(events.iter().any(|e| matches!(e, Event::Failure(_))));
    }

    #[test]
    fn unpacks_a_zip() {
        let tmp = tempfile::tempdir().unwrap();
        let mut buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            w.start_file("steamcmd.exe", zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(b"MZ fake").unwrap();
            w.finish().unwrap();
        }
        unpack(&buf, tmp.path()).unwrap();
        assert_eq!(std::fs::read(tmp.path().join("steamcmd.exe")).unwrap(), b"MZ fake");
    }
}
