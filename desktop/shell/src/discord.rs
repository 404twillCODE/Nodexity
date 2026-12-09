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
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Manager as _};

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
}

struct Handler {
    app: AppHandle,
    settings: Arc<RwLock<Option<Settings>>>,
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

/// Starts, restarts or stops the bot to match the saved settings.
pub fn apply(app: &AppHandle, app_settings: &serde_json::Value) {
    let bot = app.state::<Bot>();
    let wanted = discord::settings(app_settings);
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
    let handler = Handler { app: app.clone(), settings: bot.settings.clone(), guild_file: Mutex::new(()) };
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
