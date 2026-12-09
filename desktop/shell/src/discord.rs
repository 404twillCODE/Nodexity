//! The Discord connection. What the commands do lives in the core.
use nodexity_core::{
    config::Store,
    discord::{self, Action, Settings},
    process::Manager,
    servers,
};
use serenity::all::{
    ActivityData, Client, Context, CreateAllowedMentions, CreateMessage, EditMessage, EventHandler, GatewayIntents,
    Guild, Message, Permissions, Ready, ShardManager,
};
use serenity::async_trait;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, RwLock};
use tauri::{AppHandle, Manager as _};

/// ARK servers through the same bot: `ark-servers`, `ark-status`, `ark-players` and, for
/// administrators, `ark-start`, `ark-stop`, `ark-restart`. The parsing and the wording need no
/// Discord and no ARK, so they are tested below; `execute` reaches ARK through `call`.
mod ark {
    use serde_json::{json, Value};

    #[derive(Debug, PartialEq)]
    pub enum Cmd {
        List,
        Status(String),
        Players(String),
        Start(String),
        Stop(String),
        Restart(String),
    }

    impl Cmd {
        pub fn needs_admin(&self) -> bool {
            matches!(self, Cmd::Start(_) | Cmd::Stop(_) | Cmd::Restart(_))
        }
    }

    /// The ARK command in a message, if it is one.
    pub fn parse(prefix: &str, content: &str) -> Option<Cmd> {
        let mut words = content.strip_prefix(prefix)?.split_whitespace();
        let word = words.next()?.to_lowercase();
        let rest = words.collect::<Vec<_>>().join(" ");
        Some(match word.as_str() {
            "ark-servers" => Cmd::List,
            "ark-status" => Cmd::Status(rest),
            "ark-players" => Cmd::Players(rest),
            "ark-start" => Cmd::Start(rest),
            "ark-stop" => Cmd::Stop(rest),
            "ark-restart" => Cmd::Restart(rest),
            _ => return None,
        })
    }

    pub fn help(prefix: &str) -> String {
        format!(
            "**ARK servers**\n`{prefix}ark-servers` - List your ARK servers.\n`{prefix}ark-status <name>` - Show one server.\n`{prefix}ark-players <name>` - Who is online.\n`{prefix}ark-start <name>`, `{prefix}ark-stop <name>`, `{prefix}ark-restart <name>` - Control a server. (Admin only)"
        )
    }

    /// Text for inside an inline code span: nothing in it can be markdown, a link or a mention.
    fn code(text: &str) -> String {
        text.replace('`', "\u{2cb}").replace(['\n', '\r'], " ")
    }

    fn name(s: &Value) -> &str {
        s["name"].as_str().unwrap_or("?")
    }

