//! The Discord bot's settings and commands, without the Discord connection. Ported from `discord-bot.js`.
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::Path,
    time::Duration,
};

#[derive(Clone)]
pub struct Settings {
    pub token: String,
    pub prefix: String,
    pub host: String,
    pub port: u16,
    features: Map<String, Value>,
}

/// `None` when the bot is switched off or has no token.
pub fn settings(app_settings: &Value) -> Option<Settings> {
    let bot = &app_settings["discordBot"];
    let token = bot["token"].as_str().unwrap_or("").trim();
    if bot["enabled"] == false || token.is_empty() {
        return None;
    }
    let or = |key: &str, default: &str| bot[key].as_str().filter(|v| !v.is_empty()).unwrap_or(default).to_string();
    let port = bot["defaultPort"].as_u64().or_else(|| bot["defaultPort"].as_str()?.parse().ok());
    Some(Settings {
        token: token.to_string(),
        prefix: or("defaultPrefix", "!"),
        host: or("defaultHost", "play.example.com"),
        port: port.and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(25565),
        features: bot["features"].as_object().cloned().unwrap_or_default(),
    })
}

/// Per Discord server choices, in `discord-guilds.json`.
pub fn load_guilds(path: &Path) -> Map<String, Value> {
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_guilds(path: &Path, guilds: &Map<String, Value>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(guilds)?)
}

const COMMANDS: [(&str, &str, &str, &str); 7] = [
    ("ping", "enablePing", "", "Check that the bot is alive."),
    ("mc-status", "enableMcStatus", "", "Show status of the configured Minecraft server."),
    ("mc-set", "enableMcSet", " <host> [port]", "Configure the Minecraft server for this Discord server. (Admin only)"),
    ("set-prefix", "enableSetPrefix", " <newPrefix>", "Change the command prefix for this server. (Admin only)"),
    ("set-name", "enableSetName", " <newName | reset>", "Set a custom nickname for the bot in this server (if I have permission). (Admin only)"),
    ("nx-servers", "enableNxServers", "", "Show status of Nodexity-managed servers."),
    ("help", "enableHelp", "", "Show available commands."),
];

#[derive(Debug, PartialEq)]
pub enum Action {
    Ignore,
    Reply(String),
    Ping,
    Status { host: String, port: u16 },
    /// Change the bot's nickname (`None` resets it), then reply.
    Nickname { name: Option<String>, reply: String },
}

fn guild_entry(guilds: &Map<String, Value>, guild: &str, bot: &Settings) -> Value {
    guilds.get(guild).filter(|g| g.is_object()).cloned().unwrap_or_else(|| {
        json!({ "prefix": bot.prefix, "minecraft": { "host": bot.host, "port": bot.port }, "displayName": null })
    })
}

/// The command word in a message, if it is one that is switched on.
pub fn command<'a>(guilds: &Map<String, Value>, guild: &str, content: &'a str, bot: &Settings) -> Option<(&'static str, Vec<&'a str>)> {
    let entry = guild_entry(guilds, guild, bot);
    let prefix = entry["prefix"].as_str().filter(|p| !p.is_empty()).unwrap_or(&bot.prefix);
    let mut words = content.strip_prefix(prefix)?.split_whitespace();
    let name = words.next()?.to_lowercase();
    let (known, feature, ..) = COMMANDS.iter().find(|c| c.0 == name)?;
    (bot.features.get(*feature) != Some(&Value::Bool(false))).then(|| (*known, words.collect()))
}

pub fn needs_admin(name: &str) -> bool {
    matches!(name, "mc-set" | "set-prefix" | "set-name")
}

