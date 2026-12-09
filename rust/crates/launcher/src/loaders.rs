//! Mod loaders. Fabric and Quilt publish a ready version file; Forge and NeoForge ship an installer
//! that is run with Java against the shared `mc` folder.
use crate::{http, layout::Dirs};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

type Result<T> = std::result::Result<T, String>;

const FABRIC_META: &str = "https://meta.fabricmc.net/v2/versions/loader";
const QUILT_META: &str = "https://meta.quiltmc.org/v3/versions/loader";
const FORGE_LIST: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/maven-metadata.json";
const NEOFORGE_LIST: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";

/// Loader versions for a game version, newest first. Empty when the loader has none for it.
pub fn versions(loader: &str, mc: &str) -> Result<Vec<String>> {
    match loader {
        "vanilla" => Ok(vec![]),
        "fabric" | "quilt" => {
            let base = if loader == "fabric" { FABRIC_META } else { QUILT_META };
            let list = http::get_json(&format!("{base}/{}", http::encode(mc)))?;
            Ok(parse_meta_versions(&list))
        }
        "forge" => Ok(parse_forge_versions(&http::get_json(FORGE_LIST)?, mc)),
        "neoforge" => Ok(parse_neoforge_versions(&http::get_text(NEOFORGE_LIST)?, mc)),
        _ => Err(format!("Unknown mod loader: {loader}")),
    }
}

/// Game versions a loader supports. Fabric and Quilt answer for any version, so this is for Forge
/// and NeoForge, which are asked once and listed.
pub fn supported_games(loader: &str) -> Result<Option<Vec<String>>> {
    match loader {
        "forge" => Ok(Some(http::get_json(FORGE_LIST)?.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default())),
        "neoforge" => {
            let all = parse_neoforge_versions(&http::get_text(NEOFORGE_LIST)?, "");
            let mut games: Vec<String> = all.iter().filter_map(|v| neoforge_game(v)).collect();
            games.sort();
            games.dedup();
            Ok(Some(games))
        }
        _ => Ok(None),
    }
}

pub fn parse_meta_versions(list: &Value) -> Vec<String> {
    let mut stable = Vec::new();
    let mut other = Vec::new();
    for e in list.as_array().into_iter().flatten() {
        let Some(v) = e["loader"]["version"].as_str() else { continue };
        if e["loader"]["stable"].as_bool().unwrap_or(true) && !v.contains("beta") { stable.push(v.to_string()) } else { other.push(v.to_string()) }
    }
    stable.extend(other);
    stable
}

/// `{"1.20.1": ["1.20.1-47.2.0", ..]}` → versions for one game, newest first (the list is oldest first).
pub fn parse_forge_versions(all: &Value, mc: &str) -> Vec<String> {
    all[mc].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).rev().collect()
}

/// NeoForge `21.1.77` belongs to game `1.21.1`; `20.4.2` to `1.20.4`; `21.0.5` to `1.21`.
pub fn neoforge_game(version: &str) -> Option<String> {
    let mut parts = version.split(['.', '-']);
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    if major < 20 {
        return None;
    }
    Some(if minor == 0 { format!("1.{major}") } else { format!("1.{major}.{minor}") })
}

pub fn parse_neoforge_versions(xml: &str, mc: &str) -> Vec<String> {
    let mut found: Vec<String> = xml.split("<version>").skip(1)
        .filter_map(|chunk| chunk.split("</version>").next())
        .map(|v| v.trim().to_string())
        .filter(|v| mc.is_empty() || neoforge_game(v).as_deref() == Some(mc))
        .collect();
    found.reverse();
    // Releases before betas.
    found.sort_by_key(|v| v.contains("beta") || v.contains("alpha"));
    found
}

