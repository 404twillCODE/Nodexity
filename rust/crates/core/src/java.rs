//! Ported from `java-runtime.js`.
use crate::config::Store;
use serde::Serialize;
use std::{env, path::PathBuf, process::Command};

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

/// Newest installed runtime, looked for in the same places as the Electron app.
pub fn newest(store: &Store) -> Option<Runtime> {
    let binary = if cfg!(windows) { "java.exe" } else { "java" };
    let configured = store.app_settings().ok().and_then(|s| s["javaPath"].as_str().map(String::from));
    let mut candidates: Vec<String> = configured.into_iter().collect();
    candidates.push("java".into());
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    if let Some(home) = env::var_os("JAVA_HOME") {
        candidates.push(text(PathBuf::from(home).join("bin").join(binary)));
    }
    for v in ["java-25", "java-21"] {
        candidates.push(text(store.dir.join("runtimes").join(v).join("bin").join(binary)));
    }
    candidates.dedup();
    candidates.iter().filter_map(|c| probe(c)).max_by_key(|r| r.major)
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn reads_modern_and_legacy_versions() {
        assert_eq!(parse_version("java version \"21.0.8\" 2025-07-15 LTS").unwrap().1, 21);
        assert_eq!(parse_version("openjdk version \"1.8.0_392\"").unwrap().1, 8);
        assert_eq!(parse_version("openjdk 25 2025-09-16").unwrap(), ("25".into(), 25));
        assert!(parse_version("command not found").is_none());
    }
}