/// Carries out one command. The second value says whether `guilds` changed and needs saving.
pub fn run(guilds: &mut Map<String, Value>, guild: &str, name: &str, args: &[&str], admin: bool, bot: &Settings, servers: &[Value]) -> (Action, bool) {
    let mut entry = guild_entry(guilds, guild, bot);
    let prefix = entry["prefix"].as_str().unwrap_or(&bot.prefix).to_string();
    let host = entry["minecraft"]["host"].as_str().unwrap_or(&bot.host).to_string();
    let port = entry["minecraft"]["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(bot.port);
    let reply = |text: String| (Action::Reply(text), false);

    if needs_admin(name) && !admin {
        return reply("You need the **Administrator** permission to use this command.".into());
    }
    let (action, changed) = match name {
        "ping" => return (Action::Ping, false),
        "mc-status" => return (Action::Status { host, port }, false),
        "mc-set" => {
            let Some(new_host) = args.first() else {
                return reply(format!("Usage: `{prefix}mc-set <host> [port]`\nCurrent: `{host}:{port}`"));
            };
            let Some(new_port) = args.get(1).map_or(Some(port), |p| p.parse().ok().filter(|p| *p > 0)) else {
                return reply("Port must be a valid number.".into());
            };
            entry["minecraft"] = json!({ "host": new_host, "port": new_port });
            (Action::Reply(format!("Updated Minecraft server to `{new_host}:{new_port}` for this Discord server.")), true)
        }
        "set-prefix" => {
            let Some(new) = args.first() else {
                return reply(format!("Usage: `{prefix}set-prefix <newPrefix>`\nCurrent prefix: `{prefix}`"));
            };
            entry["prefix"] = json!(new);
            (Action::Reply(format!("Prefix updated to `{new}`.")), true)
        }
        "set-name" => {
            if args.is_empty() {
                let current = entry["displayName"].as_str().unwrap_or("none");
                return reply(format!("Usage: `{prefix}set-name <newName | reset>`\nCurrent nickname: `{current}`"));
            }
            let new = (!args[0].eq_ignore_ascii_case("reset")).then(|| args.join(" "));
            entry["displayName"] = json!(new);
            let reply = match &new {
                Some(n) => format!("Bot nickname updated to `{n}`."),
                None => "Nickname reset to default bot name.".into(),
            };
            (Action::Nickname { name: new, reply }, true)
        }
        "nx-servers" => {
            if servers.is_empty() {
                return reply("No servers are configured in Nodexity yet.".into());
            }
            let lines: Vec<String> = servers.iter()
                .map(|s| format!("• **{}** – {}", s["name"].as_str().unwrap_or("?"), s["status"].as_str().unwrap_or("UNKNOWN")))
                .collect();
            return reply(format!("**Nodexity Servers**\n{}\n\nUse the desktop app to start, stop, and manage servers.", lines.join("\n")));
        }
        "help" => {
            let lines: Vec<String> = COMMANDS.iter().map(|(n, _, usage, about)| format!("`{prefix}{n}{usage}` - {about}")).collect();
            return reply(format!("**Available commands**\n{}\n\nPrefix for this server: `{prefix}`", lines.join("\n")));
        }
        _ => return (Action::Ignore, false),
    };
    if changed {
        guilds.insert(guild.to_string(), entry);
    }
    (action, changed)
}

fn put_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn varint(input: &mut impl Read) -> io::Result<u32> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let mut byte = [0];
        input.read_exact(&mut byte)?;
        value |= u32::from(byte[0] & 0x7f) << shift;
        if byte[0] < 0x80 {
            return Ok(value);
        }
    }
    Err(io::Error::other("bad number"))
}

fn plain(description: &Value) -> String {
    match description {
        Value::String(s) => {
            let mut chars = s.chars();
            let mut out = String::new();
            while let Some(c) = chars.next() {
                if c == '§' {
                    chars.next();
                } else {
                    out.push(c);
                }
            }
            out
        }
        Value::Array(parts) => parts.iter().map(plain).collect(),
        Value::Object(o) => {
            let mut out = o.get("text").map(plain).unwrap_or_default();
            out.push_str(&o.get("extra").map(plain).unwrap_or_default());
            out
        }
        _ => String::new(),
    }
}

