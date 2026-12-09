//! "Game settings": `server.properties` as a form.
use crate::{api, parts::ToggleSwitch, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Map, Value};

/// Key, label, input type, choices.
type Item = (String, String, &'static str, &'static [&'static str]);
type Group = (&'static str, &'static str, Vec<Item>);

const ADVANCED: [&str; 3] = ["Network & Slots", "Performance", "Access Control"];

fn item(key: &str, label: &str, kind: &'static str) -> Item {
    (key.into(), label.into(), kind, &[])
}

fn select(key: &str, label: &str, options: &'static [&'static str]) -> Item {
    (key.into(), label.into(), "select", options)
}

fn groups() -> Vec<Group> {
    vec![
        ("Network & Slots", "Ports and player limits", vec![
            item("server-port", "Server Port", "number"),
            item("max-players", "Max Players", "number"),
        ]),
        ("Performance", "World simulation settings", vec![
            item("view-distance", "View Distance", "number"),
            item("simulation-distance", "Simulation Distance", "number"),
        ]),
        ("Gameplay", "Difficulty and rules", vec![
            select("difficulty", "Difficulty", &["peaceful", "easy", "normal", "hard"]),
            select("gamemode", "Default Gamemode", &["survival", "creative", "adventure", "spectator"]),
            item("hardcore", "Hardcore", "checkbox"),
            item("pvp", "PvP", "checkbox"),
        ]),
        ("World Spawns", "Mob spawning rules", vec![
            item("spawn-monsters", "Spawn Monsters", "checkbox"),
            item("spawn-animals", "Spawn Animals", "checkbox"),
            item("spawn-npcs", "Spawn NPCs", "checkbox"),
        ]),
        ("Access Control", "Auth and whitelist", vec![
            item("online-mode", "Online Mode", "checkbox"),
            item("white-list", "Whitelist", "checkbox"),
            item("enforce-whitelist", "Enforce Whitelist", "checkbox"),
        ]),
        ("Messaging", "Server announcement", vec![item("motd", "MOTD (Message of the Day)", "text")]),
    ]
}

fn hint(key: &str) -> Option<&'static str> {
    Some(match key {
        "difficulty" => "How challenging mobs and survival feel.",
        "gamemode" => "The starting game mode for new players.",
        "hardcore" => "Players cannot respawn normally after dying.",
        "pvp" => "Allow players to damage each other.",
        "white-list" => "Only approved players can join. Add names with “whitelist add PlayerName” in the console.",
        "online-mode" => "Verify Minecraft accounts. Keep enabled for a normal Java server.",
        "view-distance" => "How far players can see, in chunks. Higher values use more resources.",
        "simulation-distance" => "How far the world stays active around players. Lower values reduce server work.",
        "server-port" => "The port used in your join address. Changing it also changes how players connect.",
        "max-players" => "The maximum number of players who can join at once.",
        "motd" => "The description players see in their Minecraft server list.",
        _ => return None,
    })
}

/// Minecraft 26.3 turned the whitelist on for new servers.
fn whitelists_by_default(version: &str) -> bool {
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u32>().ok());
    let major = parts.next().flatten();
    let minor = parts.next().flatten();
    major.zip(minor).is_some_and(|v| v >= (26, 3))
}

/// What Minecraft writes when it first makes the file. Only shown for keys it knows.
fn default_of(key: &str, version: &str) -> Option<&'static str> {
    Some(match key {
        "white-list" if whitelists_by_default(version) => "true",
        "server-port" => "25565",
        "max-players" => "20",
        "view-distance" | "simulation-distance" => "10",
        "difficulty" => "easy",
        "gamemode" => "survival",
        "hardcore" | "white-list" | "enforce-whitelist" => "false",
        "pvp" | "spawn-monsters" | "spawn-animals" | "spawn-npcs" | "online-mode" => "true",
        "motd" => "A Minecraft Server",
        _ => return None,
    })
}

/// Newer Minecraft made these game rules. A switch for one would do nothing, so it is only
/// shown when the file has it, or has not been filled in by the server yet.
fn gone(key: &str, file: &Map<String, Value>) -> bool {
    matches!(key, "pvp" | "spawn-monsters" | "spawn-animals" | "spawn-npcs")
        && !file.contains_key(key)
        && ["difficulty", "view-distance", "online-mode"].iter().all(|k| file.contains_key(*k))
}

/// Why a value cannot be saved. Only things no server could use are refused.
fn problem(key: &str, value: &str) -> Option<&'static str> {
    let number = value.trim().parse::<u32>();
    match key {
        "server-port" | "query.port" | "rcon.port" => {
            (!number.is_ok_and(|n| (1..=65535).contains(&n))).then_some("Enter a port from 1 to 65535.")
        }
        "max-players" | "view-distance" | "simulation-distance" => {
            number.is_err().then_some("Enter a whole number, 0 or more.")
        }
        _ => None,
    }
}

