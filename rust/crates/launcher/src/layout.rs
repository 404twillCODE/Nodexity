//! Where the launcher keeps things, all under `<data folder>/launcher/`.
//!
//! `mc/` has the same shape as a `.minecraft` folder (`versions`, `libraries`, `assets`), shared by
//! every instance, which is also what the Forge and NeoForge installers expect to be pointed at.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Dirs {
    pub root: PathBuf,
}

impl Dirs {
    pub fn new(data_dir: &Path) -> Self {
        Self { root: data_dir.join("launcher") }
    }
    pub fn mc(&self) -> PathBuf {
        self.root.join("mc")
    }
    pub fn versions(&self) -> PathBuf {
        self.mc().join("versions")
    }
    pub fn libraries(&self) -> PathBuf {
        self.mc().join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.mc().join("assets")
    }
    pub fn natives(&self, version: &str) -> PathBuf {
        self.root.join("natives").join(safe_name(version))
    }
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.versions().join(id).join(format!("{id}.json"))
    }
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.versions().join(id).join(format!("{id}.jar"))
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn instance(&self, id: &str) -> PathBuf {
        self.instances().join(id)
    }
    pub fn game_dir(&self, id: &str) -> PathBuf {
        self.instance(id).join("game")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.enc")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
}

/// A name that is safe as one folder or file name on every system. Never empty.
pub fn safe_name(text: &str) -> String {
    let cleaned: String = text.chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') { c } else { '-' })
        .collect();
    let cleaned = cleaned.trim_matches(|c: char| c == '.' || c == ' ' || c == '-').to_string();
    let cleaned: String = cleaned.chars().take(60).collect();
    if cleaned.is_empty() { "unnamed".into() } else { cleaned }
}

/// A relative path from an untrusted source (a modpack, a web reply) that must stay inside a folder:
/// no `..`, no drive or root, no backslash tricks. Returns the cleaned path.
pub fn safe_relative(path: &str) -> Option<PathBuf> {
    let unified = path.replace('\\', "/");
    if unified.is_empty() || unified.starts_with('/') || unified.contains(':') || unified.contains('\0') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in unified.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            p => out.push(p),
        }
    }
    if out.as_os_str().is_empty() { None } else { Some(out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_paths_stay_inside() {
        assert_eq!(safe_name("My: World/1"), "My- World-1");
        assert_eq!(safe_name("..."), "unnamed");
        assert!(safe_relative("mods/a.jar").is_some());
        assert_eq!(safe_relative("./config//x.toml").unwrap(), PathBuf::from("config/x.toml"));
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:/x", "C:\\x", "..\\x", "", "a\\..\\..\\b"] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
    }
}
