//! Create server: a name, a game, a map, a picture. Then it installs.
use super::api::{rpc, bytes_free};
use super::art::{tile_background, COLORS, DINOS};
use super::model::{Ark, GameInfo, Route};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[component]
pub fn CreateDialog() -> impl IntoView {
    let ark = expect_context::<Ark>();
    view! { <Show when=move || ark.creating.get()><Form /></Show> }
}

#[component]
fn Form() -> impl IntoView {
    let ark = expect_context::<Ark>();
    let name = RwSignal::new(String::new());
    let game = RwSignal::new(String::new());
    let map = RwSignal::new(String::new());
    let players = RwSignal::new(20u32);
    let icon = RwSignal::new("rex".to_string());
    let color = RwSignal::new("ember".to_string());
    let folder = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let more = RwSignal::new(false);
    let report = RwSignal::new(Value::Null);
    let busy = RwSignal::new(false);

    // The first game this computer can run is chosen at the start.
    Effect::new(move |_| {
        if game.with(|g| g.is_empty()) {
            let games = ark.games.get();
            if let Some(g) = games.iter().find(|g| g.id == "asa" && g.supported).or_else(|| games.iter().find(|g| g.supported)).or(games.first()) {
                game.set(g.id.clone());
            }
        }
    });
    let current = move || ark.games.get().into_iter().find(|g| g.id == game.get()).unwrap_or_default();
    // A new game has its own maps.
    Effect::new(move |_| {
        let g: GameInfo = current();
        if !g.maps.iter().any(|m| m.id == map.get_untracked()) {
            map.set(g.maps.first().map(|m| m.id.clone()).unwrap_or_default());
        }
    });
    // Disk and memory are checked as the choices change, so the answer is there before the click.
    Effect::new(move |_| {
        let (g, f) = (game.get(), folder.get());
        if g.is_empty() { return; }
        spawn_local(async move {
            if let Ok(r) = rpc("preflight", json!({ "game": g, "dir": f })).await { let _ = report.try_set(r); }
        });
    });

    let closing = RwSignal::new(false);
    // Closing plays a short fade first (at once with Reduce animations).
    let close = move || {
        if document().query_selector(".reduce-motion").ok().flatten().is_some() {
            ark.creating.set(false);
        } else if !closing.get_untracked() {
            closing.set(true);
            set_timeout(move || ark.creating.set(false), std::time::Duration::from_millis(180));
        }
    };
    let _escape = window_event_listener(leptos::ev::keydown, move |e| { if e.key() == "Escape" { close(); } });
    let can_go = move || !name.with(|n| n.trim().is_empty()) && !busy.get() && current().supported && report.with(|r| r["canInstall"] != false);
    let go = move || {
        if !can_go() { return; }
        busy.set(true);
        spawn_local(async move {
            let args = json!({ "name": name.get_untracked(), "game": game.get_untracked(), "map": map.get_untracked(),
                "maxPlayers": players.get_untracked(), "icon": icon.get_untracked(), "color": color.get_untracked(),
                "dir": folder.get_untracked(), "serverPassword": password.get_untracked() });
            match rpc("create", args).await {
                Ok(v) => {
                    let id = v["id"].as_str().unwrap_or("").to_string();
                    ark.refresh().await;
                    ark.creating.set(false);
                    ark.route.set(Route::Server(id.clone()));
                    // The install starts at once; a refusal (disk full, say) shows on the server's page.
                    if let Err(e) = super::api::rpc("install", json!({ "id": id })).await { ark.say(e, true); }
                    ark.refresh().await;
                }
                Err(e) => { let _ = busy.try_set(false); ark.say(e, true); }
            }
        });
    };
    let issues = move || report.with(|r| r["issues"].as_array().cloned().unwrap_or_default());
    view! {
        <div class="create-layer ark-create" class:is-closing=move || closing.get() role="dialog" aria-label="New ARK server">
            <div class="create-shade" on:click=move |_| close()></div>
            <div class="create">
                <header>
                    <h2>"New ARK server"</h2>
                    <button class="create-close" type="button" aria-label="Close" on:click=move |_| close()>"✕"</button>
                </header>
                <div class="create-body custom-scrollbar">
                    <label for="ark-name">"Name"</label>
                    <input id="ark-name" type="text" maxlength="60" placeholder="My ARK" prop:value=move || name.get()
                        on:input=move |e| name.set(event_target_value(&e))
                        on:keydown=move |e| { if e.key() == "Enter" { go() } } />
                    <label>"Game"</label>
                    <div class="chips">
                        {move || ark.games.get().into_iter().map(|g| {
                            let id = g.id.clone();
                            let pressed = { let id = id.clone(); move || game.get() == id };
                            view! {
                                <button type="button" class="chip" aria-pressed=move || pressed().to_string() disabled=!g.supported
                                    title=g.reason.clone().unwrap_or_default() on:click=move |_| game.set(id.clone())>{g.name.clone()}</button>
                            }
                        }).collect_view()}
                    </div>
                    <Show when=move || current().reason.is_some()>
                        <div class="create-note is-bad">{move || current().reason.unwrap_or_default()}</div>
                    </Show>
                    <label>"Map"</label>
                    <div class="chips">
                        {move || current().maps.into_iter().map(|m| {
                            let id = m.id.clone();
                            let pressed = { let id = id.clone(); move || map.get() == id };
                            view! { <button type="button" class="chip" aria-pressed=move || pressed().to_string() on:click=move |_| map.set(id.clone())>{m.name.clone()}</button> }
                        }).collect_view()}
                    </div>
                    <label>"Players " <b>{move || players.get()}</b></label>
                    <input class="create-range" type="range" min="2" max="100" prop:value=move || players.get().to_string()
                        style=move || format!("--fill: {}%", (players.get().saturating_sub(2)) * 100 / 98)
                        on:input=move |e| players.set(event_target_value(&e).parse().unwrap_or(20)) />
                    <label>"Picture"</label>
                    <div class="create-picture">
                        <span class="create-tile"><span class="server-icon ark-tile" style=move || tile_background(&color.get())>
                            <i class="ark-hill"></i><super::art::Dino icon=icon /></span></span>
                        <div style="flex:1">
                            <div class="icon-symbols ark-dinos">
                                {DINOS.iter().map(|(id, label)| {
                                    let id = id.to_string();
                                    let pressed = { let id = id.clone(); move || icon.get() == id };
                                    view! { <button type="button" title=*label aria-pressed=move || pressed().to_string() on:click=move |_| icon.set(id.clone())>
                                        <svg viewBox="0 0 64 64" class="ark-dino" inner_html=super::art::dino_svg(&id)></svg></button> }
                                }).collect_view()}
                            </div>
                            <div class="icon-colors ark-colors" style="margin-top:10px">
                                {COLORS.iter().map(|(id, label, top, bottom)| {
                                    let id = id.to_string();
                                    let pressed = { let id = id.clone(); move || color.get() == id };
                                    view! { <button type="button" title=*label aria-pressed=move || pressed().to_string()
                                        style=format!("background: linear-gradient(165deg, {top}, {bottom})") on:click=move |_| color.set(id.clone())></button> }
                                }).collect_view()}
                            </div>
                        </div>
                    </div>
                    <button type="button" class="chip is-quiet is-wide" on:click=move |_| more.update(|m| *m = !*m)>{move || if more.get() { "Fewer options" } else { "More options" }}</button>
                    <Show when=move || more.get()>
                        <div class="create-custom">
                            <label>"Install folder (empty to let Nodexity choose)"</label>
                            <input type="text" placeholder="A folder with plenty of space" prop:value=move || folder.get() on:input=move |e| folder.set(event_target_value(&e)) />
                            <label>"Password to join (optional)"</label>
                            <input type="text" maxlength="40" prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e)) />
                        </div>
                    </Show>
                    {move || issues().into_iter().map(|i| {
                        let bad = i["level"] == "bad";
                        view! { <div class=if bad { "create-note is-bad" } else { "create-note" }>{i["text"].as_str().unwrap_or("").to_string()}</div> }
                    }).collect_view()}
                    <Show when=move || report.with(|r| r["freeDiskGb"].is_number())>
                        <p class="create-hint">{move || report.with(|r| format!("{} GB free on that drive. This game needs about {} GB.", bytes_free(&r["freeDiskGb"]), r["needDiskGb"]))}</p>
                    </Show>
                    <p class="create-hint">"Steam's server files and SteamCMD are downloaded straight from Valve with an anonymous login, and are subject to Steam's terms. Nodexity does not include or share any game files."</p>
                </div>
                <footer>
                    <button type="button" class="create-link" on:click=move |_| close()>"Cancel"</button>
                    <button type="button" class="create-go" disabled=move || !can_go() on:click=move |_| go()>
                        {move || if busy.get() { "Creating…" } else { "Create and install" }}
                    </button>
                </footer>
            </div>
        </div>
    }
}
