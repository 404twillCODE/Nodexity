//! The command that starts the game: Java, its options, the classpath and the game's own arguments,
//! with every `${placeholder}` filled in. Nothing here runs anything.
use crate::manifest::{allowed, Argument, Env, VersionMeta};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub const LAUNCHER_NAME: &str = "Nodexity";

/// Everything that fills the placeholders.
#[derive(Debug, Clone, Default)]
pub struct LaunchContext {
    pub player_name: String,
    pub uuid: String,
    pub access_token: String,
    pub game_dir: PathBuf,
    pub assets_root: PathBuf,
    pub assets_index: String,
    /// For very old games that read loose files from `assets/virtual/legacy`.
    pub game_assets: Option<PathBuf>,
    pub natives_dir: PathBuf,
    pub library_dir: PathBuf,
    pub libraries: Vec<PathBuf>,
    pub client_jar: PathBuf,
    pub version_name: String,
    pub version_type: String,
    pub memory_mb: u32,
    pub extra_jvm: Vec<String>,
    /// Added after the game's own arguments.
    pub extra_game: Vec<String>,
    pub resolution: Option<(u32, u32)>,
    pub log_config: Option<(PathBuf, String)>,
    pub launcher_version: String,
}

pub fn classpath_separator() -> &'static str {
    if cfg!(windows) { ";" } else { ":" }
}

pub fn classpath(ctx: &LaunchContext) -> String {
    let sep = classpath_separator();
    ctx.libraries.iter().chain(std::iter::once(&ctx.client_jar))
        .map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join(sep)
}

fn placeholders(ctx: &LaunchContext) -> BTreeMap<&'static str, String> {
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let mut m = BTreeMap::new();
    m.insert("auth_player_name", ctx.player_name.clone());
    m.insert("auth_uuid", ctx.uuid.clone());
    m.insert("auth_access_token", ctx.access_token.clone());
    m.insert("auth_session", format!("token:{}:{}", ctx.access_token, ctx.uuid));
    m.insert("user_type", "msa".into());
    m.insert("user_properties", "{}".into());
    m.insert("clientid", String::new());
    m.insert("auth_xuid", String::new());
    m.insert("version_name", ctx.version_name.clone());
    m.insert("version_type", ctx.version_type.clone());
    m.insert("game_directory", s(&ctx.game_dir));
    m.insert("assets_root", s(&ctx.assets_root));
    m.insert("assets_index_name", ctx.assets_index.clone());
    m.insert("game_assets", s(ctx.game_assets.as_deref().unwrap_or(&ctx.assets_root)));
    m.insert("natives_directory", s(&ctx.natives_dir));
    m.insert("library_directory", s(&ctx.library_dir));
    m.insert("classpath_separator", classpath_separator().into());
    m.insert("classpath", classpath(ctx));
    m.insert("launcher_name", LAUNCHER_NAME.into());
    m.insert("launcher_version", ctx.launcher_version.clone());
    if let Some((w, h)) = ctx.resolution {
        m.insert("resolution_width", w.to_string());
        m.insert("resolution_height", h.to_string());
    }
    m
}