/// Downloads a Fabric or Quilt version file into `mc/versions` and says what it is called.
pub fn install_profile(dirs: &Dirs, loader: &str, mc: &str, loader_version: &str) -> Result<String> {
    let base = match loader {
        "fabric" => FABRIC_META,
        "quilt" => QUILT_META,
        _ => return Err("That loader has no profile download".into()),
    };
    let profile = http::get_json(&format!("{base}/{}/{}/profile/json", http::encode(mc), http::encode(loader_version)))?;
    let id = profile["id"].as_str().ok_or("The loader's profile had no name")?.to_string();
    if crate::layout::safe_name(&id) != id {
        return Err("The loader's profile had an unusual name".into());
    }
    let path = dirs.version_json(&id);
    fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    fs::write(&path, serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn installer_url(loader: &str, full_version: &str) -> Result<String> {
    let v = http::encode(full_version);
    match loader {
        "forge" => Ok(format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{v}/forge-{v}-installer.jar")),
        "neoforge" => Ok(format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar")),
        _ => Err("That loader has no installer".into()),
    }
}

/// Modpacks name Forge by its own number (`47.2.0`); the installer wants `1.20.1-47.2.0`.
pub fn forge_full_version(mc: &str, version: &str) -> String {
    if version.starts_with(&format!("{mc}-")) { version.to_string() } else { format!("{mc}-{version}") }
}

/// Which folder in `mc/versions` the installer made for this loader version.
pub fn find_installed(dirs: &Dirs, loader: &str, loader_version: &str) -> Option<String> {
    // Forge numbers look like `1.7.10-10.13.4.1614-1.7.10`: the build is what tells two apart.
    let wanted = match loader_version.split_once('-') {
        Some((mc, rest)) => rest.strip_suffix(&format!("-{mc}")).unwrap_or(rest).to_lowercase(),
        None => loader_version.to_lowercase(),
    };
    let mut names: Vec<String> = fs::read_dir(dirs.versions()).ok()?.flatten()
        .filter(|e| e.path().join(format!("{}.json", e.file_name().to_string_lossy())).is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.into_iter().find(|n| {
        let l = n.to_lowercase();
        let is_neo = l.contains("neoforge");
        let at_boundary = l.match_indices(&wanted).any(|(i, _)| l[i + wanted.len()..].chars().next().is_none_or(|c| !c.is_ascii_digit()) && l[..i].chars().next_back().is_none_or(|c| !c.is_ascii_digit()));
        at_boundary && if loader == "neoforge" { is_neo } else { l.contains("forge") && !is_neo }
    })
}

/// Forge before 1.13 ships a plain description (`install_profile.json` with a `versionInfo`) and its
/// own jar, and its installer cannot run without a window. This does what that installer would do:
/// puts the version file in place and the Forge jar in the libraries. `None` means this is a modern
/// installer, which has to be run.
pub fn install_legacy(dirs: &Dirs, installer: &Path) -> Result<Option<String>> {
    let file = fs::File::open(installer).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("The loader installer is damaged: {e}"))?;
    let profile: Value = {
        let Ok(mut entry) = zip.by_name("install_profile.json") else { return Ok(None) };
        let mut text = String::new();
        std::io::Read::read_to_string(&mut entry, &mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("The loader installer has an unreadable profile: {e}"))?
    };
    if profile["versionInfo"].is_null() {
        return Ok(None);
    }
    let id = profile["versionInfo"]["id"].as_str().ok_or("The loader profile has no name")?.to_string();
    if crate::layout::safe_name(&id) != id {
        return Err("The loader profile has an unusual name".into());
    }
    let (coordinate, inside) = (profile["install"]["path"].as_str().ok_or("The loader profile names no jar")?, profile["install"]["filePath"].as_str().ok_or("The loader profile names no jar file")?);
    let target = dirs.libraries().join(crate::layout::safe_relative(&crate::manifest::maven_path(coordinate).ok_or("Unusual loader jar name")?).ok_or("Unusual loader jar name")?);
    fs::create_dir_all(target.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    {
        let mut entry = zip.by_name(inside).map_err(|_| "The loader installer does not hold its jar".to_string())?;
        let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    // Their old address is plain http; the same files are on the https one.
    let text = serde_json::to_string_pretty(&profile["versionInfo"]).map_err(|e| e.to_string())?
        .replace("http://files.minecraftforge.net/maven/", "https://maven.minecraftforge.net/");
    let path = dirs.version_json(&id);
    fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(Some(id))
}

/// Runs the installer. `line` receives its output as it is printed.
pub fn run_installer(java: &str, installer: &Path, mc_dir: &Path, stop: &AtomicBool, line: &(dyn Fn(&str) + Sync)) -> Result<()> {
    fs::create_dir_all(mc_dir).map_err(|e| e.to_string())?;
    // The installers expect the folder of a Minecraft install.
    let profiles = mc_dir.join("launcher_profiles.json");
    if !profiles.exists() {
        fs::write(&profiles, r#"{"profiles":{},"version":3}"#).map_err(|e| e.to_string())?;
    }
    let mut cmd = Command::new(java);
    // It writes a log next to where it runs: keep that out of the app's folder.
    if let Some(parent) = installer.parent() {
        cmd.current_dir(parent);
    }
    cmd.arg("-jar").arg(installer).arg("--installClient").arg(mc_dir)
        .stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Could not start Java for the installer: {e}"))?;
    let stderr = child.stderr.take();
    let stdout = child.stdout.take();
    let ok = std::thread::scope(|scope| {
        for stream in [stdout.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), stderr.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            scope.spawn(move || {
                for l in BufReader::new(stream).lines().map_while(std::result::Result::ok) {
                    line(&l);
                }
            });
        }
        loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(http::STOPPED.to_string());
            }
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.success()),
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(200)),
                Err(e) => return Err(e.to_string()),
            }
        }
    })?;
    if ok { Ok(()) } else { Err("The loader installer did not finish. Its messages are in the log.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fabric_versions_put_stable_first() {
        let v = parse_meta_versions(&json!([
            { "loader": { "version": "0.16.0-beta.1", "stable": false } },
            { "loader": { "version": "0.15.11", "stable": true } },
            { "loader": { "version": "0.15.10", "stable": true } }
        ]));
        assert_eq!(v, ["0.15.11", "0.15.10", "0.16.0-beta.1"]);
    }

    #[test]
    fn forge_and_neoforge_lists() {
        let f = parse_forge_versions(&json!({ "1.20.1": ["1.20.1-47.0.1", "1.20.1-47.2.0"], "1.19.2": [] }), "1.20.1");
        assert_eq!(f, ["1.20.1-47.2.0", "1.20.1-47.0.1"]);
        assert_eq!(forge_full_version("1.20.1", "47.2.0"), "1.20.1-47.2.0");
        assert_eq!(forge_full_version("1.20.1", "1.20.1-47.2.0"), "1.20.1-47.2.0");
        let xml = "<versioning><versions><version>20.4.1</version><version>21.0.5</version><version>21.1.76</version><version>21.1.77</version><version>21.1.78-beta</version></versions></versioning>";
        assert_eq!(parse_neoforge_versions(xml, "1.21.1"), ["21.1.77", "21.1.76", "21.1.78-beta"]);
        assert_eq!(parse_neoforge_versions(xml, "1.21"), ["21.0.5"]);
        assert_eq!(neoforge_game("20.4.2").as_deref(), Some("1.20.4"));
        assert_eq!(neoforge_game("19.0.1"), None);
    }

    #[test]
    fn installer_addresses() {
        assert_eq!(installer_url("forge", "1.20.1-47.2.0").unwrap(), "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-installer.jar");
        assert_eq!(installer_url("neoforge", "21.1.77").unwrap(), "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.1.77/neoforge-21.1.77-installer.jar");
        assert!(installer_url("fabric", "x").is_err());
    }

    #[test]
    fn finds_what_the_installer_made() {
        let t = tempfile::tempdir().unwrap();
        let d = Dirs::new(t.path());
        for id in ["1.20.1", "1.20.1-forge-47.2.0", "neoforge-21.1.77", "fabric-loader-0.15.0-1.20.1"] {
            fs::create_dir_all(d.versions().join(id)).unwrap();
            fs::write(d.version_json(id), "{}").unwrap();
        }
        assert_eq!(find_installed(&d, "forge", "1.20.1-47.2.0").as_deref(), Some("1.20.1-forge-47.2.0"));
        assert_eq!(find_installed(&d, "neoforge", "21.1.77").as_deref(), Some("neoforge-21.1.77"));
        assert_eq!(find_installed(&d, "forge", "1.20.1-99.0.0"), None);
        // Old numbering: the build tells two versions of the same game apart.
        for id in ["1.7.10-Forge10.13.4.1558-1.7.10"] {
            fs::create_dir_all(d.versions().join(id)).unwrap();
            fs::write(d.version_json(id), "{}").unwrap();
        }
        assert_eq!(find_installed(&d, "forge", "1.7.10-10.13.4.1614-1.7.10"), None);
        assert_eq!(find_installed(&d, "forge", "1.7.10-10.13.4.1558-1.7.10").as_deref(), Some("1.7.10-Forge10.13.4.1558-1.7.10"));
        assert_eq!(find_installed(&d, "neoforge", "47.2.0"), None);
    }

    fn fake_installer(path: &Path, profile: Value) {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("install_profile.json", o).unwrap();
        z.write_all(profile.to_string().as_bytes()).unwrap();
        z.start_file("forge-1.8.9-1-universal.jar", o).unwrap();
        z.write_all(b"jar bytes").unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn an_old_forge_installer_is_unpacked_without_running_it() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(dir.path());
        let installer = dir.path().join("i.jar");
        fake_installer(&installer, json!({
            "install": { "path": "net.minecraftforge:forge:1.8.9-1", "filePath": "forge-1.8.9-1-universal.jar" },
            "versionInfo": { "id": "1.8.9-forge1.8.9-1", "inheritsFrom": "1.8.9", "libraries": [{ "name": "a:b:1", "url": "http://files.minecraftforge.net/maven/" }] }
        }));
        let id = install_legacy(&dirs, &installer).unwrap().unwrap();
        assert_eq!(id, "1.8.9-forge1.8.9-1");
        assert_eq!(fs::read(dirs.libraries().join("net/minecraftforge/forge/1.8.9-1/forge-1.8.9-1.jar")).unwrap(), b"jar bytes");
        let written = fs::read_to_string(dirs.version_json(&id)).unwrap();
        assert!(written.contains("https://maven.minecraftforge.net/") && !written.contains("http://files"));
    }

    #[test]
    fn a_modern_installer_is_left_to_run_and_an_unsafe_name_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(dir.path());
        let modern = dir.path().join("m.jar");
        fake_installer(&modern, json!({ "spec": 1, "version": "1.20.1-forge" }));
        assert_eq!(install_legacy(&dirs, &modern).unwrap(), None);
        let bad = dir.path().join("b.jar");
        fake_installer(&bad, json!({ "install": { "path": "a:b:1", "filePath": "forge-1.8.9-1-universal.jar" }, "versionInfo": { "id": "../evil" } }));
        assert!(install_legacy(&dirs, &bad).is_err());
    }
}
