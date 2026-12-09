//! Building the server's launch line, with checks so a bad value cannot break it.
use crate::game::Game;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub game: Game,
    pub map: String,
    pub session_name: String,
    pub server_password: String,
    pub admin_password: String,
    pub port: u16,
    pub query_port: u16,
    pub rcon_port: u16,
    pub rcon_enabled: bool,
    pub max_players: u32,
    /// Workshop (ASE) or CurseForge (ASA) mod ids, in load order.
    pub mods: Vec<String>,
    pub cluster_id: Option<String>,
    pub cluster_dir: Option<String>,
    pub battleye: bool,
    /// Extra switches such as `-NoTransferFromFiltering`, each checked by `check_extra`.
    pub extra: Vec<String>,
}

impl Launch {
    pub fn new(game: Game) -> Launch {
        Launch {
            game, map: game.default_map().into(), session_name: "My ARK".into(), server_password: String::new(),
            admin_password: String::new(), port: 7777, query_port: 27015, rcon_port: 27020, rcon_enabled: true,
            max_players: 20, mods: vec![], cluster_id: None, cluster_dir: None, battleye: false, extra: vec![],
        }
    }

    /// Everything that would make the server refuse to start, in plain words.
    pub fn validate(&self) -> Result<(), String> {
        let name = self.session_name.trim();
        if name.is_empty() { return Err("The server needs a name players can see.".into()); }
        if name.chars().count() > 60 { return Err("The server name is too long (60 letters at most).".into()); }
        if name.contains(['?', '"', '\n', '\r']) { return Err("The server name cannot contain ? or \" (ARK reads them as part of the launch line).".into()); }
        for (label, pw) in [("server password", &self.server_password), ("admin password", &self.admin_password)] {
            if pw.contains(|c: char| c.is_whitespace() || c == '?' || c == '"') {
                return Err(format!("The {label} cannot contain spaces, ? or \"."));
            }
        }
        if self.admin_password.is_empty() && self.rcon_enabled { return Err("Remote console needs an admin password.".into()); }
        if self.map.is_empty() || !self.map.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err("Pick a map from the list.".into());
        }
        if !(1..=255).contains(&self.max_players) { return Err("Players must be between 1 and 255.".into()); }
        let ports = [self.port, self.port.saturating_add(1), self.query_port, self.rcon_port];
        if self.port == 0 || self.query_port == 0 || self.rcon_port == 0 || self.port == u16::MAX { return Err("Ports must be between 1 and 65534.".into()); }
        if self.port == self.query_port || self.port == self.rcon_port || self.query_port == self.rcon_port
            || ports[1] == self.query_port || ports[1] == self.rcon_port {
            return Err("The game, query and remote console ports must all be different (the game also uses the port after it).".into());
        }
        for m in &self.mods {
            if m.is_empty() || !m.chars().all(|c| c.is_ascii_digit()) { return Err(format!("Mod id \"{m}\" is not a number.")); }
        }
        if let Some(id) = &self.cluster_id {
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                return Err("The cluster name can only use letters, numbers, - and _.".into());
            }
        }
        for e in &self.extra { check_extra(e)?; }
        Ok(())
    }

    /// The `Map?listen?Key=Value...` argument.
    fn map_arg(&self) -> String {
        let mut s = format!("{}?listen?SessionName={}?Port={}?QueryPort={}", self.map, self.session_name.trim(), self.port, self.query_port);
        if self.rcon_enabled { s.push_str(&format!("?RCONEnabled=True?RCONPort={}", self.rcon_port)); }
        if !self.admin_password.is_empty() { s.push_str(&format!("?ServerAdminPassword={}", self.admin_password)); }
        if !self.server_password.is_empty() { s.push_str(&format!("?ServerPassword={}", self.server_password)); }
        // Survival Ascended takes the player limit as a switch (-WinLiveMaxPlayers), not in the map argument.
        if self.game == Game::Ase { s.push_str(&format!("?MaxPlayers={}", self.max_players)); }
        s
    }

    fn flags(&self, quote_path: bool) -> Vec<String> {
        let mut f = vec!["-server".to_string(), "-log".into()];
        if self.game == Game::Ase { f.push("-automanagedmods".into()); }
        if !self.battleye { f.push("-NoBattlEye".into()); }
        if self.game == Game::Asa { f.push(format!("-WinLiveMaxPlayers={}", self.max_players)); }
        if !self.mods.is_empty() && self.game == Game::Asa { f.push(format!("-mods={}", self.mods.join(","))); }
        if let Some(id) = &self.cluster_id {
            f.push(format!("-clusterid={id}"));
            if let Some(dir) = &self.cluster_dir {
                f.push(if quote_path { format!("-ClusterDirOverride=\"{dir}\"") } else { format!("-ClusterDirOverride={dir}") });
            }
        }
        f.extend(self.extra.iter().cloned());
        f
    }

    /// Separate arguments for `Command::args` (no quoting needed).
    pub fn args(&self) -> Vec<String> {
        let mut a = vec![self.map_arg()];
        a.extend(self.flags(false));
        a
    }

    /// The whole line as ARK's own batch files write it: the first part quoted as one piece.
    /// Windows needs this exact form, so the program passes it through untouched.
    pub fn command_line(&self) -> String {
        let mut s = format!("\"{}\"", self.map_arg());
        for f in self.flags(true) { s.push(' '); s.push_str(&f); }
        s
    }

    /// The same line with passwords hidden, for showing on screen.
    pub fn display_line(&self) -> String {
        let mut shown = self.clone();
        for pw in [&mut shown.admin_password, &mut shown.server_password] {
            if !pw.is_empty() { *pw = "********".into(); }
        }
        shown.command_line()
    }
}