    /// A server by name or id: exact first, then the only one that contains the words.
    pub fn find<'a>(servers: &'a [Value], query: &str) -> Result<&'a Value, String> {
        find_with(servers, query, false)
    }

    /// With `exact`, only a full name or id counts: starting or stopping must never guess.
    pub fn find_with<'a>(servers: &'a [Value], query: &str, exact_only: bool) -> Result<&'a Value, String> {
        let q = query.trim().to_lowercase();
        if servers.is_empty() {
            return Err("No ARK servers are set up in Nodexity yet.".into());
        }
        if q.is_empty() && exact_only {
            return Err("Say which server, with its full name.".into());
        }
        if q.is_empty() {
            return match servers {
                [only] => Ok(only),
                _ => Err(format!("Which server? Choose one of: {}.", servers.iter().map(|s| format!("`{}`", name(s))).collect::<Vec<_>>().join(", "))),
            };
        }
        let exact = |s: &&Value| name(s).to_lowercase() == q || s["id"].as_str().is_some_and(|id| id == q);
        if let Some(s) = servers.iter().find(exact) {
            return Ok(s);
        }
        if exact_only {
            return Err(format!("No ARK server called `{}`. Use its full name.", code(query)));
        }
        let near: Vec<&Value> = servers.iter().filter(|s| name(s).to_lowercase().contains(&q)).collect();
        match near.as_slice() {
            [one] => Ok(one),
            [] => Err(format!("No ARK server called `{}`.", code(query))),
            many => Err(format!("More than one matches: {}.", many.iter().map(|s| format!("`{}`", name(s))).collect::<Vec<_>>().join(", "))),
        }
    }

    pub fn state_word(status: &str) -> &'static str {
        match status {
            "running" => "🟢 running",
            "starting" => "🟡 starting",
            "stopping" => "🟠 stopping",
            "installing" => "🟡 installing",
            "not-installed" => "⚪ not installed",
            _ => "⚫ stopped",
        }
    }

    pub fn format_list(servers: &[Value]) -> String {
        if servers.is_empty() {
            return "No ARK servers are set up in Nodexity yet.".into();
        }
        let lines: Vec<String> = servers.iter().map(|s| format!(
            "• **{}** – {} ({}, {})", name(s), state_word(s["status"].as_str().unwrap_or("")),
            s["gameName"].as_str().unwrap_or("ARK"), s["mapName"].as_str().unwrap_or("?"))).collect();
        format!("**ARK servers**\n{}", lines.join("\n"))
    }

    pub fn format_players(server: &str, players: &[Value]) -> String {
        if players.is_empty() {
            return format!("Nobody is on **{server}** right now.");
        }
        let names: Vec<String> = players.iter().map(|p| format!("• `{}`", code(p["name"].as_str().unwrap_or("?")))).collect();
        format!("**{server}** – {} online\n{}", players.len(), names.join("\n"))
    }

    fn uptime(seconds: u64) -> String {
        match seconds {
            0..=59 => format!("{seconds}s"),
            60..=3599 => format!("{}m", seconds / 60),
            _ => format!("{}h {}m", seconds / 3600, seconds % 3600 / 60),
        }
    }

    /// Carries out one command. `call` is ARK's one entry point (`nodexity_ark::api::call`).
    pub fn execute(cmd: &Cmd, admin: bool, call: &dyn Fn(&str, &Value) -> Result<Value, String>) -> String {
        if cmd.needs_admin() && !admin {
            return "You need the **Administrator** permission to use this command.".into();
        }
        let servers = match call("overview", &json!({})) {
            Ok(v) => v["servers"].as_array().cloned().unwrap_or_default(),
            Err(e) => return format!("Could not read the ARK servers: {e}"),
        };
        let query = match cmd {
            Cmd::List => return format_list(&servers),
            Cmd::Status(q) | Cmd::Players(q) | Cmd::Start(q) | Cmd::Stop(q) | Cmd::Restart(q) => q,
        };
        let server = match find_with(&servers, query, cmd.needs_admin()) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let (id, shown) = (server["id"].as_str().unwrap_or(""), name(server).to_string());
        let status = server["status"].as_str().unwrap_or("");
        let args = json!({ "id": id });
        let done = |what: &str, result: Result<Value, String>, message: String| match result {
            Ok(_) => message,
            Err(_) => format!("Could not {what} **{shown}**. Look at Nodexity on the PC for the reason."),
        };
        match cmd {
            Cmd::Status(_) => {
                let mut text = format!("**{shown}** – {}\n{}, {}", state_word(status), server["gameName"].as_str().unwrap_or("ARK"), server["mapName"].as_str().unwrap_or("?"));
                if status == "running" {
                    if let Ok(stats) = call("stats", &args) {
                        let s = &stats["stats"];
                        text.push_str(&format!("\nUp {}, memory {} MB", uptime(s["uptime"].as_u64().unwrap_or(0)), s["ramMb"].as_u64().unwrap_or(0)));
                    }
                    if let Ok(p) = call("players", &args) {
                        let n = p["players"].as_array().map_or(0, Vec::len);
                        text.push_str(&format!("\nPlayers: {n}/{}", server["launch"]["max_players"].as_u64().unwrap_or(0)));
                    }
                }
                if let Some(e) = server["error"].as_str() {
                    text.push_str(&format!("\n⚠️ {e}"));
                }
                text
            }
            Cmd::Players(_) if status != "running" => format!("**{shown}** is not running."),
            Cmd::Players(_) => match call("players", &args) {
                Ok(p) => format_players(&shown, p["players"].as_array().map_or(&[][..], Vec::as_slice)),
                Err(_) => format!("Could not ask **{shown}** who is online right now."),
            },
            Cmd::Start(_) if matches!(status, "running" | "starting") => format!("**{shown}** is already {status}."),
            Cmd::Start(_) => done("start", call("start", &args), format!("Starting **{shown}**…")),
            Cmd::Stop(_) if matches!(status, "stopped" | "not-installed") => format!("**{shown}** is already stopped."),
            Cmd::Stop(_) if matches!(status, "stopping" | "installing") => format!("**{shown}** is {status} already."),
            Cmd::Stop(_) => done("stop", call("stop", &args), format!("Saving and stopping **{shown}**…")),
            Cmd::Restart(_) if status != "running" => format!("**{shown}** is not running. Use `ark-start` instead."),
            Cmd::Restart(_) => done("restart", call("restart", &args), format!("Restarting **{shown}**…")),
            Cmd::List => unreachable!(),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn list() -> Vec<Value> {
            vec![
                json!({ "id": "island-home", "name": "Island Home", "status": "running", "gameName": "ARK: Survival Ascended", "mapName": "The Island", "launch": { "max_players": 30 } }),
                json!({ "id": "scorch", "name": "Scorched Camp", "status": "stopped", "gameName": "ARK: Survival Evolved", "mapName": "Scorched Earth" }),
            ]
        }

        #[test]
        fn parses_commands() {
            assert_eq!(parse("!", "!ark-servers"), Some(Cmd::List));
            assert_eq!(parse("!", "!ARK-Status  Island   Home"), Some(Cmd::Status("Island Home".into())));
            assert_eq!(parse("?", "!ark-stop x"), None);
            assert_eq!(parse("!", "!ping"), None);
            assert!(parse("!", "!ark-restart a").unwrap().needs_admin());
            assert!(!parse("!", "!ark-players a").unwrap().needs_admin());
        }

        #[test]
        fn finds_servers_by_name_id_or_part() {
            let l = list();
            assert_eq!(name(find(&l, "island home").unwrap()), "Island Home");
            assert_eq!(name(find(&l, "scorch").unwrap()), "Scorched Camp");
            assert_eq!(name(find(&l, "camp").unwrap()), "Scorched Camp");
            assert!(find(&l, "").unwrap_err().contains("Which server"));
            assert!(find(&l, "o").unwrap_err().contains("More than one"));
            assert!(find(&l, "zzz").unwrap_err().contains("No ARK server called"));
            assert_eq!(name(find(&l[..1], "").unwrap()), "Island Home");
            assert!(find(&[], "x").unwrap_err().contains("No ARK servers"));
        }

        #[test]
        fn words_and_formatting() {
            let text = format_list(&list());
            assert!(text.contains("**Island Home** – 🟢 running (ARK: Survival Ascended, The Island)") && text.contains("⚫ stopped"), "{text}");
            assert!(format_players("X", &[]).contains("Nobody"));
            let p = format_players("X", &[json!({ "name": "@everyone `hi`" })]);
            assert!(p.contains("1 online") && p.contains("`@everyone \u{2cb}hi\u{2cb}`"), "{p}");
            let link = format_players("X", &[json!({ "name": "[free](https://evil.example)" })]);
            assert!(link.contains("`[free](https://evil.example)`"), "inside code a link is only text: {link}");
            assert_eq!(uptime(59), "59s");
            assert_eq!(uptime(3700), "1h 1m");
        }

        #[test]
        fn controls_need_admin_and_the_right_state() {
            use std::cell::RefCell;
            let calls = RefCell::new(Vec::<String>::new());
            let fake = |name: &str, args: &Value| -> Result<Value, String> {
                calls.borrow_mut().push(format!("{name}:{}", args["id"].as_str().unwrap_or("")));
                match name {
                    "overview" => Ok(json!({ "servers": list() })),
                    "stats" => Ok(json!({ "stats": { "uptime": 125, "ramMb": 900 } })),
                    "players" => Ok(json!({ "players": [{ "name": "Ann", "id": "1" }, { "name": "Bob", "id": "2" }] })),
                    "start" => Err("not installed".into()),
                    _ => Ok(json!({ "ok": true })),
                }
            };
            let run = |c: Cmd, admin: bool| execute(&c, admin, &fake);
            assert!(run(Cmd::Stop("scorch".into()), false).contains("Administrator"));
            assert!(!calls.borrow().iter().any(|c| c.starts_with("stop")));
            assert!(run(Cmd::Stop("Island Home".into()), true).starts_with("Saving and stopping"));
            assert!(run(Cmd::Stop("island".into()), true).contains("full name"), "control never guesses");
            assert!(run(Cmd::Stop(String::new()), true).contains("Say which server"));
            assert!(run(Cmd::Stop("Scorched Camp".into()), true).contains("already stopped"));
            assert!(run(Cmd::Start("Island Home".into()), true).contains("already running"));
            assert!(run(Cmd::Start("Scorched Camp".into()), true).contains("Could not start **Scorched Camp**"));
            assert!(run(Cmd::Restart("Scorched Camp".into()), true).contains("not running"));
            assert!(run(Cmd::Restart("Island Home".into()), true).starts_with("Restarting"));
            let status = run(Cmd::Status("island".into()), false);
            assert!(status.contains("Up 2m, memory 900 MB") && status.contains("Players: 2/30"), "{status}");
            assert!(run(Cmd::Players("island".into()), false).contains("2 online"));
            assert!(run(Cmd::Players("scorch".into()), false).contains("not running"));
        }
    }
}