#[component]
pub fn ServerPropertiesEditor(server_name: String, version: String) -> impl IntoView {
    let app = use_app();
    let server = StoredValue::new(server_name);
    let version = StoredValue::new(version);
    let advanced = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let load_error = RwSignal::new(String::new());
    let properties = RwSignal::new(Map::<String, Value>::new());
    let loading = RwSignal::new(true);
    let saving = RwSignal::new(false);
    let changed = RwSignal::new(false);

    let load = move || {
        loading.set(true);
        load_error.set(String::new());
        let args = json!({ "serverName": server.get_value() });
        spawn_local(async move {
            let result = api::call::<Value>("get_server_properties", args).await
                .unwrap_or_else(|_| json!({ "success": false, "error": "Could not load game settings. Try again." }));
            if result["success"] == true {
                properties.try_set(result["properties"].as_object().cloned().unwrap_or_default());
                changed.try_set(false);
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty())
                    .unwrap_or("Server settings could not be loaded. Start the server once to generate them, then try again.");
                load_error.try_set(error.to_string());
            }
            loading.try_set(false);
        });
    };
    load();

    let stored = move |key: &str| properties.with_untracked(|p| p.get(key).and_then(Value::as_str).map(String::from));
    let invalid = Memo::new(move |_| {
        properties.with(|p| p.iter().any(|(key, value)| value.as_str().is_some_and(|v| problem(key, v).is_some())))
    });
    let change = move |key: String, value: String| {
        properties.update(|p| {
            p.insert(key, Value::String(value));
        });
        changed.set(true);
    };

    let save = move || {
        saving.set(true);
        let args = json!({ "serverName": server.get_value(), "properties": properties.get_untracked() });
        spawn_local(async move {
            let result = api::reply("update_server_properties", args).await;
            if result["success"] == true {
                changed.try_set(false);
                app.notify(Tone::Success, "Properties saved", "Restart the server for changes to take effect.");
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("Unable to save properties.");
                app.notify(Tone::Error, "Save failed", error);
            }
            saving.try_set(false);
        });
    };

    // Only changes when different fields should show, so typing keeps its field.
    let visible = Memo::new(move |_| {
        let mut all = groups();
        if advanced.get() {
            let known: Vec<String> = all.iter().flat_map(|g| g.2.iter().map(|i| i.0.clone())).collect();
            let mut other: Vec<String> = properties.with(|p| p.keys().filter(|k| !known.contains(k)).cloned().collect());
            other.sort();
            all.push((
                "Other server properties",
                "Additional settings from your server.properties file. Edit these only when you know what they do.",
                other.iter().map(|k| item(k, k, "text")).collect(),
            ));
        }
        let query = search.get().to_lowercase();
        all.into_iter()
            .filter(|g| advanced.get() || !ADVANCED.contains(&g.0))
            .map(|mut g| {
                g.2.retain(|(key, label, ..)| {
                    format!("{label} {key}").to_lowercase().contains(&query) && !properties.with(|p| gone(key, p))
                });
                g
            })
            .filter(|g| !g.2.is_empty())
            .collect::<Vec<Group>>()
    });

    let field = move |(key, label, kind, options): Item| {
        let id = format!("property-{key}");
        let help = hint(&key);
        let saved = stored(&key);
        let default = version.with_value(|v| default_of(&key, v));
        let start = saved.clone().or_else(|| default.map(String::from)).unwrap_or_default();
        // Only said for settings this server's file really has.
        let default_note = default.filter(|_| saved.is_some()).map(|d| match d {
            "true" => "Default: Enabled".to_string(),
            "false" => "Default: Disabled".to_string(),
            d => format!("Default: {d}"),
        });
        let own = StoredValue::new(key);
        let on_edit = move |value: String| change(own.get_value(), value);
        let control = match kind {
            "checkbox" => {
                let on = Signal::derive(move || {
                    properties.with(|p| match p.get(&own.get_value()) {
                        Some(v) => v == "true",
                        None => default == Some("true"),
                    })
                });
                view! {
                    <div class="flex items-center gap-3">
                        <ToggleSwitch checked=on on_change=move |checked: bool| on_edit(checked.to_string()) label=format!("{label} toggle") />
                        <span class="text-sm text-text-secondary font-mono">{move || if on.get() { "Enabled" } else { "Disabled" }}</span>
                    </div>
                }.into_any()
            }
            "select" => view! {
                <select id=id.clone() on:change=move |e| on_edit(event_target_value(&e)) class="select-custom w-full">
                    {options.iter().map(|&option| view! { <option value=option selected=option == start>{option}</option> }).collect_view()}
                </select>
            }.into_any(),
            _ => view! {
                <input id=id.clone() type=kind value=start.clone() on:input=move |e| on_edit(event_target_value(&e))
                    class="w-full bg-background-secondary border border-border px-4 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded" />
            }.into_any(),
        };
        view! {
            <div>
                <label for=id class="block text-xs font-semibold text-text-secondary font-mono mb-2 uppercase tracking-wider">{label}</label>
                {control}
                {help.map(|h| view! { <p class="setting-hint">{h}</p> })}
                {default_note.map(|d| view! { <p class="setting-hint">{d}</p> })}
                {move || {
                    let key = own.get_value();
                    let bad = properties.with(|p| p.get(&key).and_then(Value::as_str).and_then(|v| problem(&key, v)));
                    bad.map(|b| view! { <p class="text-xs text-red-400 font-mono mt-1" role="alert">{b}</p> })
                }}
            </div>
        }
    };

    let form = move || {
        let error = load_error.get();
        // The file is made by the server's first start; before that there is nothing to show yet.
        if error.contains("cannot find the file") || error.contains("No such file") || error.contains("(os error 2)") {
            return view! {
                <div class="app-server-start-error is-calm" role="status"><p>"Game settings appear after this server has started once. Start it, let it finish loading, then come back here."</p></div>
            }.into_any();
        }
        if !error.is_empty() {
            return view! {
                <div class="app-server-start-error" role="alert"><p>{error}</p><button on:click=move |_| load()>"Try again"</button></div>
            }.into_any();
        }
        view! {
            <div class="game-settings-toolbar">
                <input type="search" aria-label="Search game settings" placeholder="Find a setting…"
                    prop:value=move || search.get() on:input=move |e| search.set(event_target_value(&e)) />
                <button class="btn-secondary" aria-pressed=move || advanced.get().to_string() on:click=move |_| advanced.update(|a| *a = !*a)>
                    {move || if advanced.get() { "Hide advanced settings" } else { "Show advanced settings" }}
                </button>
            </div>
            {move || visible.with(Vec::is_empty).then(|| view! {
                <p class="text-text-secondary mb-4">"No matching settings. Try another search or show advanced settings."</p>
            })}
            <div class="grid gap-6 lg:grid-cols-2">
                {move || visible.get().into_iter().map(|(title, description, items)| view! {
                    <div class="system-card p-5">
                        <div class="mb-4">
                            <h3 class="text-sm font-semibold text-text-primary font-mono uppercase tracking-wider">{title}</h3>
                            <p class="text-xs text-text-muted font-mono mt-1">{description}</p>
                        </div>
                        <div class="grid gap-4">{items.into_iter().map(field).collect_view()}</div>
                    </div>
                }).collect_view()}
            </div>
        }.into_any()
    };

    move || if loading.get() {
        view! {
            <div class="h-full flex items-center justify-center">
                <div class="text-text-muted font-mono">"Loading properties..."</div>
            </div>
        }.into_any()
    } else {
        view! {
            <div class="h-full overflow-y-auto p-8 custom-scrollbar">
                <div class="max-w-3xl mx-auto">
                    <div class="mb-6 flex items-center justify-between">
                        <div>
                            <h2 class="text-xl font-semibold text-text-primary font-mono mb-2">"Game settings"</h2>
                            <p class="text-text-secondary font-mono text-sm">"Make the world yours. Save your changes, then restart the server to apply them."</p>
                        </div>
                        {move || changed.get().then(|| view! {
                            <button on:click=move |_| save() disabled=move || saving.get() || invalid.get()
                                title=move || if invalid.get() { "Fix the values marked in red first" } else { "" }
                                class="btn-primary disabled:opacity-50 press">
                                {move || if saving.get() { "Saving..." } else { "Save changes" }}
                            </button>
                        })}
                    </div>
                    {move || invalid.get().then(|| view! {
                        <p class="text-sm text-red-400 font-mono mb-4">"A value cannot be saved. Look for the red note (it may be under advanced settings)."</p>
                    })}
                    {form}
                </div>
            </div>
        }.into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_only_unusable_values() {
        for (key, value) in [("server-port", "0"), ("server-port", "70000"), ("server-port", ""), ("max-players", "-1"), ("view-distance", "ten")] {
            assert!(problem(key, value).is_some(), "{key}={value}");
        }
        for (key, value) in [("server-port", "25565"), ("max-players", "0"), ("view-distance", "64"), ("motd", "")] {
            assert!(problem(key, value).is_none(), "{key}={value}");
        }
    }

    #[test]
    fn hides_switches_newer_servers_no_longer_read() {
        let mut file = Map::new();
        assert!(!gone("pvp", &file));
        for key in ["difficulty", "view-distance", "online-mode"] {
            file.insert(key.into(), "x".into());
        }
        assert!(gone("pvp", &file) && !gone("hardcore", &file));
        file.insert("pvp".into(), "true".into());
        assert!(!gone("pvp", &file));
    }

    #[test]
    fn the_whitelist_default_follows_the_version() {
        for (version, on) in [("1.21.11", "false"), ("26.2", "false"), ("26.3", "true"), ("26.3.1", "true"), ("27.1", "true"), ("26w14a", "false"), ("", "false")] {
            assert_eq!(default_of("white-list", version), Some(on), "{version}");
        }
    }

    #[test]
    fn every_listed_setting_has_a_default_that_passes() {
        for (key, ..) in groups().into_iter().flat_map(|g| g.2) {
            let default = default_of(&key, "1.21.1").expect(&key);
            assert!(problem(&key, default).is_none(), "{key}");
        }
    }
}
