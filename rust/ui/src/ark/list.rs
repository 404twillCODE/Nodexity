//! Your ARK servers: one dinosaur tile each, with Start and Open.
use super::art::Tile;
use super::model::{status_words, Ark, Route, Srv};
use leptos::prelude::*;
use serde_json::json;

fn short_game(s: &Srv) -> &'static str {
    if s.launch.game == "asa" { "Ascended" } else { "Evolved" }
}

#[component]
fn World(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let status = move || me().status;
    let open = move || ark.route.set(Route::Server(id.get_value()));
    view! {
        <div class=move || format!("world ark-world {}", match status().as_str() { "running" => "is-running", "starting" | "installing" | "stopping" => "is-starting", _ => "" })>
            <div class="world-open" role="button" tabindex="0" on:click=move |_| open()
                on:keydown=move |e| { if e.key() == "Enter" { open() } }>
                <Tile icon=Signal::derive(move || me().icon) color=Signal::derive(move || me().color) />
                <strong>{move || me().name}</strong>
                <span class="world-status">{move || status_words(&status())}</span>
            </div>
            <div class="world-facts">
                <div><b>{move || me().map_name}</b>"Map"</div>
                <div><b>{move || short_game(&me())}</b>"Game"</div>
            </div>
            <div class="world-actions">
                {move || {
                    let s = status();
                    match s.as_str() {
                        "running" | "starting" => view! {
                            <button class="pill" on:click=move |_| ark.act("stop", json!({ "id": id.get_value() }), None)>"Stop"</button>
                        }.into_any(),
                        "stopping" | "installing" => view! { <button class="pill is-waiting" disabled=true>{status_words(&s)}</button> }.into_any(),
                        "not-installed" => view! {
                            <button class="pill is-go" on:click=move |_| { ark.act("install", json!({ "id": id.get_value() }), None); open() }>"Install"</button>
                        }.into_any(),
                        _ => view! {
                            <button class="pill is-go" on:click=move |_| ark.act("start", json!({ "id": id.get_value() }), None)>"Start"</button>
                        }.into_any(),
                    }
                }}
                <button class="pill" on:click=move |_| open()>"Open"</button>
            </div>
            <Show when=move || me().error.is_some()>
                <div class="app-server-start-error">{move || me().error.unwrap_or_default()}</div>
            </Show>
        </div>
    }
}

#[component]
pub fn Home() -> impl IntoView {
    let ark = expect_context::<Ark>();
    let count = move || ark.servers.with(|s| s.len());
    let running = move || ark.servers.with(|s| s.iter().filter(|s| s.status == "running").count());
    view! {
        <section class="home ark-home">
            <div class="home-head">
                <div>
                    <h1>"ARK"</h1>
                    <p>{move || match (count(), running()) {
                        (0, _) => "No servers yet".to_string(),
                        (n, 0) => format!("{n} server{}", if n == 1 { "" } else { "s" }),
                        (n, r) => format!("{r} of {n} running"),
                    }}</p>
                </div>
                <div class="home-tools">
                    <button class="pill is-go" on:click=move |_| ark.creating.set(true)>"New server"</button>
                </div>
            </div>
            <Show when=move || ark.loaded.get() && count() == 0>
                <div class="system-card ark-empty">
                    <h2>"Make your first ARK server"</h2>
                    <p>"Pick a game, a map and a name. Nodexity downloads the server from Steam and sets it up."</p>
                    <ul>
                        {move || ark.games.get().into_iter().map(|g| view! {
                            <li class:is-off=!g.supported>
                                <b>{g.name.clone()}</b>
                                <span>{match &g.reason { Some(r) => r.clone(), None => format!("{} GB disk, {} GB memory or more", g.need_disk_gb, g.need_ram_gb) }}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                    <button class="btn-primary press" on:click=move |_| ark.creating.set(true)>"New server"</button>
                </div>
            </Show>
            <div class="worlds">
                <For each=move || ark.servers.get() key=|s| s.id.clone() children=move |s| view! { <World id=s.id.clone() /> } />
            </div>
        </section>
    }
}