#[derive(Default)]
struct Running {
    token: String,
    /// Counts restarts, so a connection that is still starting can tell it was replaced.
    generation: u64,
    shards: Option<Arc<ShardManager>>,
}

#[derive(Default)]
pub struct Bot {
    running: Mutex<Running>,
    settings: Arc<RwLock<Option<Settings>>>,
    /// "Include ARK servers" on the Discord page; on unless switched off.
    ark_on: Arc<AtomicBool>,
    /// Discord user ids allowed to start, stop and restart ARK servers.
    ark_users: Arc<RwLock<Vec<String>>>,
}

/// ARK commands being answered; more than a couple at once are turned away.
static ARK_BUSY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Handler {
    app: AppHandle,
    settings: Arc<RwLock<Option<Settings>>>,
    ark_on: Arc<AtomicBool>,
    ark_users: Arc<RwLock<Vec<String>>>,
    /// Serialises changes to the guild file.
    guild_file: Mutex<()>,
}

impl Handler {
    fn current(&self) -> Option<Settings> {
        self.settings.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn guild_path(&self) -> std::path::PathBuf {
        self.app.state::<Arc<Store>>().dir.join("discord-guilds.json")
    }
}

/// Replies never ping anyone, whatever the text contains.
async fn reply(ctx: &Context, to: &Message, text: impl Into<String>) -> Option<Message> {
    let message = CreateMessage::new()
        .content(text.into().chars().take(2000).collect::<String>())
        .reference_message(to)
        .allowed_mentions(CreateAllowedMentions::new());
    to.channel_id.send_message(&ctx.http, message).await.map_err(|e| eprintln!("Discord reply failed: {e}")).ok()
}

async fn is_admin(ctx: &Context, message: &Message) -> bool {
    let Some(guild_id) = message.guild_id else { return false };
    let Ok(guild) = guild_id.to_partial_guild(&ctx.http).await else { return false };
    if guild.owner_id == message.author.id {
        return true;
    }
    // The role everyone has shares the guild's id.
    let held = message.member.iter().flat_map(|m| m.roles.iter().copied()).chain([guild_id.get().into()]);
    held.filter_map(|id| guild.roles.get(&id)).any(|role| role.permissions.contains(Permissions::ADMINISTRATOR))
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("Discord bot logged in as {}", ready.user.name);
        if let Some(bot) = self.current() {
            ctx.set_activity(Some(ActivityData::playing(format!("MC: {} | {}help", bot.host, bot.prefix))));
        }
    }

