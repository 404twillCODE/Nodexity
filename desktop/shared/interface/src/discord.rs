use crate::{parts::ToggleSwitch, state::use_app};
use leptos::prelude::*;
use serde_json::{json, Map, Value};

const INPUT: &str = "w-full bg-background-secondary border border-border px-3 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded";

#[component]
pub fn DiscordView() -> impl IntoView {
    let app = use_app();
    let loading = Memo::new(move |_| app.settings.with(|s| s.is_null()));
    view! {
        {move || if loading.get() {
            view! {
                <div class="h-full overflow-y-auto p-8">
                    <div class="text-text-secondary font-mono text-sm">"Loading Discord settings..."</div>
                </div>
            }.into_any()
        } else {
            view! { <DiscordForm /> }.into_any()
        }}
    }
}

#[component]
fn DiscordForm() -> impl IntoView {
    let app = use_app();
    let get = move |key: &str| app.settings.with(|s| s["discordBot"][key].clone());
    let text = move |key: &str| get(key).as_str().unwrap_or("").to_string();
    let save = move |key: &str, value: Value| {
        let mut bot = app.settings.with_untracked(|s| s["discordBot"].as_object().cloned()).unwrap_or_default();
        bot.insert(key.to_string(), value);
        app.save_settings(json!({ "discordBot": bot }));
    };
    let prefix = move || Some(text("defaultPrefix")).filter(|p| !p.is_empty()).unwrap_or_else(|| "!".into());
    let port = move || get("defaultPort").as_f64().unwrap_or(25565.0).to_string();
    let invite = move || {
        let id = text("clientId").trim().to_string();
        if id.is_empty() {
            "Enter your Application (Client) ID above to generate an invite link.".to_string()
        } else {
            let id = String::from(js_sys::encode_uri_component(&id));
            format!("https://discord.com/oauth2/authorize?client_id={id}&permissions=8&scope=bot%20applications.commands")
        }
    };
    let feature = move |key: &'static str, title: &'static str, before: &'static str, command: &'static str, after: &'static str, label: &'static str| {
        view! {
            <div class="flex items-center justify-between gap-4">
                <div>
                    <span>{title}</span>
                    <p class="text-xs text-text-muted">{before}<code>{command}</code>{after}</p>
                </div>
                <ToggleSwitch
                    checked=Signal::derive(move || app.settings.with(|s| s["discordBot"]["features"][key] != false))
                    on_change=move |checked: bool| {
                        let mut features: Map<String, Value> = get("features").as_object().cloned().unwrap_or_default();
                        features.insert(key.to_string(), checked.into());
                        save("features", Value::Object(features));
                    }
                    label=label />
            </div>
        }
    };
    view! {
        <div class="app-page app-discord h-full overflow-y-auto p-8">
            <div class="app-page-header fade-in">
                <h1 class="text-3xl font-semibold text-text-primary font-mono mb-2">
                    "Discord integration"
                </h1>
            </div>

            <div class="space-y-6">
                <div class="system-card p-6 fade-in" style="animation-delay:0.05s">
                    <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                        "Discord Bot Settings"
                    </h2>
                    <div class="space-y-4 text-text-secondary font-mono text-sm">
                        <div class="flex items-center justify-between gap-4">
                            <div>
                                <span>"Enable Discord integration"</span>
                                <p class="text-xs text-text-muted">
                                    "Store your Discord bot credentials and defaults in Nodexity."
                                </p>
                            </div>
                            <ToggleSwitch
                                checked=Signal::derive(move || get("enabled") != false)
                                on_change=move |checked: bool| save("enabled", checked.into())
                                label="Enable Discord integration" />
                        </div>

                        <div>
                            <label class="block mb-2 text-text-primary">"Bot Token"</label>
                            <input type="password" autocomplete="off" class=INPUT
                                prop:value=move || text("token")
                                on:input=move |e| save("token", event_target_value(&e).into())
                                placeholder="Paste your bot token from the Discord Developer Portal" />
                            <p class="text-xs text-text-muted mt-1">
                                "Keep this secret. Nodexity stores it locally on your machine only."
                            </p>
                        </div>

                        <div class="grid gap-4 md:grid-cols-2">
                            <div>
                                <label class="block mb-2 text-text-primary">"Application (Client) ID"</label>
                                <input type="text" class=INPUT
                                    prop:value=move || text("clientId")
                                    on:input=move |e| save("clientId", event_target_value(&e).into())
                                    placeholder="Discord application ID" />
                                <p class="text-xs text-text-muted mt-1">
                                    "Used to generate an invite link to add your bot to servers."
                                </p>
                            </div>

                            <div>
                                <label class="block mb-2 text-text-primary">"Default Command Prefix"</label>
                                <input type="text" maxlength="4" class=INPUT
                                    prop:value=prefix
                                    on:input=move |e| {
                                        let input = event_target::<web_sys::HtmlInputElement>(&e);
                                        let typed = input.value();
                                        let value = if typed.is_empty() { "!".to_string() } else { typed };
                                        if input.value() != value {
                                            input.set_value(&value);
                                        }
                                        save("defaultPrefix", value.into());
                                    }
                                    placeholder="!" />
                                <p class="text-xs text-text-muted mt-1">
                                    "The default prefix for your bot's text commands (for example: !help)."
                                </p>
                            </div>
                        </div>

                        <div>
                            <label class="block mb-2 text-text-primary">"Invite URL"</label>
                            <input type="text" readonly=true prop:value=invite
                                class="w-full bg-background-secondary border border-border px-3 py-2 text-text-primary font-mono text-xs focus:outline-none rounded" />
                            <p class="text-xs text-text-muted mt-1">
                                "Copy this into a browser to add your bot to any Discord server (after setting the correct permissions in the Developer Portal)."
                            </p>
                        </div>
                    </div>
                </div>

                <div class="system-card p-6 fade-in" style="animation-delay:0.1s">
                    <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                        "Minecraft Defaults for Bot"
                    </h2>
                    <div class="space-y-4 text-text-secondary font-mono text-sm">
                        <div class="grid gap-4 md:grid-cols-3">
                            <div class="md:col-span-2">
                                <label class="block mb-2 text-text-primary">"Default Server Address"</label>
                                <input type="text" class=INPUT
                                    prop:value=move || text("defaultHost")
                                    on:input=move |e| save("defaultHost", event_target_value(&e).into())
                                    placeholder="play.example.com" />
                                <p class="text-xs text-text-muted mt-1">
                                    "Hostname or IP that the bot should use by default when checking Minecraft status."
                                </p>
                            </div>
                            <div>
                                <label class="block mb-2 text-text-primary">"Default Port"</label>
                                <input type="number" min="1" max="65535" class=INPUT
                                    prop:value=port
                                    on:input=move |e| {
                                        let input = event_target::<web_sys::HtmlInputElement>(&e);
                                        let typed = input.value().parse::<f64>().ok().filter(|n| *n != 0.0 && !n.is_nan());
                                        let value = typed.unwrap_or(25565.0).clamp(1.0, 65535.0);
                                        if input.value().parse::<f64>() != Ok(value) {
                                            input.set_value(&value.to_string());
                                        }
                                        save("defaultPort", if value.fract() == 0.0 { json!(value as i64) } else { json!(value) });
                                    }
                                    placeholder="25565" />
                                <p class="text-xs text-text-muted mt-1">
                                    "Port for your Minecraft server (default Java: 25565)."
                                </p>
                            </div>
                        </div>

                        <p class="text-xs text-text-muted">
                            "These defaults are used by Nodexity's built-in Discord bot when Discord integration is enabled and Nodexity is running."
                        </p>
                    </div>
                </div>

                <div class="system-card p-6 fade-in" style="animation-delay:0.15s">
                    <h2 class="text-lg font-semibold text-text-primary font-mono mb-4">
                        "Bot Features"
                    </h2>
                    <p class="text-xs text-text-muted font-mono mb-4">
                        "Turn individual commands and features on or off. This applies to all Discord servers where the bot is invited."
                    </p>
                    <div class="space-y-4 text-text-secondary font-mono text-sm">
                        <div class="grid gap-4 md:grid-cols-2">
                            {feature("enableHelp", "Help command", "Enable ", "help", " so users can see available commands.", "Enable help command")}
                            {feature("enablePing", "Ping command", "Allow users to test latency with ", "ping", ".", "Enable ping command")}
                            {feature("enableMcStatus", "Minecraft status", "Enable ", "mc-status", " to show Minecraft server info.", "Enable mc-status command")}
                            {feature("enableMcSet", "Change Minecraft server", "Allow admins to run ", "mc-set", " per Discord server.", "Enable mc-set command")}
                            {feature("enableSetPrefix", "Per-server prefixes", "Allow admins to run ", "set-prefix", " to change the command prefix.", "Enable set-prefix command")}
                            {feature("enableSetName", "Per-server nickname", "Allow admins to run ", "set-name", " to change the bot nickname.", "Enable set-name command")}
                            {feature("enableNxServers", "Nodexity servers list", "Enable ", "nx-servers", " to list Nodexity-managed servers.", "Enable nx-servers command")}
                            {cfg!(feature = "ark").then(|| view! {
                                <div class="flex items-center justify-between gap-4">
                                    <div>
                                        <span>"Include ARK servers"</span>
                                        <p class="text-xs text-text-muted">"Let people in your Discord servers use "<code>"ark-servers"</code>", "<code>"ark-status"</code>" and "<code>"ark-players"</code>". Off until you switch it on."</p>
                                    </div>
                                    <ToggleSwitch
                                        checked=Signal::derive(move || app.settings.with(|s| s["discordBot"]["features"]["includeArk"] == true))
                                        on_change=move |checked: bool| {
                                            let mut features: Map<String, Value> = get("features").as_object().cloned().unwrap_or_default();
                                            features.insert("includeArk".to_string(), checked.into());
                                            save("features", Value::Object(features));
                                        }
                                        label="Include ARK servers" />
                                </div>
                                <div class="md:col-span-2">
                                    <label class="block mb-2 text-text-primary">"Who may start, stop and restart ARK servers from Discord"</label>
                                    <input type="text" class=INPUT placeholder="Discord user IDs, separated by commas (empty: nobody)"
                                        prop:value=move || text("arkControlUsers")
                                        on:change=move |e| save("arkControlUsers", event_target_value(&e).into()) />
                                    <p class="text-xs text-text-muted mt-1">"These people need the Administrator permission in that Discord server as well. In Discord, turn on Developer Mode, right-click yourself and choose Copy User ID."</p>
                                </div>
                            })}
                        </div>
                    </div>
                </div>
            </div>
        </div>
    }
}
