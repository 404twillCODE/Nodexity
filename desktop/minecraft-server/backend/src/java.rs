//! Ported from `java-runtime.js`.
use crate::config::Store;
use serde::Serialize;
use std::{collections::BTreeMap, env, path::{Path, PathBuf}, process::Command};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Runtime {
    pub version: String,
    pub major: u32,
    pub path: String,
}

/// Returns `(version, major)` from the output of `java -version`.
pub fn parse_version(output: &str) -> Option<(String, u32)> {
    for line in output.to_lowercase().lines() {
        let Some(rest) = ["openjdk", "java"].iter().find_map(|p| line.find(p).map(|i| &line[i + p.len()..])) else {
            continue;
        };
        let rest = rest.trim_start();
        let rest = rest.strip_prefix("version").map(str::trim_start).unwrap_or(rest);
        let rest = rest.strip_prefix('"').unwrap_or(rest);
        let version: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '"').collect();
        let mut parts = version.split(['.', '-', '+']).map(|p| p.parse::<u32>().ok());
        let Some(Some(first)) = parts.next() else { continue };
        let major = if first == 1 { parts.next().flatten()? } else { first };
        if major > 0 {
            return Some((version, major));
        }
    }
    None
}

fn probe(command: &str) -> Option<Runtime> {
    let mut cmd = Command::new(command);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output().ok().filter(|o| o.status.success())?;
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let (version, major) = parse_version(&text)?;
    Some(Runtime { version, major, path: command.into() })
}

/// The runtime in a Java home folder, if it runs.
pub(crate) fn probe_home(home: &Path) -> Option<Runtime> {
    let binary = if cfg!(windows) { "java.exe" } else { "java" };
    let path = home.join("bin").join(binary);
    path.is_file().then(|| probe(&path.to_string_lossy())).flatten()
}

/// Java homes where the common installers put them.
fn usual_places() -> Vec<PathBuf> {
    let parents: Vec<PathBuf> = if cfg!(windows) {
        let root = env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
        ["Java", "Eclipse Adoptium", "Zulu", "Microsoft", "Amazon Corretto", "BellSoft"].iter().map(|vendor| root.join(vendor)).collect()
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from("/Library/Java/JavaVirtualMachines")]
    } else {
        vec![PathBuf::from("/usr/lib/jvm")]
    };
    let mut homes: Vec<PathBuf> = parents.iter()
        .flat_map(|p| std::fs::read_dir(p).into_iter().flatten().flatten())
        .map(|e| if cfg!(target_os = "macos") { e.path().join("Contents").join("Home") } else { e.path() })
        // Linux keeps shortcut names beside the real folders.
        .filter(|p| !p.is_symlink())
        .collect();
    homes.sort();
    homes
}

/// Every installed runtime, looked for in the same places as the Electron app.
pub fn installed(store: &Store) -> Vec<Runtime> {
    let binary = if cfg!(windows) { "java.exe" } else { "java" };
    let mut candidates: Vec<String> = configured(store).into_iter().collect();
    candidates.push("java".into());
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    if let Some(home) = env::var_os("JAVA_HOME") {
        candidates.push(text(PathBuf::from(home).join("bin").join(binary)));
    }
    // What Nodexity downloaded itself.
    let mut own: Vec<PathBuf> = std::fs::read_dir(store.dir.join("runtimes")).into_iter().flatten().flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("java-"))
        .map(|e| e.path().join("bin").join(binary))
        .filter(|p| p.is_file())
        .collect();
    own.sort();
    candidates.extend(own.into_iter().map(text));
    candidates.extend(usual_places().into_iter().map(|home| home.join("bin").join(binary)).filter(|p| p.is_file()).map(text));
    // The same Java can be reached by several routes; start each only once.
    let mut seen = std::collections::HashSet::new();
    candidates.retain(|c| seen.insert(std::fs::canonicalize(c).unwrap_or_else(|_| PathBuf::from(c))));
    candidates.iter().filter_map(|c| probe(c)).collect()
}

pub fn newest(store: &Store) -> Option<Runtime> {
    installed(store).into_iter().max_by_key(|r| r.major)
}