    async fn guild_create(&self, ctx: Context, guild: Guild, is_new: Option<bool>) {
        if is_new != Some(true) {
            return;
        }
        let stored = discord::load_guilds(&self.guild_path());
        if let Some(name) = stored.get(&guild.id.to_string()).and_then(|g| g["displayName"].as_str()) {
            let _ = guild.id.edit_nickname(&ctx.http, Some(name)).await;
        }
    }

    async fn message(&self, ctx: Context, message: Message) {
        let Some(guild_id) = message.guild_id.filter(|_| !message.author.bot) else { return };
        let Some(bot) = self.current() else { return };
        let guild = guild_id.to_string();
        let stored = discord::load_guilds(&self.guild_path());
        let prefix = stored.get(&guild).and_then(|g| g["prefix"].as_str()).filter(|p| !p.is_empty()).unwrap_or(&bot.prefix).to_string();
        if self.ark_on.load(Ordering::Relaxed) {
            if let Some(cmd) = ark::parse(&prefix, &message.content) {
                let control = cmd.needs_admin();
                let listed = self.ark_users.read().unwrap_or_else(|e| e.into_inner()).iter().any(|id| *id == message.author.id.to_string());
                if control && !listed {
                    let none = self.ark_users.read().unwrap_or_else(|e| e.into_inner()).is_empty();
                    let text = if none { "Controlling ARK from Discord is off. The owner can allow people under Discord in Nodexity." } else { "You are not allowed to control ARK servers from Discord." };
                    reply(&ctx, &message, text).await;
                    return;
                }
                let admin = !control || is_admin(&ctx, &message).await;
                if control {
                    eprintln!("Discord ARK control: user {} in guild {} ran {:?} (administrator: {admin})", message.author.id, guild, cmd);
                }
                if ARK_BUSY.fetch_add(1, Ordering::SeqCst) >= 2 {
                    ARK_BUSY.fetch_sub(1, Ordering::SeqCst);
                    reply(&ctx, &message, "ARK is busy answering someone else. Try again in a moment.").await;
                    return;
                }
                let app = self.app.clone();
                let text = tauri::async_runtime::spawn_blocking(move || run_ark(&app, &cmd, admin)).await
                    .unwrap_or_else(|_| "Something went wrong talking to ARK.".into());
                ARK_BUSY.fetch_sub(1, Ordering::SeqCst);
                reply(&ctx, &message, text).await;
                return;
            }
        }
        let Some((name, args)) = discord::command(&stored, &guild, &message.content, &bot) else { return };
        let admin = discord::needs_admin(name) && is_admin(&ctx, &message).await;
        let list = if name == "nx-servers" {
            let manager = self.app.state::<Manager>();
            servers::list(&manager.store, Some(&manager)).unwrap_or_default()
        } else {
            Vec::new()
        };
        let action = {
            let _guard = self.guild_file.lock().unwrap_or_else(|e| e.into_inner());
            let path = self.guild_path();
            let mut guilds = discord::load_guilds(&path);
            let (action, changed) = discord::run(&mut guilds, &guild, name, &args, admin, &bot, &list);
            if changed {
                if let Err(e) = discord::save_guilds(&path, &guilds) {
                    eprintln!("Could not save Discord settings: {e}");
                }
            }
            action
        };
        match action {
            Action::Ignore => {}
            Action::Reply(text) => {
                let text = if name == "help" && self.ark_on.load(Ordering::Relaxed) { format!("{text}\n\n{}", ark::help(&prefix)) } else { text };
                reply(&ctx, &message, text).await;
            }
            Action::Ping => {
                if let Some(mut sent) = reply(&ctx, &message, "Pinging...").await {
                    // A message id starts with the millisecond it was made.
                    let latency = (sent.id.get() >> 22).saturating_sub(message.id.get() >> 22);
                    let _ = sent.edit(&ctx.http, EditMessage::new().content(format!("Pong! Latency: {latency}ms"))).await;
                }
            }
            Action::Status { host, port } => {
                let Some(mut sent) = reply(&ctx, &message, format!("Checking Minecraft server `{host}:{port}` ...")).await else {
                    return;
                };
                let answer = tauri::async_runtime::spawn_blocking(move || discord::status_message(&host, port)).await;
                if let Ok(text) = answer {
                    let edit = EditMessage::new().content(text).allowed_mentions(CreateAllowedMentions::new());
                    let _ = sent.edit(&ctx.http, edit).await;
                }
            }
            Action::Nickname { name, reply: text } => {
                if let Err(e) = guild_id.edit_nickname(&ctx.http, name.as_deref()).await {
                    eprintln!("Could not change the nickname: {e}");
                }
                reply(&ctx, &message, text).await;
            }
        }
    }
}

