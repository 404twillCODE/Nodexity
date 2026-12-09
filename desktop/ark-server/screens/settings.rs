//! Settings: the server itself, the game's rates and rules, and the files as plain text.
use super::api::rpc;
use super::model::{Ark, Route};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Item {
    key: String,
    label: String,
    group: String,
    help: String,
    kind: String,
    default: String,
    value: String,
}

#[component]
fn Text(label: &'static str, value: RwSignal<String>, locked: Signal<bool>, #[prop(optional)] hint: &'static str, #[prop(optional)] narrow: bool) -> impl IntoView {
    view! {
        <label class=if narrow { "ark-field is-narrow" } else { "ark-field" }>
            <span>{label}</span>
            <input type="text" autocomplete="off" spellcheck="false" disabled=move || locked.get() prop:value=move || value.get() on:input=move |e| value.set(event_target_value(&e)) />
            {(!hint.is_empty()).then(|| view! { <small>{hint}</small> })}
        </label>
    }
}

/// One game setting: a number, a switch or text, with a way back to the default.
#[component]
fn Rule(it: Item, edits: RwSignal<Map<String, Value>>, locked: Signal<bool>) -> impl IntoView {
    let it = StoredValue::new(it);
    let current = move || it.with_value(|i| edits.with(|e| e.get(&i.key).and_then(|v| v.as_str().map(String::from))).unwrap_or_else(|| i.value.clone()));
    let changed = move || it.with_value(|i| edits.with(|e| e.contains_key(&i.key)));
    let off_default = move || it.with_value(|i| {
        let v = current();
        let same = match (v.parse::<f64>(), i.default.parse::<f64>()) { (Ok(a), Ok(b)) => a == b, _ => v.eq_ignore_ascii_case(&i.default) };
        !same
    });
    let set = move |v: String| it.with_value(|i| edits.update(|m| { m.insert(i.key.clone(), json!(v)); }));
    let is_bool = it.with_value(|i| i.kind == "bool");
    view! {
        <div class="ark-field" class:is-changed=changed title=it.with_value(|i| i.help.clone())>
            <span>{it.with_value(|i| i.label.clone())}</span>
            {if is_bool {
                view! { <button type="button" class="chip" disabled=move || locked.get() aria-pressed=move || current().eq_ignore_ascii_case("true").to_string()
                    on:click=move |_| set(if current().eq_ignore_ascii_case("true") { "False".into() } else { "True".into() })>
                    {move || if current().eq_ignore_ascii_case("true") { "On" } else { "Off" }}</button> }.into_any()
            } else {
                view! { <input type="text" inputmode="decimal" autocomplete="off" disabled=move || locked.get() prop:value=current on:input=move |e| set(event_target_value(&e)) /> }.into_any()
            }}
            <Show when=move || off_default() || changed()>
                <button type="button" class="ark-reset" title=move || format!("Back to {}", it.with_value(|i| i.default.clone())) disabled=move || locked.get()
                    on:click=move |_| set(it.with_value(|i| i.default.clone()))>"↺"</button>
            </Show>
        </div>
    }
}

#[component]
fn Switch(label: &'static str, value: RwSignal<bool>, locked: Signal<bool>) -> impl IntoView {
    view! {
        <div class="ark-field is-narrow">
            <span>{label}</span>
            <button type="button" class="chip" aria-pressed=move || value.get().to_string() disabled=move || locked.get() on:click=move |_| value.update(|v| *v = !*v)>
                {move || if value.get() { "On" } else { "Off" }}
            </button>
        </div>
    }
}

