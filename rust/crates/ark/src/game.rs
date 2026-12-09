//! The two games and what differs between them.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    /// ARK: Survival Evolved, Steam app 376030 (Windows and Linux dedicated server).
    Ase,
    /// ARK: Survival Ascended, Steam app 2430930 (Windows dedicated server only).
    Asa,
}

impl Game {
    pub fn parse(s: &str) -> Option<Game> {
        match s.to_ascii_lowercase().as_str() {
            "ase" => Some(Game::Ase),
            "asa" => Some(Game::Asa),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self { Game::Ase => "ase", Game::Asa => "asa" }
    }
    pub fn name(self) -> &'static str {
        match self { Game::Ase => "ARK: Survival Evolved", Game::Asa => "ARK: Survival Ascended" }
    }
    /// The dedicated server's Steam app id (not the game's).
    pub fn app_id(self) -> u32 {
        match self { Game::Ase => 376030, Game::Asa => 2430930 }
    }
    /// Disk the install needs, in GB, with room for saves and one update.
    pub fn disk_gb(self) -> u64 {
        match self { Game::Ase => 30, Game::Asa => 50 }
    }
    pub fn ram_gb(self) -> u64 {
        match self { Game::Ase => 8, Game::Asa => 16 }
    }
    /// Whether this game's dedicated server exists for this operating system.
    pub fn supported_here(self) -> bool {
        match self {
            Game::Ase => cfg!(any(windows, target_os = "linux")),
            Game::Asa => cfg!(windows),
        }
    }
    pub fn unsupported_reason(self) -> Option<&'static str> {
        if self.supported_here() { return None; }
        Some(match self {
            Game::Ase => "ARK: Survival Evolved has no dedicated server for this system. It runs on Windows and Linux.",
            Game::Asa => "ARK: Survival Ascended only has a Windows dedicated server. Use Windows, or run it yourself through Proton.",
        })
    }
    pub fn exe_relative(self) -> &'static str {
        match (self, cfg!(windows)) {
            (Game::Ase, true) => "ShooterGame/Binaries/Win64/ShooterGameServer.exe",
            (Game::Ase, false) => "ShooterGame/Binaries/Linux/ShooterGameServer",
            (Game::Asa, _) => "ShooterGame/Binaries/Win64/ArkAscendedServer.exe",
        }
    }
    /// Folder that holds GameUserSettings.ini and Game.ini.
    pub fn config_relative(self) -> &'static str {
        if cfg!(windows) || self == Game::Asa {
            "ShooterGame/Saved/Config/WindowsServer"
        } else {
            "ShooterGame/Saved/Config/LinuxServer"
        }
    }
    pub fn saves_relative(self) -> &'static str {
        "ShooterGame/Saved/SavedArks"
    }
    pub fn log_relative(self) -> &'static str {
        "ShooterGame/Saved/Logs/ShooterGame.log"
    }
    /// ASE takes mods from Steam Workshop; ASA takes them from CurseForge.
    pub fn mod_source(self) -> &'static str {
        match self { Game::Ase => "Steam Workshop", Game::Asa => "CurseForge" }
    }
    pub fn maps(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Game::Ase => &[
                ("TheIsland", "The Island"), ("TheCenter", "The Center"), ("Ragnarok", "Ragnarok"),
                ("ScorchedEarth_P", "Scorched Earth"), ("Aberration_P", "Aberration"), ("Extinction", "Extinction"),
                ("Valguero_P", "Valguero"), ("Genesis", "Genesis: Part 1"), ("CrystalIsles", "Crystal Isles"),
                ("Gen2", "Genesis: Part 2"), ("LostIsland", "Lost Island"), ("Fjordur", "Fjordur"),
            ],
            Game::Asa => &[
                ("TheIsland_WP", "The Island"), ("ScorchedEarth_WP", "Scorched Earth"), ("TheCenter_WP", "The Center"),
                ("Aberration_WP", "Aberration"), ("Extinction_WP", "Extinction"), ("Astraeos_WP", "Astraeos"),
                ("Ragnarok_WP", "Ragnarok"), ("Valguero_WP", "Valguero"), ("LostColony_WP", "Lost Colony"),
            ],
        }
    }
    pub fn default_map(self) -> &'static str {
        self.maps()[0].0
    }
}
