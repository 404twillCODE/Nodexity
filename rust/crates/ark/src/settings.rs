//! The settings people actually change, with defaults, limits and checks. Anything not listed
//! here is left alone in the file and can still be edited as text.
use crate::ini::Ini;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum File {
    GameUserSettings,
    Game,
}

impl File {
    pub fn file_name(self) -> &'static str {
        match self { File::GameUserSettings => "GameUserSettings.ini", File::Game => "Game.ini" }
    }
    pub fn parse(s: &str) -> Option<File> {
        match s.to_ascii_lowercase().as_str() {
            "gameusersettings" | "gameusersettings.ini" => Some(File::GameUserSettings),
            "game" | "game.ini" => Some(File::Game),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Float,
    Int,
    Bool,
    Text,
}

#[derive(Debug, Clone, Copy)]
pub struct Def {
    pub key: &'static str,
    pub file: File,
    pub section: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub default: &'static str,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub help: &'static str,
}

const GUS: File = File::GameUserSettings;
const GAME: File = File::Game;
const SS: &str = "ServerSettings";
const GM: &str = "/script/shootergame.shootergamemode";

#[allow(clippy::too_many_arguments)]
const fn d(file: File, section: &'static str, group: &'static str, key: &'static str, label: &'static str, kind: Kind, default: &'static str, min: Option<f64>, max: Option<f64>, help: &'static str) -> Def {
    Def { key, file, section, group, label, kind, default, min, max, help }
}
const MULT: (Option<f64>, Option<f64>) = (Some(0.0), Some(1000.0));

pub const DEFS: &[Def] = &[
    // Rates
    d(GUS, SS, "Rates", "XPMultiplier", "Experience", Kind::Float, "1.0", MULT.0, MULT.1, "How fast survivors and dinos level up."),
    d(GUS, SS, "Rates", "TamingSpeedMultiplier", "Taming speed", Kind::Float, "1.0", MULT.0, MULT.1, "Higher tames faster."),
    d(GUS, SS, "Rates", "HarvestAmountMultiplier", "Harvest amount", Kind::Float, "1.0", MULT.0, MULT.1, "How much each hit gathers."),
    d(GUS, SS, "Rates", "HarvestHealthMultiplier", "Resource health", Kind::Float, "1.0", MULT.0, MULT.1, "Trees and rocks last this much longer."),
    d(GUS, SS, "Rates", "ResourcesRespawnPeriodMultiplier", "Resource respawn time", Kind::Float, "1.0", Some(0.01), MULT.1, "Lower brings resources back faster."),
    d(GUS, SS, "Rates", "DayCycleSpeedScale", "Day speed", Kind::Float, "1.0", Some(0.01), Some(100.0), "How fast time passes."),
    d(GUS, SS, "Rates", "DayTimeSpeedScale", "Daytime speed", Kind::Float, "1.0", Some(0.01), Some(100.0), "Length of the day part."),
    d(GUS, SS, "Rates", "NightTimeSpeedScale", "Night speed", Kind::Float, "1.0", Some(0.01), Some(100.0), "Higher makes nights shorter."),
    // Survivors
    d(GUS, SS, "Survivors", "PlayerCharacterFoodDrainMultiplier", "Food drain", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast survivors get hungry."),
    d(GUS, SS, "Survivors", "PlayerCharacterWaterDrainMultiplier", "Water drain", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast survivors get thirsty."),
    d(GUS, SS, "Survivors", "PlayerCharacterStaminaDrainMultiplier", "Stamina drain", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast survivors tire."),
    d(GUS, SS, "Survivors", "PlayerCharacterHealthRecoveryMultiplier", "Health recovery", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast survivors heal."),
    d(GUS, SS, "Survivors", "PlayerDamageMultiplier", "Damage dealt", Kind::Float, "1.0", MULT.0, Some(100.0), "Survivor damage."),
    d(GUS, SS, "Survivors", "PlayerResistanceMultiplier", "Damage taken", Kind::Float, "1.0", MULT.0, Some(100.0), "Lower means survivors take less damage."),
    // Dinos
    d(GUS, SS, "Dinos", "DinoCharacterFoodDrainMultiplier", "Food drain", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast tames get hungry."),
    d(GUS, SS, "Dinos", "DinoCharacterStaminaDrainMultiplier", "Stamina drain", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast tames tire."),
    d(GUS, SS, "Dinos", "DinoCharacterHealthRecoveryMultiplier", "Health recovery", Kind::Float, "1.0", MULT.0, Some(100.0), "How fast tames heal."),
    d(GUS, SS, "Dinos", "DinoDamageMultiplier", "Damage dealt", Kind::Float, "1.0", MULT.0, Some(100.0), "Dino damage."),
    d(GUS, SS, "Dinos", "DinoResistanceMultiplier", "Damage taken", Kind::Float, "1.0", MULT.0, Some(100.0), "Lower means dinos take less damage."),
    d(GUS, SS, "Dinos", "MaxTamedDinos", "Tame limit", Kind::Int, "5000", Some(0.0), Some(100000.0), "Most tamed dinos on the whole server."),
    // Building
    d(GUS, SS, "Building", "StructureDamageMultiplier", "Structure damage", Kind::Float, "1.0", MULT.0, Some(100.0), "Damage dealt to structures."),
    d(GUS, SS, "Building", "StructureResistanceMultiplier", "Structure resistance", Kind::Float, "1.0", MULT.0, Some(100.0), "Lower makes structures tougher."),
    d(GUS, SS, "Building", "TheMaxStructuresInRange", "Structure limit nearby", Kind::Int, "10500", Some(100.0), Some(100000.0), "Most structures within range of each other."),
    d(GUS, SS, "Building", "DisableStructureDecayPVE", "No structure decay (PvE)", Kind::Bool, "False", None, None, "Structures never rot away on PvE."),
    d(GUS, SS, "Building", "AllowCaveBuildingPvE", "Build in caves (PvE)", Kind::Bool, "False", None, None, "Allow building inside caves on PvE."),
    // Rules
    d(GUS, SS, "Rules", "ServerPVE", "PvE", Kind::Bool, "False", None, None, "Players cannot hurt each other."),
    d(GUS, SS, "Rules", "ServerHardcore", "Hardcore", Kind::Bool, "False", None, None, "A death resets the survivor to level 1."),
    d(GUS, SS, "Rules", "ServerCrosshair", "Crosshair", Kind::Bool, "True", None, None, "Show the aiming dot."),
    d(GUS, SS, "Rules", "ServerForceNoHUD", "No HUD", Kind::Bool, "False", None, None, "Hide the on-screen display."),
    d(GUS, SS, "Rules", "AllowThirdPersonPlayer", "Third person", Kind::Bool, "True", None, None, "Allow the third-person camera."),
    d(GUS, SS, "Rules", "ShowMapPlayerLocation", "Show yourself on the map", Kind::Bool, "True", None, None, "Players see their own position on the map."),
    d(GUS, SS, "Rules", "AllowFlyerCarryPVE", "Flyers carry wild dinos (PvE)", Kind::Bool, "False", None, None, "Allow carrying wild dinos on PvE."),
    d(GUS, SS, "Rules", "AutoSavePeriodMinutes", "Autosave every (minutes)", Kind::Float, "15.0", Some(1.0), Some(1440.0), "How often the world is saved."),
    d(GUS, SS, "Rules", "KickIdlePlayersPeriod", "Kick idle after (seconds)", Kind::Float, "3600.0", Some(0.0), Some(86400.0), "0 never kicks."),
    d(GUS, SS, "Rules", "DifficultyOffset", "Difficulty", Kind::Float, "1.0", Some(0.0), Some(1.0), "0 to 1; higher spawns tougher wild dinos."),
    d(GUS, SS, "Rules", "OverrideOfficialDifficulty", "Max dino level (difficulty override)", Kind::Float, "5.0", Some(0.0), Some(30.0), "5 means level 150 wild dinos."),
    // Breeding
    d(GAME, GM, "Breeding", "MatingIntervalMultiplier", "Mating interval", Kind::Float, "1.0", MULT.0, Some(1000.0), "Lower means more often."),
    d(GAME, GM, "Breeding", "EggHatchSpeedMultiplier", "Egg hatch speed", Kind::Float, "1.0", MULT.0, Some(1000.0), "Higher hatches faster."),
    d(GAME, GM, "Breeding", "BabyMatureSpeedMultiplier", "Baby grow speed", Kind::Float, "1.0", MULT.0, Some(1000.0), "Higher grows faster."),
    d(GAME, GM, "Breeding", "BabyFoodConsumptionSpeedMultiplier", "Baby food use", Kind::Float, "1.0", MULT.0, Some(100.0), "Lower makes babies eat less."),
    d(GAME, GM, "Breeding", "BabyCuddleIntervalMultiplier", "Cuddle interval", Kind::Float, "1.0", MULT.0, Some(1000.0), "Lower means more cuddles."),
    d(GAME, GM, "Breeding", "BabyImprintAmountMultiplier", "Imprint amount", Kind::Float, "1.0", MULT.0, Some(1000.0), "How much each cuddle imprints."),
    d(GAME, GM, "Breeding", "LayEggIntervalMultiplier", "Egg laying interval", Kind::Float, "1.0", MULT.0, Some(1000.0), "Lower lays more often."),
    // World
    d(GAME, GM, "World", "CropGrowthSpeedMultiplier", "Crop growth", Kind::Float, "1.0", MULT.0, Some(1000.0), "Higher grows crops faster."),
    d(GAME, GM, "World", "GlobalSpoilingTimeMultiplier", "Spoil time", Kind::Float, "1.0", MULT.0, Some(1000.0), "Higher keeps food fresh longer."),
    d(GAME, GM, "World", "GlobalItemDecompositionTimeMultiplier", "Dropped item time", Kind::Float, "1.0", MULT.0, Some(1000.0), "How long dropped items last."),
    d(GAME, GM, "World", "GlobalCorpseDecompositionTimeMultiplier", "Corpse time", Kind::Float, "1.0", MULT.0, Some(1000.0), "How long corpses last."),
    d(GAME, GM, "World", "SupplyCrateLootQualityMultiplier", "Supply crate quality", Kind::Float, "1.0", MULT.0, Some(100.0), "Higher means better loot."),
    d(GAME, GM, "World", "FishingLootQualityMultiplier", "Fishing loot quality", Kind::Float, "1.0", MULT.0, Some(100.0), "Higher means better fishing loot."),
    d(GAME, GM, "World", "bAllowUnlimitedRespecs", "Unlimited respecs", Kind::Bool, "False", None, None, "Mindwipe tonic with no cooldown."),
    // Messages
    d(GUS, "MessageOfTheDay", "Messages", "Message", "Message of the day", Kind::Text, "", None, None, "Shown to players when they join."),
    d(GUS, "MessageOfTheDay", "Messages", "Duration", "Message time (seconds)", Kind::Int, "20", Some(1.0), Some(600.0), "How long it stays on screen."),
];

pub fn find(key: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.key.eq_ignore_ascii_case(key))
}

/// Checks a value against its definition and returns it in the form ARK writes.
pub fn normalize(def: &Def, value: &str) -> Result<String, String> {
    let v = value.trim();
    match def.kind {
        Kind::Text => {
            if v.contains(['\n', '\r']) { return Err(format!("{} must be one line.", def.label)); }
            Ok(v.to_string())
        }
        Kind::Bool => match v.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok("True".into()),
            "false" | "0" | "no" | "off" => Ok("False".into()),
            _ => Err(format!("{} must be on or off.", def.label)),
        },
        Kind::Int | Kind::Float => {
            let n: f64 = v.parse().map_err(|_| format!("{} must be a number.", def.label))?;
            if !n.is_finite() { return Err(format!("{} must be a number.", def.label)); }
            if def.kind == Kind::Int && n.fract() != 0.0 { return Err(format!("{} must be a whole number.", def.label)); }
            if let Some(min) = def.min { if n < min { return Err(format!("{} cannot be lower than {}.", def.label, fmt(min))); } }
            if let Some(max) = def.max { if n > max { return Err(format!("{} cannot be higher than {}.", def.label, fmt(max))); } }
            Ok(if def.kind == Kind::Int { format!("{}", n as i64) } else { fmt_float(n) })
        }
    }
}

fn fmt(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

/// ARK writes floats with a decimal point (`2.000000` is fine, `2.0` is tidier).
fn fmt_float(n: f64) -> String {
    let s = format!("{n}");
    if s.contains('.') { s } else { format!("{s}.0") }
}

/// The current value of a setting from the file, or its default.
pub fn current(def: &Def, ini: &Ini) -> (String, bool) {
    match ini.get(def.section, def.key) {
        Some(v) => (v.to_string(), true),
        None => (def.default.to_string(), false),
    }
}

/// Writes a checked value. A value equal to the default is removed from the file, so the file
/// stays short and the game's own default keeps applying.
pub fn apply(ini: &mut Ini, def: &Def, value: &str) -> Result<(), String> {
    let v = normalize(def, value)?;
    let is_default = def.kind != Kind::Text && normalize(def, def.default).as_deref() == Ok(v.as_str());
    if is_default || (def.kind == Kind::Text && v.is_empty()) {
        ini.remove(def.section, def.key);
    } else {
        ini.set(def.section, def.key, &v);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_defaults_are_valid() {
        for (i, d) in DEFS.iter().enumerate() {
            assert!(DEFS[i + 1..].iter().all(|o| !o.key.eq_ignore_ascii_case(d.key)), "{}", d.key);
            if d.kind != Kind::Text { assert!(normalize(d, d.default).is_ok(), "{}", d.key); }
        }
    }

    #[test]
    fn validation_messages() {
        let xp = find("xpmultiplier").unwrap();
        assert_eq!(normalize(xp, " 2 ").unwrap(), "2.0");
        assert_eq!(normalize(xp, "2.5").unwrap(), "2.5");
        assert!(normalize(xp, "-1").unwrap_err().contains("lower than 0"));
        assert!(normalize(xp, "abc").unwrap_err().contains("number"));
        assert!(normalize(xp, "NaN").is_err());
        let pve = find("ServerPVE").unwrap();
        assert_eq!(normalize(pve, "yes").unwrap(), "True");
        assert!(normalize(pve, "maybe").is_err());
        let max = find("MaxTamedDinos").unwrap();
        assert!(normalize(max, "1.5").unwrap_err().contains("whole"));
        assert_eq!(normalize(max, "300").unwrap(), "300");
        assert!(normalize(find("Message").unwrap(), "a\nb").is_err());
    }

    #[test]
    fn apply_adds_changes_and_drops_defaults() {
        let mut ini = Ini::parse("[ServerSettings]\n; note\nXPMultiplier=4.0\nUnknown=1\n");
        apply(&mut ini, find("TamingSpeedMultiplier").unwrap(), "3").unwrap();
        assert_eq!(ini.get("ServerSettings", "TamingSpeedMultiplier"), Some("3.0"));
        apply(&mut ini, find("XPMultiplier").unwrap(), "1").unwrap();
        assert_eq!(ini.get("ServerSettings", "XPMultiplier"), None);
        assert_eq!(current(find("XPMultiplier").unwrap(), &ini), ("1.0".into(), false));
        let out = ini.render();
        assert!(out.contains("; note") && out.contains("Unknown=1"));
        assert!(apply(&mut ini, find("XPMultiplier").unwrap(), "x").is_err());
    }
}
