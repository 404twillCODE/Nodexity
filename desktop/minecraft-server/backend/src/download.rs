//! Server jar versions and downloads. Ported from `downloads.js` and `papermc.js`.
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

pub const USER_AGENT: &str = concat!("Nodexity/", env!("CARGO_PKG_VERSION"), " (https://github.com/404twillCODE/Nodexity)");
const PAPER: &str = "https://fill.papermc.io/v3/projects";
const MOJANG: &str = "https://launchermeta.mojang.com/mc/game/version_manifest.json";
const FABRIC: &str = "https://meta.fabricmc.net/v2/versions";
const FORGE: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/maven-metadata.json";
const PURPUR: &str = "https://api.purpurmc.org/v2/purpur";

pub type Result<T> = std::result::Result<T, String>;

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(600)))
        .build()
        .into()
}

pub fn json(url: &str) -> Result<Value> {
    let mut response = agent().get(url).call().map_err(|e| format!("Request failed: {e}"))?;
    let text = response.body_mut().with_config().limit(32 << 20).read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid response from {url}: {e}"))
}

pub fn post(url: &str, body: &Value) -> Result<Value> {
    let mut response = agent().post(url).header("Content-Type", "application/json").send(body.to_string())
        .map_err(|e| format!("Request failed: {e}"))?;
    let text = response.body_mut().with_config().limit(32 << 20).read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid response from {url}: {e}"))
}

/// Downloads to a `.part` file first, so a failed download never leaves a broken jar behind.
pub fn file(url: &str, target: &Path) -> Result<PathBuf> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(format!("Invalid download URL: {url}"));
    }
    let mut response = agent().get(url).call().map_err(|e| format!("Failed to download: {e}"))?;
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = fs::File::create(&part)
        .and_then(|mut out| io::copy(&mut response.body_mut().as_reader(), &mut out))
        .and_then(|_| fs::rename(&part, target));
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(format!("Failed to download: {e}"));
    }
    Ok(target.to_path_buf())
}

/// A file name taken from a server must stay inside the folder it is saved to.
pub fn safe_file_name(name: &str) -> Result<&str> {
    Path::new(name).file_name().and_then(|n| n.to_str()).filter(|n| *n == name).ok_or_else(|| format!("Unsafe file name: {name}"))
}

fn numbers(version: &str) -> Vec<u64> {
    version.split(['.', '-']).map(|p| p.parse().unwrap_or(0)).collect()
}