/// Runs an ARK command against this copy's ARK part.
fn run_ark(app: &AppHandle, cmd: &ark::Cmd, admin: bool) -> String {
    #[cfg(feature = "ark")]
    if let Some(state) = app.try_state::<nodexity_ark::Ark>() {
        return ark::execute(cmd, admin, &|name, args| nodexity_ark::api::call(&state, name, args));
    }
    let _ = (app, cmd, admin);
    "ARK is not part of this copy of Nodexity.".into()
}

/// Starts, restarts or stops the bot to match the saved settings.
pub fn apply(app: &AppHandle, app_settings: &serde_json::Value) {
    let bot = app.state::<Bot>();
    let wanted = discord::settings(app_settings);
    bot.ark_on.store(cfg!(feature = "ark") && app_settings["discordBot"]["features"]["includeArk"] == true, Ordering::Relaxed);
    *bot.ark_users.write().unwrap_or_else(|e| e.into_inner()) = app_settings["discordBot"]["arkControlUsers"].as_str().unwrap_or("")
        .split(|c: char| c == ',' || c.is_whitespace()).filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).map(String::from).collect();
    *bot.settings.write().unwrap_or_else(|e| e.into_inner()) = wanted.clone();
    let token = wanted.map(|s| s.token).unwrap_or_default();

    let mut running = bot.running.lock().unwrap_or_else(|e| e.into_inner());
    if running.token == token {
        return;
    }
    running.token = token.clone();
    running.generation += 1;
    if let Some(shards) = running.shards.take() {
        tauri::async_runtime::spawn(async move { shards.shutdown_all().await });
    }
    if token.is_empty() {
        return;
    }
    let generation = running.generation;
    let app = app.clone();
    let handler = Handler { app: app.clone(), settings: bot.settings.clone(), ark_on: bot.ark_on.clone(), ark_users: bot.ark_users.clone(), guild_file: Mutex::new(()) };
    tauri::async_runtime::spawn(async move {
        let intents = GatewayIntents::GUILDS | GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;
        let mut client = match Client::builder(&token, intents).event_handler(handler).await {
            Ok(client) => client,
            Err(e) => return eprintln!("Discord bot could not start: {e}"),
        };
        {
            let state = app.state::<Bot>();
            let mut running = state.running.lock().unwrap_or_else(|e| e.into_inner());
            if running.generation != generation {
                return;
            }
            running.shards = Some(client.shard_manager.clone());
        }
        if let Err(e) = client.start().await {
            eprintln!("Discord bot stopped: {e}");
            // Forget the token so saving the settings again retries.
            let state = app.state::<Bot>();
            let mut running = state.running.lock().unwrap_or_else(|e| e.into_inner());
            if running.generation == generation {
                running.token.clear();
                running.shards = None;
            }
        }
    });
}