fn ping(host: &str, port: u16) -> io::Result<Value> {
    let limit = Duration::from_secs(5);
    let address = (host, port).to_socket_addrs()?.next().ok_or_else(|| io::Error::other("unknown host"))?;
    let mut stream = TcpStream::connect_timeout(&address, limit)?;
    stream.set_read_timeout(Some(limit))?;
    stream.set_write_timeout(Some(limit))?;

    // Handshake (protocol -1, next state "status"), then the status request.
    let mut hello = vec![0];
    put_varint(&mut hello, u32::MAX);
    put_varint(&mut hello, host.len() as u32);
    hello.extend_from_slice(host.as_bytes());
    hello.extend_from_slice(&port.to_be_bytes());
    hello.push(1);
    let mut out = Vec::new();
    put_varint(&mut out, hello.len() as u32);
    out.extend(hello);
    out.extend([1, 0]);
    stream.write_all(&out)?;

    varint(&mut stream)?;
    if varint(&mut stream)? != 0 {
        return Err(io::Error::other("unexpected reply"));
    }
    let length = varint(&mut stream)? as usize;
    if length > 1 << 20 {
        return Err(io::Error::other("reply too large"));
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(io::Error::other)
}

/// The finished `mc-status` message.
pub fn status_message(host: &str, port: u16) -> String {
    match ping(host, port) {
        Ok(s) => format!(
            "✅ **Minecraft server is online!**\n**Address**: `{host}:{port}`\n**Players**: {}/{}\n**Version**: {}\n**MOTD**: {}",
            s["players"]["online"].as_u64().unwrap_or(0),
            s["players"]["max"].as_u64().unwrap_or(0),
            s["version"]["name"].as_str().unwrap_or("unknown"),
            Some(plain(&s["description"])).filter(|m| !m.is_empty()).unwrap_or_else(|| "No MOTD".into()),
        ),
        Err(_) => format!("⚠️ Could not reach `{host}:{port}`. Make sure the address is correct and the server is online."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn commands_follow_the_prefix_toggles_and_permissions() {
        assert!(settings(&json!({})).is_none());
        assert!(settings(&json!({ "discordBot": { "enabled": false, "token": "t" } })).is_none());
        let bot = settings(&json!({ "discordBot": { "token": " t ", "features": { "enablePing": false } } })).unwrap();
        let mut guilds = Map::new();
        assert!(command(&guilds, "1", "!ping", &bot).is_none());
        assert!(command(&guilds, "1", "hello", &bot).is_none());
        let (name, args) = command(&guilds, "1", "!MC-SET mc.test 25570", &bot).unwrap();
        assert!(!run(&mut guilds, "1", name, &args, false, &bot, &[]).1);
        assert!(run(&mut guilds, "1", name, &args, true, &bot, &[]).1);
        assert_eq!(run(&mut guilds, "1", "mc-status", &[], false, &bot, &[]).0, Action::Status { host: "mc.test".into(), port: 25570 });
        run(&mut guilds, "1", "set-prefix", &["?"], true, &bot, &[]);
        assert!(command(&guilds, "1", "!help", &bot).is_none());
        assert!(command(&guilds, "1", "?help", &bot).is_some());

        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("discord-guilds.json");
        save_guilds(&file, &guilds).unwrap();
        assert_eq!(load_guilds(&file), guilds);
    }

    #[test]
    fn reads_a_server_list_ping() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let length = varint(&mut stream).unwrap() as usize;
            stream.read_exact(&mut vec![0; length + 2]).unwrap();
            let json = r#"{"version":{"name":"1.21.4"},"players":{"online":2,"max":20},"description":{"text":"","extra":[{"text":"§aHi"}]}}"#;
            let mut packet = vec![0];
            put_varint(&mut packet, json.len() as u32);
            packet.extend_from_slice(json.as_bytes());
            let mut out = Vec::new();
            put_varint(&mut out, packet.len() as u32);
            out.extend(packet);
            stream.write_all(&out).unwrap();
        });
        let message = status_message("127.0.0.1", port);
        server.join().unwrap();
        assert!(message.contains("2/20") && message.contains("1.21.4") && message.ends_with("**MOTD**: Hi"), "{message}");
    }
}