fn strings(values: Option<&Vec<Value>>) -> Vec<String> {
    values.map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn paper_versions(project: &str) -> Result<Vec<String>> {
    let data = json(&format!("{PAPER}/{project}"))?;
    let groups = data["versions"].as_object().ok_or_else(|| format!("Invalid PaperMC version response for {project}"))?;
    let mut versions: Vec<String> = groups.values().flat_map(|g| strings(g.as_array()))
        .filter(|v| v.contains('.') && v.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(numbers(v)));
    // The newest versions are listed before their first stable build exists, and a first server
    // must not be offered one that cannot be downloaded. Only the top few are worth the requests.
    let mut checked = 0;
    versions.retain(|v| {
        if checked >= 4 {
            return true;
        }
        checked += 1;
        paper_has_stable(project, v)
    });
    Ok(versions)
}

/// False only when the builds were read and none is stable; a failed lookup keeps the version.
fn paper_has_stable(project: &str, version: &str) -> bool {
    match json(&format!("{PAPER}/{project}/versions/{version}/builds")) {
        Ok(builds) => builds.as_array().is_none_or(|all| {
            all.iter().any(|b| matches!(b["channel"].as_str(), Some("STABLE" | "RECOMMENDED")))
        }),
        Err(_) => true,
    }
}

fn paper_jar(project: &str, version: &str, folder: &Path) -> Result<(PathBuf, u64)> {
    let builds = json(&format!("{PAPER}/{project}/versions/{version}/builds"))?;
    let build = builds.as_array().into_iter().flatten()
        .filter(|b| matches!(b["channel"].as_str(), Some("STABLE" | "RECOMMENDED")))
        .max_by_key(|b| b["id"].as_u64())
        .ok_or_else(|| format!("No stable {project} build available for {version}"))?;
    let download = &build["downloads"]["server:default"];
    let (Some(name), Some(url)) = (download["name"].as_str(), download["url"].as_str().filter(|u| u.starts_with("https://"))) else {
        return Err(format!("No server download available for {project} {version}"));
    };
    Ok((file(url, &folder.join(safe_file_name(name)?))?, build["id"].as_u64().unwrap_or(0)))
}

/// Releases that Spigot and BungeeCord are offered for (neither has a version list).
fn classic_versions() -> Vec<String> {
    "1.21.4 1.21.3 1.21.2 1.21.1 1.21 1.20.6 1.20.5 1.20.4 1.20.2 1.20.1 1.20 1.19.4 1.19.3 1.19.2 1.19.1 1.19 \
     1.18.2 1.18.1 1.18 1.17.1 1.17 1.16.5 1.16.4 1.16.3 1.16.2 1.16.1 1.16 1.15.2 1.15.1 1.15 1.14.4 1.14.3 1.14.2 \
     1.14.1 1.14 1.13.2 1.13.1 1.13 1.12.2 1.12.1 1.12 1.11.2 1.11.1 1.11 1.10.2 1.10.1 1.10 1.9.4 1.9.2 1.9 1.8.8 \
     1.8.7 1.8.6 1.8.5 1.8.4 1.8.3 1.8"
        .split_whitespace()
        .map(String::from)
        .collect()
}

/// Newest first. `kind` is the server type used in `servers.json`.
pub fn versions(kind: &str) -> Result<Vec<String>> {
    match kind {
        "paper" | "velocity" | "waterfall" => paper_versions(kind),
        "spigot" | "bungeecord" => Ok(classic_versions()),
        "vanilla" => Ok(json(MOJANG)?["versions"].as_array().into_iter().flatten()
            .filter(|v| v["type"] == "release")
            .filter_map(|v| v["id"].as_str().map(String::from))
            .collect()),
        "fabric" => Ok(json(&format!("{FABRIC}/game"))?.as_array().into_iter().flatten()
            .filter(|v| v["stable"] == true)
            .filter_map(|v| v["version"].as_str().map(String::from))
            .collect()),
        "forge" => {
            let data = json(FORGE)?;
            let mut list: Vec<String> = data.as_object().ok_or("Invalid Forge metadata")?.keys().cloned().collect();
            list.sort_by_key(|v| std::cmp::Reverse(numbers(v)));
            Ok(list)
        }
        "purpur" => {
            let mut list = strings(json(PURPUR)?["versions"].as_array());
            list.reverse();
            Ok(list)
        }
        _ => Err(format!("Unsupported server type: {kind}")),
    }
}

fn velocity_for(version: &str) -> Result<String> {
    let all = paper_versions("velocity")?;
    if all.iter().any(|v| v == version) {
        return Ok(version.into());
    }
    let minecraft = |v: &str| match v.split('.').take(2).collect::<Vec<_>>().join(".").as_str() {
        "3.3" => "1.20",
        "3.2" => "1.19",
        "3.1" => "1.18",
        "3.0" => "1.17",
        "2.0" => "1.16",
        "1.1" => "1.15",
        "1.0" => "1.14",
        _ => "1.21",
    };
    all.into_iter().find(|v| minecraft(v) == version).ok_or_else(|| format!("No compatible Velocity version found for {version}"))
}

fn bungee_jar(version: &str, folder: &Path) -> Result<PathBuf> {
    let build = match numbers(version).get(1).copied().unwrap_or(21) {
        15 => "1700",
        14 => "1600",
        13 => "1500",
        12 => "1400",
        11 => "1300",
        10 => "1200",
        8 | 9 => "1100",
        _ => "lastSuccessfulBuild",
    };
    let url = format!("https://ci.md-5.net/job/BungeeCord/{build}/artifact/bootstrap/target/BungeeCord.jar");
    file(&url, &folder.join("BungeeCord.jar"))
        .map_err(|_| format!("Failed to download BungeeCord {version}. Please download manually from https://www.spigotmc.org/wiki/bungeecord/"))
}

pub struct Jar {
    pub path: PathBuf,
    pub version: String,
    pub build: Option<u64>,
}

/// Downloads the jar for `kind` into `folder`; no version means the newest.
pub fn server_jar(kind: &str, version: Option<&str>, folder: &Path) -> Result<Jar> {
    let version = match version.filter(|v| !v.is_empty()) {
        Some(v) => v.to_string(),
        None => versions(kind)?.into_iter().next().ok_or("No versions available")?,
    };
    safe_file_name(&version)?;
    let mut build = None;
    let path = match kind {
        "paper" | "waterfall" | "velocity" => {
            let release = if kind == "velocity" { velocity_for(&version)? } else { version.clone() };
            let (path, id) = paper_jar(kind, &release, folder)?;
            build = Some(id);
            path
        }
        "spigot" => {
            let target = folder.join(format!("spigot-{version}.jar"));
            ["download", "cdn"].iter()
                .find_map(|host| file(&format!("https://{host}.getbukkit.org/spigot/spigot-{version}.jar"), &target).ok())
                .ok_or_else(|| format!("Failed to download Spigot {version}. Use Paper instead (it is Spigot-compatible), or build it with BuildTools from https://www.spigotmc.org/wiki/buildtools/"))?
        }
        "vanilla" => {
            let manifest = json(MOJANG)?;
            let url = manifest["versions"].as_array().into_iter().flatten()
                .find(|v| v["id"] == version.as_str())
                .and_then(|v| v["url"].as_str())
                .ok_or_else(|| format!("Version {version} not found"))?;
            let details = json(url)?;
            let server = details["downloads"]["server"]["url"].as_str().ok_or_else(|| format!("No server download for {version}"))?;
            file(server, &folder.join(format!("server-{version}.jar")))?
        }
        "fabric" => {
            let loaders = json(&format!("{FABRIC}/loader/{version}"))?;
            let loaders = loaders.as_array().ok_or("Invalid Fabric response")?;
            let loader = loaders.iter().find(|l| l["loader"]["stable"] == true).or(loaders.first())
                .and_then(|l| l["loader"]["version"].as_str())
                .ok_or_else(|| format!("No Fabric loader found for Minecraft {version}"))?;
            let installers = json(&format!("{FABRIC}/installer"))?;
            let installer = installers[0]["version"].as_str().unwrap_or("1.1.1");
            file(&format!("{FABRIC}/loader/{version}/{loader}/{installer}/server/jar"), &folder.join(format!("fabric-server-{version}.jar")))
                .map_err(|e| format!("Failed to download Fabric server: {e}. Try a different Minecraft version."))?
        }
        "forge" => {
            let manual = "Please use the Forge installer from https://files.minecraftforge.net/, then import the server folder using the Import button on this page.";
            let data = json(FORGE)?;
            // Metadata entries look like "1.20.1-47.2.0".
            let full = data[&version].as_array().and_then(|l| l.last()).and_then(Value::as_str)
                .ok_or_else(|| format!("Forge version not found for Minecraft {version}. {manual}"))?;
            let full = if full.starts_with(&format!("{version}-")) { full.to_string() } else { format!("{version}-{full}") };
            let name = format!("forge-{full}-server.jar");
            safe_file_name(&name)?;
            file(&format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/{name}"), &folder.join(&name))
                .map_err(|_| format!("Failed to download Forge {version}. {manual}"))?
        }
        "purpur" => {
            let latest = json(&format!("{PURPUR}/{version}"))?;
            let id = latest["builds"]["latest"].as_str().ok_or("No Purpur build")?.to_string();
            build = id.parse().ok();
            file(&format!("{PURPUR}/{version}/{id}/download"), &folder.join(format!("purpur-{version}-{id}.jar")))?
        }
        "bungeecord" => bungee_jar(&version, folder)?,
        _ => return Err(format!("Unsupported server type: {kind}")),
    };
    Ok(Jar { path, version, build })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_names_with_folders_in_them() {
        assert!(safe_file_name("paper-1.21.jar").is_ok());
        assert!(safe_file_name("../x.jar").is_err());
        assert!(safe_file_name("a/x.jar").is_err());
    }

    /// Talks to the real services: `cargo test -p nodexity-core -- --ignored live`.
    #[test]
    #[ignore]
    fn live_version_lists_and_paper_download() {
        for kind in ["paper", "velocity", "waterfall", "vanilla", "fabric", "forge", "purpur"] {
            let list = versions(kind).unwrap_or_else(|e| panic!("{kind}: {e}"));
            println!("{kind}: {} versions, newest {:?}", list.len(), list.first());
            assert!(!list.is_empty(), "{kind}");
        }
        let folder = tempfile::tempdir().unwrap();
        for (kind, version) in [("paper", "1.21.11"), ("vanilla", "1.21.1"), ("fabric", "1.21.1"), ("purpur", "1.21.1"), ("velocity", "1.21")] {
            let jar = server_jar(kind, Some(version), folder.path()).unwrap_or_else(|e| panic!("{kind}: {e}"));
            let size = std::fs::metadata(&jar.path).unwrap().len();
            println!("{kind}: {} bytes", size);
            assert!(size > 100_000, "{kind}");
        }
    }
}
