//! The list of servers on disk and where each one keeps its files.
use crate::game::Game;
use crate::launch::Launch;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    /// Where the server's files are (the folder SteamCMD installs into).
    pub dir: String,
    pub icon: String,
    pub color: String,
    pub created: String,
    #[serde(default)]
    pub installed: bool,
    #[serde(default = "default_keep")]
    pub backup_keep: usize,
    pub launch: Launch,
}

fn default_keep() -> usize { 10 }

impl Server {
    pub fn game(&self) -> Game { self.launch.game }
    pub fn dir(&self) -> PathBuf { PathBuf::from(&self.dir) }
    pub fn exe(&self) -> PathBuf { self.dir().join(self.game().exe_relative()) }
    pub fn config_dir(&self) -> PathBuf { self.dir().join(self.game().config_relative()) }
    pub fn saves_dir(&self) -> PathBuf { self.dir().join(self.game().saves_relative()) }
    pub fn log_file(&self) -> PathBuf { self.dir().join(self.game().log_relative()) }
}

/// Letters, numbers and dashes only, never empty, never one already used.
pub fn make_id(name: &str, taken: &[String]) -> String {
    let mut slug: String = name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while slug.contains("--") { slug = slug.replace("--", "-"); }
    let slug = slug.trim_matches('-');
    let base: String = if slug.is_empty() { "ark".into() } else { slug.chars().take(32).collect() };
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) { id = format!("{base}-{n}"); n += 1; }
    id
}

pub fn load(file: &Path) -> Vec<Server> {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(file: &Path, servers: &[Server]) -> Result<(), String> {
    if let Some(p) = file.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let text = serde_json::to_string_pretty(servers).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file).map_err(|e| e.to_string())
}

/// The next ports no other server here uses: game port steps by 2 (the game also takes the next).
pub fn free_ports(servers: &[Server]) -> (u16, u16, u16) {
    let used = |p: u16| servers.iter().any(|s| {
        let l = &s.launch;
        [l.port, l.port + 1, l.query_port, l.rcon_port].contains(&p)
    });
    let mut port = 7777u16;
    while used(port) || used(port + 1) { port += 2; }
    let mut query = 27015u16;
    while used(query) { query += 1; }
    let mut rcon = 27020u16;
    while used(rcon) || rcon == query { rcon += 1; }
    (port, query, rcon)
}

/// A server of another id that already uses one of these ports.
pub fn port_clash<'a>(servers: &'a [Server], me: &str, l: &Launch) -> Option<(&'a Server, u16)> {
    let mine = [l.port, l.port.saturating_add(1), l.query_port, l.rcon_port];
    servers.iter().filter(|s| s.id != me).find_map(|s| {
        let o = &s.launch;
        let theirs = [o.port, o.port.saturating_add(1), o.query_port, o.rcon_port];
        mine.iter().find(|p| theirs.contains(p)).map(|p| (s, *p))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(id: &str, port: u16) -> Server {
        let mut launch = Launch::new(Game::Ase);
        launch.port = port;
        launch.query_port = 27015 + (port - 7777) / 2;
        launch.rcon_port = 27020 + (port - 7777) / 2;
        Server { id: id.into(), name: id.into(), dir: "x".into(), icon: "rex".into(), color: "ember".into(), created: "now".into(), installed: false, backup_keep: 10, launch }
    }

    #[test]
    fn ids() {
        assert_eq!(make_id("My  ARK! Server", &[]), "my-ark-server");
        assert_eq!(make_id("???", &[]), "ark");
        assert_eq!(make_id("Island", &["island".into(), "island-2".into()]), "island-3");
    }

    #[test]
    fn ports_do_not_collide() {
        assert_eq!(free_ports(&[]), (7777, 27015, 27020));
        let one = server("a", 7777);
        assert_eq!(free_ports(&[one.clone()]), (7779, 27016, 27021));
        let mut l = Launch::new(Game::Ase);
        l.port = 7778; // clashes with the first server's raw port
        assert!(port_clash(&[one.clone()], "new", &l).is_some());
        l.port = 7779;
        l.query_port = 27016;
        l.rcon_port = 27021;
        assert!(port_clash(&[one.clone()], "new", &l).is_none());
        assert!(port_clash(&[one], "a", &l).is_none());
    }

    #[test]
    fn save_and_load() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("servers.json");
        assert!(load(&f).is_empty());
        save(&f, &[server("a", 7777)]).unwrap();
        assert_eq!(load(&f), vec![server("a", 7777)]);
    }
}
