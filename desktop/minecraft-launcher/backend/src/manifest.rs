//! Mojang's version list and a version's own description (`<id>.json`): libraries, arguments,
//! the asset index, and the rules that choose what applies to this computer.
use crate::hash::Expected;
use serde_json::Value;
use std::collections::BTreeMap;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct VersionEntry {
    pub id: String,
    pub kind: String,
    pub url: String,
    pub sha1: Option<String>,
    pub release_time: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub latest_release: String,
    pub latest_snapshot: String,
    pub versions: Vec<VersionEntry>,
}

pub fn parse_manifest(v: &Value) -> Result<Manifest> {
    let list = v["versions"].as_array().ok_or("The version list had no versions")?;
    let versions = list.iter().filter_map(|e| Some(VersionEntry {
        id: e["id"].as_str()?.into(),
        kind: e["type"].as_str().unwrap_or("release").into(),
        url: e["url"].as_str()?.into(),
        sha1: e["sha1"].as_str().map(String::from),
        release_time: e["releaseTime"].as_str().unwrap_or("").into(),
    })).collect::<Vec<_>>();
    if versions.is_empty() {
        return Err("The version list was empty".into());
    }
    Ok(Manifest {
        latest_release: v["latest"]["release"].as_str().unwrap_or("").into(),
        latest_snapshot: v["latest"]["snapshot"].as_str().unwrap_or("").into(),
        versions,
    })
}

/// What a rule can ask about this computer.
#[derive(Debug, Clone, PartialEq)]
pub struct Env {
    /// `windows`, `linux` or `osx`.
    pub os: &'static str,
    /// `x86`, `x86_64` or `arm64`.
    pub arch: &'static str,
    pub features: BTreeMap<String, bool>,
}

impl Env {
    pub fn current() -> Self {
        Self {
            os: if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" },
            arch: if cfg!(target_arch = "aarch64") { "arm64" } else if cfg!(target_pointer_width = "32") { "x86" } else { "x86_64" },
            features: BTreeMap::new(),
        }
    }
    pub fn with_feature(mut self, name: &str, on: bool) -> Self {
        self.features.insert(name.into(), on);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rule {
    pub allow: bool,
    pub os_name: Option<String>,
    pub os_arch: Option<String>,
    pub features: BTreeMap<String, bool>,
}

fn parse_rules(v: &Value) -> Vec<Rule> {
    v.as_array().into_iter().flatten().map(|r| Rule {
        allow: r["action"].as_str() != Some("disallow"),
        os_name: r["os"]["name"].as_str().map(String::from),
        os_arch: r["os"]["arch"].as_str().map(String::from),
        features: r["features"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_bool()?))).collect(),
    }).collect()
}

impl Rule {
    fn applies(&self, env: &Env) -> bool {
        self.os_name.as_ref().is_none_or(|n| n == env.os)
            && self.os_arch.as_ref().is_none_or(|a| a == env.arch)
            && self.features.iter().all(|(k, want)| env.features.get(k).copied().unwrap_or(false) == *want)
    }
}