/// One extra switch: starts with `-`, no spaces or quotes, only safe characters.
pub fn check_extra(flag: &str) -> Result<(), String> {
    let ok = flag.len() > 1 && flag.starts_with('-')
        && flag.chars().all(|c| c.is_ascii_alphanumeric() || "-_=.,:+/\\".contains(c));
    if ok { Ok(()) } else { Err(format!("\"{flag}\" is not a valid launch switch. Use a form like -NoTransferFromFiltering or -Key=value, with no spaces.")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Launch {
        let mut l = Launch::new(Game::Ase);
        l.session_name = "Test Ark".into();
        l.admin_password = "adminpw".into();
        l.server_password = "joinpw".into();
        l
    }

    #[test]
    fn ase_line() {
        let l = base();
        assert_eq!(l.validate(), Ok(()));
        assert_eq!(l.command_line(),
            "\"TheIsland?listen?SessionName=Test Ark?Port=7777?QueryPort=27015?RCONEnabled=True?RCONPort=27020?ServerAdminPassword=adminpw?ServerPassword=joinpw?MaxPlayers=20\" -server -log -automanagedmods -NoBattlEye");
        assert_eq!(l.args().len(), 5);
        assert!(l.display_line().contains("ServerAdminPassword=********"));
        assert!(!l.display_line().contains("joinpw"));
    }

    #[test]
    fn asa_mods_and_cluster() {
        let mut l = base();
        l.game = Game::Asa;
        l.map = "TheIsland_WP".into();
        l.mods = vec!["931874".into(), "928548".into()];
        l.cluster_id = Some("home".into());
        l.cluster_dir = Some("C:\\a b\\clusters\\home".into());
        l.battleye = true;
        l.extra = vec!["-NoTransferFromFiltering".into()];
        assert_eq!(l.validate(), Ok(()));
        let line = l.command_line();
        assert!(line.contains(" -mods=931874,928548 "));
        assert!(line.contains(" -WinLiveMaxPlayers=20") && !line.contains("?MaxPlayers"));
        assert!(line.contains(" -clusterid=home -ClusterDirOverride=\"C:\\a b\\clusters\\home\" -NoTransferFromFiltering"));
        assert!(!line.contains("automanagedmods") && !line.contains("NoBattlEye"));
        // Separate arguments carry the path without quotes.
        assert!(l.args().contains(&"-ClusterDirOverride=C:\\a b\\clusters\\home".to_string()));
    }

    #[test]
    fn rejects_bad_values() {
        let mut l = base();
        l.session_name = "bad?name".into();
        assert!(l.validate().unwrap_err().contains("name"));
        let mut l = base();
        l.admin_password = "has space".into();
        assert!(l.validate().unwrap_err().contains("admin password"));
        let mut l = base();
        l.query_port = 7778;
        assert!(l.validate().unwrap_err().contains("different"));
        let mut l = base();
        l.mods = vec!["12x".into()];
        assert!(l.validate().is_err());
        let mut l = base();
        l.extra = vec!["-ok".into(), "bad flag".into()];
        assert!(l.validate().is_err());
        assert!(check_extra("-a=b,c").is_ok() && check_extra("-a b").is_err() && check_extra("x").is_err() && check_extra("-\"q\"").is_err());
    }
}