#[component]
pub fn Settings(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let locked = Signal::derive(move || matches!(me().status.as_str(), "running" | "starting" | "stopping" | "installing"));

    // The server box.
    let first = me();
    let name = RwSignal::new(first.name.clone());
    let session = RwSignal::new(first.launch.session_name.clone());
    let map = RwSignal::new(first.launch.map.clone());
    let players = RwSignal::new(first.launch.max_players.to_string());
    let join_pw = RwSignal::new(first.launch.server_password.clone());
    let admin_pw = RwSignal::new(first.launch.admin_password.clone());
    let port = RwSignal::new(first.launch.port.to_string());
    let query = RwSignal::new(first.launch.query_port.to_string());
    let rcon_port = RwSignal::new(first.launch.rcon_port.to_string());
    let rcon_on = RwSignal::new(first.launch.rcon_enabled);
    let battleye = RwSignal::new(first.launch.battleye);
    let extra = RwSignal::new(first.launch.extra.join(" "));
    let maps = move || ark.games.get().into_iter().find(|g| g.id == me().launch.game).map(|g| g.maps).unwrap_or_default();
    let save_server = move || {
        let num = |s: RwSignal<String>| s.get_untracked().trim().parse::<u64>().unwrap_or(0);
        let args = json!({ "id": id.get_value(), "name": name.get_untracked(), "sessionName": session.get_untracked(), "map": map.get_untracked(),
            "maxPlayers": num(players), "serverPassword": join_pw.get_untracked(), "adminPassword": admin_pw.get_untracked(),
            "port": num(port), "queryPort": num(query), "rconPort": num(rcon_port), "rconEnabled": rcon_on.get_untracked(),
            "battleye": battleye.get_untracked(), "extra": extra.get_untracked().split_whitespace().collect::<Vec<_>>() });
        ark.act("update", args, Some("Saved. It applies the next time the server starts."));
    };

    // The game's settings.
    let items = RwSignal::new(Vec::<Item>::new());
    let edits = RwSignal::new(Map::<String, Value>::new());
    let group = RwSignal::new("Rates".to_string());
    let reload = move || {
        let Some(idv) = id.try_get_value() else { return };
        spawn_local(async move {
            if let Ok(v) = rpc("settings", json!({ "id": idv })).await {
                if let Ok(list) = serde_json::from_value::<Vec<Item>>(v["items"].clone()) { let _ = items.try_set(list); }
            }
        });
    };
    reload();
    let groups = move || {
        let mut g: Vec<String> = vec![];
        for i in items.get() { if !g.contains(&i.group) { g.push(i.group); } }
        g
    };
    let save_rules = move || {
        let changes = edits.get_untracked();
        if changes.is_empty() { return; }
        spawn_local(async move {
            match rpc("settings_set", json!({ "id": id.get_value(), "changes": changes })).await {
                Ok(_) => { let _ = edits.try_set(Map::new()); reload(); ark.say("Saved", false); }
                Err(e) => ark.say(e, true),
            }
        });
    };

    // The files as text.
    let file = RwSignal::new("gameusersettings".to_string());
    let body = RwSignal::new(None::<String>);
    let open_file = move |f: &'static str| {
        file.set(f.to_string());
        spawn_local(async move {
            match rpc("ini_get", json!({ "id": id.get_value(), "file": f })).await {
                Ok(v) => { let _ = body.try_set(Some(v["text"].as_str().unwrap_or("").to_string())); }
                Err(e) => ark.say(e, true),
            }
        });
    };
    let save_file = move || spawn_local(async move {
        let text = body.get_untracked().unwrap_or_default();
        match rpc("ini_put", json!({ "id": id.get_value(), "file": file.get_untracked(), "text": text })).await {
            Ok(_) => { ark.say("File saved", false); reload(); }
            Err(e) => ark.say(e, true),
        }
    });

    // Removing.
    let confirm = RwSignal::new(false);
    let remove = move |files: bool| spawn_local(async move {
        match rpc("delete", json!({ "id": id.get_value(), "files": files })).await {
            Ok(_) => { ark.route.set(Route::Home); ark.refresh().await; ark.say("Server removed", false); }
            Err(e) => ark.say(e, true),
        }
    });

    view! {
        <div class="ark-settings custom-scrollbar">
            <Show when=move || locked.get()>
                <div class="create-note">"Stop the server to change settings. ARK rewrites its files while it shuts down and would undo them."</div>
            </Show>

            <section class="ark-card">
                <h2>"Server"</h2>
                <div class="ark-fields">
                    <Text label="Name in Nodexity" value=name locked=Signal::derive(|| false) />
                    <Text label="Name players see" value=session locked=locked />
                    <Text label="Players" value=players locked=locked narrow=true />
                    <Text label="Join password" value=join_pw locked=locked hint="Empty means open" />
                    <Text label="Admin password" value=admin_pw locked=locked hint="Used for the console" />
                </div>
                <div class="ark-field"><span>"Map"</span>
                    <div class="chips">
                        {move || maps().into_iter().map(|m| { let id = m.id.clone(); let p = { let id = id.clone(); move || map.get() == id };
                            view! { <button type="button" class="chip" disabled=move || locked.get() aria-pressed=move || p().to_string() on:click=move |_| map.set(id.clone())>{m.name.clone()}</button> } }).collect_view()}
                    </div>
                </div>
                <div class="ark-fields">
                    <Text label="Game port" value=port locked=locked narrow=true />
                    <Text label="Query port" value=query locked=locked narrow=true />
                    <Text label="Console port" value=rcon_port locked=locked narrow=true />
                    <Switch label="Remote console" value=rcon_on locked=locked />
                    <Switch label="BattlEye" value=battleye locked=locked />
                    <Text label="Extra launch switches" value=extra locked=locked hint="Like -NoTransferFromFiltering, separated by spaces" />
                </div>
                <p class="hint ark-line"><code>{move || me().launch_line}</code></p>
                <div class="ark-actions"><button class="pill is-go" on:click=move |_| save_server()>"Save"</button></div>
            </section>

            <section class="ark-card">
                <h2>"Game"</h2>
                <div class="chips ark-groups">
                    {move || groups().into_iter().map(|g| { let g2 = g.clone(); let p = { let g = g.clone(); move || group.get() == g };
                        view! { <button type="button" class="chip" aria-pressed=move || p().to_string() on:click=move |_| group.set(g2.clone())>{g}</button> } }).collect_view()}
                </div>
                <div class="ark-fields">
                    {move || items.get().into_iter().filter(|i| i.group == group.get()).map(|it| view! { <Rule it=it edits=edits locked=locked /> }).collect_view()}
                </div>
                <div class="ark-actions">
                    <button class="pill is-go" disabled=move || edits.with(|e| e.is_empty()) || locked.get() on:click=move |_| save_rules()>"Save changes"</button>
                    <Show when=move || edits.with(|e| !e.is_empty())><button class="pill" on:click=move |_| edits.set(Map::new())>"Discard"</button></Show>
                </div>
            </section>

            <section class="ark-card">
                <h2>"Files"</h2>
                <p class="hint">"For anything not listed above. Comments and unknown lines are kept exactly."</p>
                <div class="chips">
                    <button type="button" class="chip" aria-pressed=move || (file.get() == "gameusersettings" && body.with(|b| b.is_some())).to_string() on:click=move |_| open_file("gameusersettings")>"GameUserSettings.ini"</button>
                    <button type="button" class="chip" aria-pressed=move || (file.get() == "game" && body.with(|b| b.is_some())).to_string() on:click=move |_| open_file("game")>"Game.ini"</button>
                </div>
                <Show when=move || body.with(|b| b.is_some())>
                    <textarea class="ark-text custom-scrollbar" spellcheck="false" rows="14" disabled=move || locked.get()
                        prop:value=move || body.get().unwrap_or_default() on:input=move |e| body.set(Some(event_target_value(&e)))></textarea>
                    <div class="ark-actions"><button class="pill is-go" disabled=move || locked.get() on:click=move |_| save_file()>"Save file"</button></div>
                </Show>
            </section>

            <section class="ark-card ark-danger">
                <h2>"Remove"</h2>
                <Show when=move || confirm.get() fallback=move || view! { <button class="pill is-quiet" on:click=move |_| confirm.set(true)>"Remove this server"</button> }>
                    <p class="hint">"Keep the files to add the server again later, or delete everything including backups."</p>
                    <div class="ark-actions">
                        <button class="pill" on:click=move |_| remove(false)>"Remove, keep files"</button>
                        <button class="pill is-danger" on:click=move |_| remove(true)>"Delete everything"</button>
                        <button class="pill" on:click=move |_| confirm.set(false)>"Cancel"</button>
                    </div>
                </Show>
            </section>
        </div>
    }
}