/// No rules means yes. Otherwise nothing is allowed until a rule says so, and the last rule that
/// applies decides.
pub fn allowed(rules: &[Rule], env: &Env) -> bool {
    if rules.is_empty() {
        return true;
    }
    rules.iter().filter(|r| r.applies(env)).next_back().is_some_and(|r| r.allow)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Artifact {
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Artifact {
    pub fn expected(&self) -> Option<Expected> {
        self.sha1.as_ref().map(|h| Expected::sha1(h.clone()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    pub name: String,
    pub rules: Vec<Rule>,
    pub artifact: Option<Artifact>,
    /// Old style: the classifier to use per OS (`natives-windows`), with the matching download.
    pub natives: BTreeMap<String, String>,
    pub classifiers: BTreeMap<String, Artifact>,
    pub extract_exclude: Vec<String>,
}

/// `group:artifact:version[:classifier][@ext]` → the path under `libraries/`.
pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let mut parts = coords.split(':');
    let (group, artifact, version) = (parts.next()?, parts.next()?, parts.next()?);
    let classifier = parts.next();
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!("{}/{artifact}/{version}/{file}", group.replace('.', "/")))
}

/// `group:artifact[:classifier]`, the identity that lets a loader's newer library replace the game's.
fn library_key(name: &str) -> String {
    let coords = name.split('@').next().unwrap_or(name);
    let mut p = coords.split(':');
    let (g, a) = (p.next().unwrap_or(""), p.next().unwrap_or(""));
    let c = p.nth(1).unwrap_or("");
    format!("{g}:{a}:{c}")
}

fn parse_artifact(v: &Value) -> Option<Artifact> {
    Some(Artifact {
        path: v["path"].as_str()?.into(),
        url: v["url"].as_str().unwrap_or("").into(),
        sha1: v["sha1"].as_str().map(String::from),
        size: v["size"].as_u64(),
    })
}

fn parse_library(v: &Value) -> Option<Library> {
    let name = v["name"].as_str()?.to_string();
    let mut artifact = v["downloads"]["artifact"].as_object().and_then(|_| parse_artifact(&v["downloads"]["artifact"]));
    // Loader profiles name only a maven base address, and sometimes a checksum.
    if artifact.is_none() && v["downloads"].is_null() {
        let path = maven_path(&name)?;
        let base = v["url"].as_str().unwrap_or("https://libraries.minecraft.net/");
        let base = if base.ends_with('/') { base.to_string() } else { format!("{base}/") };
        artifact = Some(Artifact {
            url: format!("{base}{path}"),
            path,
            sha1: v["sha1"].as_str().map(String::from),
            size: v["size"].as_u64(),
        });
    }
    let classifiers = v["downloads"]["classifiers"].as_object().into_iter().flatten()
        .filter_map(|(k, a)| Some((k.clone(), parse_artifact(a)?))).collect();
    Some(Library {
        name,
        rules: parse_rules(&v["rules"]),
        artifact,
        natives: v["natives"].as_object().into_iter().flatten().filter_map(|(k, c)| Some((k.clone(), c.as_str()?.into()))).collect(),
        classifiers,
        extract_exclude: v["extract"]["exclude"].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(String::from)).collect(),
    })
}

impl Library {
    /// The native archive this library brings on this computer, if it brings one.
    pub fn native_for(&self, env: &Env) -> Option<&Artifact> {
        if let Some(classifier) = self.natives.get(env.os) {
            let classifier = classifier.replace("${arch}", if env.arch == "x86" { "32" } else { "64" });
            return self.classifiers.get(&classifier);
        }
        // Newer games list natives as plain libraries named `…:natives-windows`.
        let classifier = self.name.split('@').next()?.split(':').nth(3)?;
        if classifier.starts_with("natives-") { self.artifact.as_ref() } else { None }
    }

    /// Goes on the classpath: everything except the old-style archives that are only unpacked.
    pub fn classpath_artifact(&self) -> Option<&Artifact> {
        if self.natives.is_empty() { self.artifact.as_ref() } else { None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    pub values: Vec<String>,
    pub rules: Vec<Rule>,
}

fn parse_args(v: &Value) -> Vec<Argument> {
    v.as_array().into_iter().flatten().filter_map(|a| match a {
        Value::String(s) => Some(Argument { values: vec![s.clone()], rules: vec![] }),
        Value::Object(_) => Some(Argument {
            values: match &a["value"] {
                Value::String(s) => vec![s.clone()],
                Value::Array(list) => list.iter().filter_map(|s| s.as_str().map(String::from)).collect(),
                _ => return None,
            },
            rules: parse_rules(&a["rules"]),
        }),
        _ => None,
    }).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssetIndex {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogConfig {
    pub argument: String,
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VersionMeta {
    pub id: String,
    pub kind: String,
    pub inherits_from: Option<String>,
    pub main_class: String,
    pub asset_index: Option<AssetIndex>,
    pub client: Option<Artifact>,
    pub java_major: Option<u32>,
    pub libraries: Vec<Library>,
    pub jvm_args: Vec<Argument>,
    pub game_args: Vec<Argument>,
    /// Games before 1.13 give one string instead of a list.
    pub legacy_args: Option<String>,
    pub logging: Option<LogConfig>,
}

pub fn parse_version(v: &Value) -> Result<VersionMeta> {
    let id = v["id"].as_str().ok_or("A version file had no id")?.to_string();
    let client = v["downloads"]["client"]["url"].as_str().map(|url| Artifact {
        path: format!("{id}.jar"),
        url: url.into(),
        sha1: v["downloads"]["client"]["sha1"].as_str().map(String::from),
        size: v["downloads"]["client"]["size"].as_u64(),
    });
    let logging = v["logging"]["client"].as_object().and_then(|_| {
        let c = &v["logging"]["client"];
        Some(LogConfig {
            argument: c["argument"].as_str()?.into(),
            id: c["file"]["id"].as_str()?.into(),
            url: c["file"]["url"].as_str()?.into(),
            sha1: c["file"]["sha1"].as_str().map(String::from),
        })
    });
    Ok(VersionMeta {
        kind: v["type"].as_str().unwrap_or("release").into(),
        inherits_from: v["inheritsFrom"].as_str().map(String::from),
        main_class: v["mainClass"].as_str().unwrap_or("").into(),
        asset_index: v["assetIndex"]["url"].as_str().map(|url| AssetIndex {
            id: v["assetIndex"]["id"].as_str().unwrap_or("legacy").into(),
            url: url.into(),
            sha1: v["assetIndex"]["sha1"].as_str().map(String::from),
            size: v["assetIndex"]["size"].as_u64(),
        }),
        client,
        java_major: v["javaVersion"]["majorVersion"].as_u64().map(|m| m as u32),
        libraries: v["libraries"].as_array().into_iter().flatten().filter_map(parse_library).collect(),
        jvm_args: parse_args(&v["arguments"]["jvm"]),
        game_args: parse_args(&v["arguments"]["game"]),
        legacy_args: v["minecraftArguments"].as_str().map(String::from),
        logging,
        id,
    })
}

/// A loader's profile on top of the game it belongs to. The loader's libraries come first, and one
/// that has the same identity as the game's replaces it. Arguments add up.
pub fn merge(parent: VersionMeta, child: VersionMeta) -> VersionMeta {
    let mut libraries = child.libraries.clone();
    let seen: std::collections::HashSet<String> = libraries.iter().map(|l| library_key(&l.name)).collect();
    libraries.extend(parent.libraries.into_iter().filter(|l| !seen.contains(&library_key(&l.name))));
    let mut jvm = parent.jvm_args;
    jvm.extend(child.jvm_args);
    let mut game = parent.game_args;
    game.extend(child.game_args);
    VersionMeta {
        id: child.id,
        kind: if child.kind.is_empty() { parent.kind } else { child.kind },
        inherits_from: None,
        main_class: if child.main_class.is_empty() { parent.main_class } else { child.main_class },
        asset_index: child.asset_index.or(parent.asset_index),
        client: parent.client.or(child.client),
        java_major: child.java_major.or(parent.java_major),
        libraries,
        jvm_args: jvm,
        game_args: game,
        legacy_args: child.legacy_args.or(parent.legacy_args),
        logging: child.logging.or(parent.logging),
    }
}

/// The Java a game needs. Mojang's own runtimes ask for 16, which Java 17 runs.
pub fn java_major(meta: &VersionMeta) -> u32 {
    match meta.java_major {
        Some(16) => 17,
        Some(m) => m,
        None => 8,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub fn sample_vanilla() -> Value {
        json!({
            "id": "1.20.1-test", "type": "release", "mainClass": "net.minecraft.client.main.Main",
            "javaVersion": { "majorVersion": 17 },
            "assetIndex": { "id": "8", "url": "https://example.test/8.json", "sha1": "aa", "size": 10 },
            "downloads": { "client": { "url": "https://example.test/client.jar", "sha1": "bb", "size": 5 } },
            "logging": { "client": { "argument": "-Dlog4j.configurationFile=${path}", "file": { "id": "client-1.12.xml", "url": "https://example.test/l.xml", "sha1": "cc" } } },
            "libraries": [
                { "name": "com.mojang:logging:1.1.1", "downloads": { "artifact": { "path": "com/mojang/logging/1.1.1/logging-1.1.1.jar", "url": "https://example.test/logging.jar", "sha1": "dd", "size": 3 } } },
                { "name": "org.lwjgl:lwjgl:3.3.1:natives-windows", "rules": [{ "action": "allow", "os": { "name": "windows" } }],
                  "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-windows.jar", "url": "https://example.test/w.jar", "sha1": "ee", "size": 3 } } },
                { "name": "org.lwjgl:lwjgl:3.3.1:natives-linux", "rules": [{ "action": "allow", "os": { "name": "linux" } }],
                  "downloads": { "artifact": { "path": "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-linux.jar", "url": "https://example.test/l.jar", "sha1": "ff", "size": 3 } } },
                { "name": "org.old:thing:1.0", "natives": { "windows": "natives-windows", "linux": "natives-linux-${arch}" },
                  "extract": { "exclude": ["META-INF/"] },
                  "downloads": { "artifact": { "path": "org/old/thing/1.0/thing-1.0.jar", "url": "https://example.test/o.jar", "sha1": "11", "size": 1 },
                                 "classifiers": { "natives-windows": { "path": "org/old/thing/1.0/thing-1.0-natives-windows.jar", "url": "https://example.test/ow.jar", "sha1": "22", "size": 1 } } } }
            ],
            "arguments": {
                "game": ["--username", "${auth_player_name}", "--version", "${version_name}",
                         { "rules": [{ "action": "allow", "features": { "has_custom_resolution": true } }], "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"] },
                         { "rules": [{ "action": "allow", "features": { "is_demo_user": true } }], "value": "--demo" }],
                "jvm": [{ "rules": [{ "action": "allow", "os": { "name": "osx" } }], "value": ["-XstartOnFirstThread"] },
                        "-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]
            }
        })
    }

    #[test]
    fn reads_the_version_list() {
        let m = parse_manifest(&json!({
            "latest": { "release": "1.20.1", "snapshot": "23w31a" },
            "versions": [
                { "id": "23w31a", "type": "snapshot", "url": "https://example.test/a.json", "sha1": "x", "releaseTime": "2023-08-02" },
                { "id": "1.20.1", "type": "release", "url": "https://example.test/b.json", "releaseTime": "2023-06-12" },
                { "type": "release" }
            ]
        })).unwrap();
        assert_eq!((m.latest_release.as_str(), m.versions.len()), ("1.20.1", 2));
        assert_eq!(m.versions[0].kind, "snapshot");
        assert!(parse_manifest(&json!({ "versions": [] })).is_err());
    }

    #[test]
    fn rules_follow_the_last_match() {
        let win = Env { os: "windows", arch: "x86_64", features: BTreeMap::new() };
        let mac = Env { os: "osx", arch: "arm64", features: BTreeMap::new() };
        let rules = parse_rules(&json!([{ "action": "allow" }, { "action": "disallow", "os": { "name": "osx" } }]));
        assert!(allowed(&rules, &win));
        assert!(!allowed(&rules, &mac));
        let only_arm = parse_rules(&json!([{ "action": "allow", "os": { "name": "osx", "arch": "arm64" } }]));
        assert!(allowed(&only_arm, &mac));
        assert!(!allowed(&only_arm, &win));
        let feature = parse_rules(&json!([{ "action": "allow", "features": { "is_demo_user": true } }]));
        assert!(!allowed(&feature, &win));
        assert!(allowed(&feature, &win.clone().with_feature("is_demo_user", true)));
        assert!(allowed(&[], &win));
    }

    #[test]
    fn reads_libraries_and_both_kinds_of_natives() {
        let meta = parse_version(&sample_vanilla()).unwrap();
        assert_eq!(meta.java_major, Some(17));
        assert_eq!(meta.libraries.len(), 4);
        let win = Env { os: "windows", arch: "x86_64", features: BTreeMap::new() };
        let linux = Env { os: "linux", arch: "x86_64", features: BTreeMap::new() };
        let plain_native = &meta.libraries[1];
        assert!(plain_native.native_for(&win).is_some());
        assert!(!allowed(&plain_native.rules, &linux));
        let old = &meta.libraries[3];
        assert_eq!(old.native_for(&win).unwrap().path, "org/old/thing/1.0/thing-1.0-natives-windows.jar");
        assert!(old.native_for(&linux).is_none(), "no download for that classifier");
        assert!(old.classpath_artifact().is_none());
        assert!(meta.libraries[0].classpath_artifact().is_some());
        assert_eq!(old.extract_exclude, vec!["META-INF/"]);
    }

    #[test]
    fn loader_libraries_replace_and_come_first() {
        let parent = parse_version(&sample_vanilla()).unwrap();
        let child = parse_version(&json!({
            "id": "fabric-loader-0.15-1.20.1", "inheritsFrom": "1.20.1-test", "type": "release",
            "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "libraries": [
                { "name": "net.fabricmc:fabric-loader:0.15.0", "url": "https://maven.fabricmc.net/", "sha1": "ab" },
                { "name": "com.mojang:logging:1.2.0", "url": "https://libraries.minecraft.net/" }
            ],
            "arguments": { "game": ["--fabric"], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "] }
        })).unwrap();
        assert_eq!(child.libraries[0].artifact.as_ref().unwrap().url, "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.15.0/fabric-loader-0.15.0.jar");
        let merged = merge(parent, child);
        assert_eq!(merged.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(merged.libraries[0].name, "net.fabricmc:fabric-loader:0.15.0");
        let logging: Vec<_> = merged.libraries.iter().filter(|l| l.name.contains("mojang:logging")).collect();
        assert_eq!(logging.len(), 1);
        assert_eq!(logging[0].name, "com.mojang:logging:1.2.0");
        assert!(merged.client.is_some());
        assert_eq!(merged.game_args.last().unwrap().values, vec!["--fabric"]);
        assert_eq!(merged.id, "fabric-loader-0.15-1.20.1");
    }

    #[test]
    fn maven_names() {
        assert_eq!(maven_path("a.b:c:1.0").unwrap(), "a/b/c/1.0/c-1.0.jar");
        assert_eq!(maven_path("a.b:c:1.0:natives-linux").unwrap(), "a/b/c/1.0/c-1.0-natives-linux.jar");
        assert_eq!(maven_path("a.b:c:1.0@zip").unwrap(), "a/b/c/1.0/c-1.0.zip");
        assert!(maven_path("broken").is_none());
    }

    #[test]
    fn java_choice_maps_sixteen_to_seventeen() {
        let mut meta = VersionMeta::default();
        assert_eq!(java_major(&meta), 8);
        meta.java_major = Some(16);
        assert_eq!(java_major(&meta), 17);
        meta.java_major = Some(21);
        assert_eq!(java_major(&meta), 21);
    }
}