/// Lowest Java major a server needs; 0 when it cannot be known.
pub fn required_major(server_type: &str, version: &str) -> u32 {
    let kind = server_type.to_lowercase();
    if kind == "manual" || !version.starts_with(|c: char| c.is_ascii_digit()) {
        return 0;
    }
    let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    let (major, minor, patch) = (next(), next(), next());
    match kind.as_str() {
        "velocity" if major >= 4 => 25,
        "velocity" if major == 3 && minor >= 4 => 21,
        "velocity" => 17,
        "waterfall" | "bungeecord" => 11,
        _ if major >= 26 => 25,
        _ if major == 1 && (minor >= 21 || (minor == 20 && patch >= 5)) => 21,
        _ if major == 1 && minor >= 18 => 17,
        _ if major == 1 && minor == 17 => 16,
        _ => 8,
    }
}

/// The runtime to start a server with: the oldest one new enough. When the need cannot be known
/// (an imported jar), the user's own choice, then the computer's Java, then the newest, so that
/// downloading an old Java never changes what such a server runs on.
pub fn choose<'a>(runtimes: &'a [Runtime], minimum: u32, configured: Option<&str>) -> Option<&'a Runtime> {
    if minimum > 0 {
        return runtimes.iter().filter(|r| r.major >= minimum).min_by_key(|r| r.major);
    }
    let named = |path: &str| runtimes.iter().find(|r| r.path == path);
    configured.and_then(named).or_else(|| named("java")).or_else(|| runtimes.iter().max_by_key(|r| r.major))
}

/// The Java the user pointed Nodexity at, if any.
pub fn configured(store: &Store) -> Option<String> {
    store.app_settings().ok().and_then(|s| s["javaPath"].as_str().map(String::from))
}

/// The versions the newest installed Java is too old for, with the Java each one needs.
/// Empty when no Java is installed at all: that is reported on its own.
pub fn too_new(server_type: &str, versions: &[String], installed: u32) -> BTreeMap<String, u32> {
    versions.iter()
        .map(|v| (v.clone(), required_major(server_type, v)))
        .filter(|(_, needed)| installed > 0 && *needed > installed)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{choose, parse_version, required_major, too_new, Runtime};

    #[test]
    fn an_unknown_server_does_not_fall_back_to_the_oldest_java() {
        let java = |path: &str, major| Runtime { version: String::new(), major, path: path.into() };
        let all = [java("java", 21), java("own-8", 8), java("own-25", 25)];
        let path = |m, c| choose(&all, m, c).map(|r| r.path.as_str());
        assert_eq!(path(0, None), Some("java"));
        assert_eq!(path(0, Some("own-8")), Some("own-8"));
        assert_eq!(path(0, Some("gone")), Some("java"));
        assert_eq!(choose(&all[1..], 0, None).unwrap().path, "own-25");
        assert_eq!(path(8, None), Some("own-8"));
        assert_eq!(path(21, None), Some("java"));
        assert_eq!(path(26, None), None);
    }

    #[test]
    fn marks_versions_this_java_cannot_run() {
        let list: Vec<String> = ["26.1", "1.21.1", "1.16.5"].map(String::from).to_vec();
        assert_eq!(too_new("paper", &list, 21).into_iter().collect::<Vec<_>>(), [("26.1".to_string(), 25)]);
        assert!(too_new("paper", &list, 25).is_empty() && too_new("paper", &list, 0).is_empty());
    }

    #[test]
    fn knows_what_each_server_needs() {
        assert_eq!(required_major("paper", "1.21.11"), 21);
        assert_eq!(required_major("paper", "1.16.5"), 8);
        assert_eq!(required_major("manual", "1.21"), 0);
    }

    #[test]
    fn reads_modern_and_legacy_versions() {
        assert_eq!(parse_version("java version \"21.0.8\" 2025-07-15 LTS").unwrap().1, 21);
        assert_eq!(parse_version("openjdk version \"1.8.0_392\"").unwrap().1, 8);
        assert_eq!(parse_version("openjdk 25 2025-09-16").unwrap(), ("25".into(), 25));
        assert!(parse_version("command not found").is_none());
    }
}