fn fill(text: &str, map: &BTreeMap<&'static str, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        match rest[start..].find('}') {
            Some(end) => {
                let key = &rest[start + 2..start + end];
                out.push_str(map.get(key).map(String::as_str).unwrap_or(""));
                rest = &rest[start + end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn expand(list: &[Argument], env: &Env, map: &BTreeMap<&'static str, String>) -> Vec<String> {
    list.iter().filter(|a| allowed(&a.rules, env)).flat_map(|a| a.values.iter().map(|v| fill(v, map))).collect()
}

/// The arguments after `java`: options, main class, then the game's arguments.
pub fn build(meta: &VersionMeta, ctx: &LaunchContext, base_env: &Env) -> Vec<String> {
    let mut env = base_env.clone();
    env.features.insert("has_custom_resolution".into(), ctx.resolution.is_some());
    let map = placeholders(ctx);
    let mut out = vec![format!("-Xmx{}M", ctx.memory_mb.max(512)), format!("-Xms{}M", (ctx.memory_mb / 4).clamp(256, ctx.memory_mb.max(256)))];
    out.extend(ctx.extra_jvm.iter().cloned());
    if let Some((file, argument)) = &ctx.log_config {
        out.push(argument.replace("${path}", &file.to_string_lossy()));
    }
    if meta.jvm_args.is_empty() {
        // Older games give none: the same two the newer ones always list.
        out.push(format!("-Djava.library.path={}", ctx.natives_dir.to_string_lossy()));
        out.push("-cp".into());
        out.push(classpath(ctx));
    } else {
        out.extend(expand(&meta.jvm_args, &env, &map));
    }
    out.push(meta.main_class.clone());
    match &meta.legacy_args {
        Some(text) if meta.game_args.is_empty() => out.extend(text.split_whitespace().map(|p| fill(p, &map))),
        _ => out.extend(expand(&meta.game_args, &env, &map)),
    }
    out.extend(ctx.extra_game.iter().cloned());
    if ctx.resolution.is_some() && !out.iter().any(|a| a == "--width") {
        let (w, h) = ctx.resolution.unwrap_or_default();
        out.extend(["--width".into(), w.to_string(), "--height".into(), h.to_string()]);
    }
    out
}

/// Hides the access token wherever it shows up, for anything that is shown or kept.
pub fn redact(line: &str, token: &str) -> String {
    if token.len() >= 8 { line.replace(token, "***") } else { line.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{parse_version, tests::sample_vanilla};

    fn ctx() -> LaunchContext {
        LaunchContext {
            player_name: "Steve".into(),
            uuid: "00000000-0000-0000-0000-000000000001".into(),
            access_token: "made-up-token-12345".into(),
            game_dir: "/g".into(),
            assets_root: "/a".into(),
            assets_index: "8".into(),
            natives_dir: "/n".into(),
            library_dir: "/l".into(),
            libraries: vec!["/l/a.jar".into(), "/l/b.jar".into()],
            client_jar: "/v/c.jar".into(),
            version_name: "1.20.1-test".into(),
            version_type: "release".into(),
            memory_mb: 4096,
            launcher_version: "0.6.0".into(),
            ..Default::default()
        }
    }

    fn env(os: &'static str) -> Env {
        Env { os, arch: "x86_64", features: Default::default() }
    }

    #[test]
    fn builds_the_modern_command() {
        let meta = parse_version(&sample_vanilla()).unwrap();
        let args = build(&meta, &ctx(), &env("windows"));
        assert_eq!(args[0], "-Xmx4096M");
        assert!(args.contains(&"-Djava.library.path=/n".to_string()));
        let cp = args[args.iter().position(|a| a == "-cp").unwrap() + 1].clone();
        assert!(cp.starts_with("/l/a.jar") && cp.ends_with("/v/c.jar"), "{cp}");
        let main = args.iter().position(|a| a == "net.minecraft.client.main.Main").unwrap();
        assert_eq!(&args[main + 1..main + 5], ["--username", "Steve", "--version", "1.20.1-test"]);
        assert!(!args.contains(&"--width".to_string()), "no custom resolution asked");
        assert!(!args.contains(&"--demo".to_string()));
        assert!(!args.contains(&"-XstartOnFirstThread".to_string()));
        assert!(build(&meta, &ctx(), &env("osx")).contains(&"-XstartOnFirstThread".to_string()));
        assert!(!args.iter().any(|a| a.contains("${")), "{args:?}");
    }

    #[test]
    fn resolution_and_logging_and_extra_options() {
        let meta = parse_version(&sample_vanilla()).unwrap();
        let mut c = ctx();
        c.resolution = Some((1280, 720));
        c.extra_jvm = vec!["-XX:+UseG1GC".into()];
        c.log_config = Some(("/a/log_configs/client.xml".into(), "-Dlog4j.configurationFile=${path}".into()));
        let args = build(&meta, &c, &env("linux"));
        let w = args.iter().position(|a| a == "--width").unwrap();
        assert_eq!(&args[w..w + 4], ["--width", "1280", "--height", "720"]);
        assert!(args.contains(&"-XX:+UseG1GC".to_string()));
        assert!(args.contains(&"-Dlog4j.configurationFile=/a/log_configs/client.xml".to_string()));
    }

    #[test]
    fn old_games_with_one_argument_string() {
        let meta = parse_version(&serde_json::json!({
            "id": "1.8.9", "mainClass": "net.minecraft.client.main.Main",
            "minecraftArguments": "--username ${auth_player_name} --session ${auth_session} --gameDir ${game_directory} --assetsDir ${assets_root}"
        })).unwrap();
        let args = build(&meta, &ctx(), &env("windows"));
        assert!(args.contains(&"-cp".to_string()), "gets the two options the old files omit");
        let tail = &args[args.iter().position(|a| a == "net.minecraft.client.main.Main").unwrap() + 1..];
        assert_eq!(tail[0], "--username");
        assert_eq!(tail[3], "token:made-up-token-12345:00000000-0000-0000-0000-000000000001");
        assert_eq!(tail[5], "/g");
    }

    #[test]
    fn the_token_can_be_hidden() {
        assert_eq!(redact("sent made-up-token-12345 now", "made-up-token-12345"), "sent *** now");
        assert_eq!(redact("short", "abc"), "short");
    }

    #[test]
    fn the_players_game_arguments_come_after_the_games_own() {
        let meta = parse_version(&sample_vanilla()).unwrap();
        let mut c = LaunchContext::default();
        c.extra_game = vec!["--quickPlayMultiplayer".into(), "play.example.com".into()];
        let argv = build(&meta, &c, &env("windows"));
        assert_eq!(&argv[argv.len() - 2..], ["--quickPlayMultiplayer", "play.example.com"]);
    }
}
