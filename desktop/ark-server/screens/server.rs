//! One server: banner with Start and Stop, then Overview, Settings, Mods, Backups and Network.
use super::api::{bytes, bytes_free, copy_text, every, rpc, uptime};
use super::art::Tile;
use super::model::{status_class, status_words, Ark};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Settings,
    Mods,
    Backups,
    Network,
}

const TABS: [(Tab, &str); 5] = [(Tab::Overview, "Overview"), (Tab::Settings, "Settings"), (Tab::Mods, "Mods"), (Tab::Backups, "Backups"), (Tab::Network, "Network")];

#[component]
pub fn ServerPage(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let tab = RwSignal::new(Tab::Overview);
    let me = move || id.with_value(|id| ark.server(id));
    // The server list refreshes slowly on its own; while a page is open it follows more closely.
    every(1500, move || async move { ark.refresh().await });
    view! {
        <Show when=move || me().is_some() fallback=move || view! { <div class="home"><p class="hint">"That server is gone."</p></div> }>
            <div class="app-server-detail ark-detail" class:is-small=move || tab.get() != Tab::Overview>
                <nav class="server-tabs" aria-label="Server sections">
                    {TABS.iter().map(|(t, label)| {
                        let t = *t;
                        view! { <button type="button" aria-pressed=move || (tab.get() == t).to_string() on:click=move |_| tab.set(t)>{*label}</button> }
                    }).collect_view()}
                </nav>
                <Banner id=id.get_value() />
                <div class="tab-host">
                    {move || match tab.get() {
                        Tab::Overview => view! { <Overview id=id.get_value() /> }.into_any(),
                        Tab::Settings => view! { <div class="tab-view is-card ark-tab"><super::settings::Settings id=id.get_value() /></div> }.into_any(),
                        Tab::Mods => view! { <div class="tab-view is-card ark-tab"><super::mods::Mods id=id.get_value() /></div> }.into_any(),
                        Tab::Backups => view! { <div class="tab-view is-card ark-tab"><super::backups::Backups id=id.get_value() /></div> }.into_any(),
                        Tab::Network => view! { <div class="tab-view is-card ark-tab"><super::net::Network id=id.get_value() /></div> }.into_any(),
                    }}
                </div>
            </div>
        </Show>
    }
}

#[component]
fn Banner(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let status = move || me().status;
    let call = move |name: &'static str| ark.act(name, json!({ "id": id.get_value() }), None);
    view! {
        <header class="banner">
            <div class="banner-text">
                <div class=move || format!("banner-state {}", status_class(&status()))>
                    <i></i>
                    <span>{move || format!("{} · {}", status_words(&status()), me().game_name)}</span>
                </div>
                <h1>{move || me().name}</h1>
                <div class="banner-actions">
                    {move || match status().as_str() {
                        "stopped" => view! { <button class="pill is-go" on:click=move |_| call("start")>"Start"</button> }.into_any(),
                        "starting" => view! { <button class="pill" on:click=move |_| call("stop")>"Cancel start"</button> }.into_any(),
                        "running" => view! {
                            <button class="pill" on:click=move |_| call("stop")>"Stop"</button>
                            <button class="pill" on:click=move |_| call("restart")>"Restart"</button>
                        }.into_any(),
                        "stopping" => view! {
                            <button class="pill is-waiting" disabled=true>"Saving and stopping"</button>
                            <button class="pill is-quiet" on:click=move |_| call("kill")>"Force stop"</button>
                        }.into_any(),
                        "not-installed" => view! { <button class="pill is-go" on:click=move |_| call("install")>"Install"</button> }.into_any(),
                        _ => ().into_any(),
                    }}
                    {move || (status() == "stopped").then(|| view! { <button class="pill" title="Download the newest server files" on:click=move |_| call("install")>"Update"</button> })}
                </div>
                <Show when=move || me().error.is_some()>
                    <div class="app-server-start-error ark-error">{move || me().error.unwrap_or_default()}</div>
                </Show>
            </div>
            <div class="banner-icon-wrap"><span class="banner-icon" role="img" aria-label="Server picture">
                <Tile icon=Signal::derive(move || me().icon) color=Signal::derive(move || me().color) /></span></div>
        </header>
    }
}

// ---- overview ----

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct LogLine {
    time: String,
    text: String,
    kind: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Person {
    name: String,
    id: String,
}

#[component]
fn Spark(#[prop(into)] values: Signal<Vec<f32>>, #[prop(optional)] max: Option<f32>) -> impl IntoView {
    view! {
        <svg class="ark-spark spark" viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true">
            {move || {
                let v = values.get();
                if v.len() < 2 { return ().into_any(); }
                let top = max.unwrap_or_else(|| v.iter().cloned().fold(1.0, f32::max) * 1.15);
                let step = 100.0 / (v.len() as f32 - 1.0);
                let pts: Vec<String> = v.iter().enumerate().map(|(i, y)| format!("{:.1},{:.1}", i as f32 * step, 29.0 - (y / top).clamp(0.0, 1.0) * 27.0)).collect();
                let line = pts.join(" ");
                view! {
                    <polygon points=format!("0,30 {line} 100,30") class="ark-spark-fill" />
                    <polyline points=line class="ark-spark-line" vector-effect="non-scaling-stroke" />
                }.into_any()
            }}
        </svg>
    }
}

#[component]
fn Overview(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let status = Memo::new(move |_| me().status);
    view! {
        <div class="tab-view is-overview ark-overview custom-scrollbar">
            {move || match status.get().as_str() {
                "not-installed" | "installing" => view! { <InstallCard id=id.get_value() /> }.into_any(),
                _ => view! { <Board id=id.get_value() /> }.into_any(),
            }}
        </div>
    }
}

#[component]
fn InstallCard(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let state = RwSignal::new(Value::Null);
    every(1000, move || async move {
        if let Ok(v) = rpc("install_state", json!({ "id": id.get_value() })).await { let _ = state.try_set(v); }
    });
    let installing = move || me().status == "installing";
    let report = RwSignal::new(Value::Null);
    spawn_local(async move {
        if let Ok(r) = rpc("preflight", json!({ "id": id.get_value() })).await { let _ = report.try_set(r); }
    });
    let blocked = move || report.with(|r| r["canInstall"] == false);
    let pct = move || state.with(|s| s["percent"].as_f64().unwrap_or(0.0));
    let error = move || state.with(|s| s["error"].as_str().map(String::from));
    view! {
        <div class="panel ark-install">
            <header><h2>{move || match (installing(), me().installed) { (true, true) => "Updating", (true, false) => "Installing", (false, _) => "Install" }}</h2></header>
            <div class="panel-body">
                <Show when=installing fallback=move || view! {
                    <p class="ark-lead">"The server files are not on this computer yet."</p>
                    <p class="hint">{move || format!("{} downloads about {} GB from Steam. Keep the window open, it can take a while.", me().game_name, report.with(|r| r["needDiskGb"].as_u64().unwrap_or(30)))}</p>
                    <Show when=move || report.with(|r| r["freeDiskGb"].is_number())>
                        <p class="hint">{move || report.with(|r| format!("{} GB free on that drive.", bytes_free(&r["freeDiskGb"])))}</p>
                    </Show>
                    {move || report.with(|r| r["issues"].as_array().cloned().unwrap_or_default()).into_iter().map(|i| {
                        let bad = i["level"] == "bad";
                        view! { <div class=if bad { "create-note is-bad" } else { "create-note" }>{i["text"].as_str().unwrap_or("").to_string()}</div> }
                    }).collect_view()}
                    {move || error().map(|e| view! { <div class="create-note is-bad">{e}</div> })}
                    <div class="banner-actions">
                        <button class="pill is-go" disabled=blocked on:click=move |_| ark.act("install", json!({ "id": id.get_value() }), None)>{move || if error().is_some() { "Try again" } else { "Install" }}</button>
                    </div>
                }>
                    <div class="ark-lead">{move || state.with(|s| s["phase"].as_str().unwrap_or("Starting").to_string())}</div>
                    <div class="ark-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=move || pct().round().to_string()>
                        <i style=move || format!("width: {:.1}%", pct())></i>
                    </div>
                    <div class="hint">{move || state.with(|s| {
                        let (d, t) = (s["doneBytes"].as_u64().unwrap_or(0), s["totalBytes"].as_u64().unwrap_or(0));
                        if t > 0 { format!("{:.0}%  ·  {} of {}", s["percent"].as_f64().unwrap_or(0.0), bytes(d), bytes(t)) } else { "Getting ready".to_string() }
                    })}</div>
                    <div class="mini-log ark-install-log">
                        {move || state.with(|s| s["log"].as_array().cloned().unwrap_or_default()).into_iter().map(|l| view! { <div>{l.as_str().unwrap_or("").to_string()}</div> }).collect_view()}
                    </div>
                    <div class="banner-actions">
                        <button class="pill is-quiet" on:click=move |_| ark.act("cancel_install", json!({ "id": id.get_value() }), Some("Cancelling"))>"Cancel"</button>
                    </div>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn Board(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let running = move || me().status == "running";
    let cpu = RwSignal::new(Vec::<f32>::new());
    let ram = RwSignal::new(Vec::<f32>::new());
    let uptime_s = RwSignal::new(0u64);
    let people = RwSignal::new(Vec::<Person>::new());
    let lines = RwSignal::new(Vec::<LogLine>::new());
    let offset = RwSignal::new(None::<u64>);

    every(3000, move || async move {
        if !matches!(me().status.as_str(), "running" | "starting" | "stopping") { return; }
        if let Ok(v) = rpc("stats", json!({ "id": id.get_value() })).await {
            let s = &v["stats"];
            if s["running"] == true {
                // The page may have been left during the call, so every write is a try.
                let push = |sig: RwSignal<Vec<f32>>, x: f32| { let _ = sig.try_update(|h| { h.push(x); if h.len() > 40 { h.remove(0); } }); };
                push(cpu, s["cpu"].as_f64().unwrap_or(0.0) as f32);
                push(ram, s["ramMb"].as_f64().unwrap_or(0.0) as f32);
                let _ = uptime_s.try_set(s["uptime"].as_u64().unwrap_or(0));
            }
        }
    });
    every(6000, move || async move {
        if me().status != "running" { if !people.with_untracked(|p| p.is_empty()) { people.set(vec![]); } return; }
        match rpc("players", json!({ "id": id.get_value() })).await {
            Ok(v) => { let _ = people.try_set(v["players"].as_array().cloned().unwrap_or_default().iter()
                .map(|p| Person { name: p["name"].as_str().unwrap_or("").into(), id: p["id"].as_str().unwrap_or("").into() }).collect()); }
            Err(_) => {}
        }
    });
    every(1500, move || async move {
        if let Ok(v) = rpc("logs", json!({ "id": id.get_value(), "offset": offset.get_untracked() })).await {
            if let Some(next) = v["offset"].as_u64() { let _ = offset.try_set(Some(next)); }
            let fresh: Vec<LogLine> = serde_json::from_value(v["lines"].clone()).unwrap_or_default();
            if !fresh.is_empty() {
                let _ = lines.try_update(|l| { l.extend(fresh); let n = l.len(); if n > 500 { l.drain(..n - 500); } });
            }
        }
    });

    view! {
        <div class="ark-board">
            <section class="panel ark-p-players" data-panel="players">
                <header><h2>"Players"</h2></header>
                <div class="panel-body">
                    <p class="big">{move || people.with(|p| p.len())}<small>{move || format!("of {}", me().launch.max_players)}</small></p>
                    <Show when=running fallback=|| view! { <p class="hint">"Counts while the server runs"</p> }>
                        <p class="hint">{move || if people.with(|p| p.is_empty()) { "Nobody on right now" } else { "Online now" }}</p>
                    </Show>
                </div>
            </section>
            <section class="panel ark-p-cpu">
                <header><h2>"Processor"</h2></header>
                <div class="panel-body">
                    <p class="big">{move || format!("{:.0}", cpu.with(|c| c.last().copied().unwrap_or(0.0)))}<small>"%"</small></p>
                    <Spark values=cpu max=100.0 />
                </div>
            </section>
            <section class="panel ark-p-ram">
                <header><h2>"Memory"</h2></header>
                <div class="panel-body">
                    <p class="big">{move || format!("{:.1}", ram.with(|c| c.last().copied().unwrap_or(0.0)) / 1024.0)}<small>"GB"</small></p>
                    <Spark values=ram />
                </div>
            </section>
            <section class="panel ark-p-facts">
                <header><h2>"This server"</h2></header>
                <div class="panel-body">
                    <dl class="facts">
                        <div><dt>"Up for"</dt><dd>{move || if running() { uptime(uptime_s.get()) } else { "–".into() }}</dd></div>
                        <div><dt>"Map"</dt><dd>{move || me().map_name}</dd></div>
                        <div><dt>"Mods"</dt><dd>{move || me().launch.mods.len()}</dd></div>
                        <div><dt>"Cluster"</dt><dd>{move || me().launch.cluster_id.unwrap_or_else(|| "none".into())}</dd></div>
                    </dl>
                </div>
            </section>
            <Console id=id.get_value() lines=lines />
            <PlayerList id=id.get_value() people=people />
        </div>
    }
}

const SHORTCUTS: [(&str, &str); 4] = [("Save world", "SaveWorld"), ("Players", "ListPlayers"), ("Morning", "settimeofday 06:00"), ("Clear wild dinos", "DestroyWildDinos")];

#[component]
fn Console(id: String, lines: RwSignal<Vec<LogLine>>) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let running = move || me().status == "running";
    let input = RwSignal::new(String::new());
    let log = NodeRef::<leptos::html::Div>::new();
    // Stay at the bottom unless the reader scrolled up.
    Effect::new(move |_| {
        lines.track();
        if let Some(el) = log.get() {
            if el.scroll_height() - el.scroll_top() - el.client_height() < 160 { el.set_scroll_top(el.scroll_height()); }
        }
    });
    let push = move |kind: &str, text: String| { let _ = lines.try_update(|l| l.push(LogLine { time: String::new(), text, kind: kind.into() })); };
    let send = move |cmd: String| {
        let cmd = cmd.trim().to_string();
        if cmd.is_empty() { return; }
        push("command", format!("> {cmd}"));
        spawn_local(async move {
            match rpc("command", json!({ "id": id.get_value(), "command": cmd })).await {
                Ok(v) => {
                    let reply = v["reply"].as_str().unwrap_or("").to_string();
                    for l in reply.lines().filter(|l| !l.trim().is_empty()) { push("reply", l.to_string()); }
                }
                Err(e) => push("error", e),
            }
        });
    };
    view! {
        <section class="panel ark-p-console" data-panel="console">
            <header><h2>"Console"</h2></header>
            <div class="panel-body">
                <div class="mini-log custom-scrollbar" node_ref=log>
                    {move || lines.get().into_iter().map(|l| {
                        let class = match l.kind.as_str() { "player" => "is-player", "error" => "is-error", "warning" => "is-warning", "command" => "is-command", "reply" => "is-reply", _ => "" };
                        view! { <div class=class><time>{l.time.clone()}</time>{l.text.clone()}</div> }
                    }).collect_view()}
                    <Show when=move || lines.with(|l| l.is_empty())><div class="hint">"Nothing yet. The server's messages show here."</div></Show>
                </div>
                <div class="console-shortcuts ark-shortcuts">
                    {SHORTCUTS.iter().map(|(label, cmd)| view! {
                        <button type="button" disabled=move || !running() on:click=move |_| send(cmd.to_string())>{*label}</button>
                    }).collect_view()}
                </div>
                <form class="mini-command" on:submit=move |e| { e.prevent_default(); send(input.get_untracked()); input.set(String::new()); }>
                    <input type="text" autocomplete="off" spellcheck="false" disabled=move || !running()
                        placeholder=move || if running() { "Type a command, like  Broadcast Hello" } else { "Start the server to type commands" }
                        prop:value=move || input.get() on:input=move |e| input.set(event_target_value(&e)) />
                </form>
            </div>
        </section>
    }
}

#[component]
fn PlayerList(id: String, people: RwSignal<Vec<Person>>) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let picked = RwSignal::new(None::<Person>);
    let by_id = RwSignal::new(String::new());
    let run = move |cmd: String| {
        let id = id.get_value();
        spawn_local(async move {
            match rpc("command", json!({ "id": id, "command": cmd })).await {
                Ok(v) => ark.say(v["reply"].as_str().filter(|r| !r.is_empty()).unwrap_or("Done").to_string(), false),
                Err(e) => ark.say(e, true),
            }
        });
    };
    view! {
        <section class="panel ark-p-people" data-panel="players">
            <header><h2>"Online"</h2></header>
            <div class="panel-body">
                <div class="names">
                    {move || people.get().into_iter().map(|p| {
                        let (a, b) = (p.clone(), p.clone());
                        let on = move || picked.with(|x| x.as_ref() == Some(&a));
                        view! { <button type="button" aria-pressed=move || on().to_string() on:click=move |_| picked.set(Some(b.clone()))>
                            <i class="ark-face"></i>{p.name.clone()}</button> }
                    }).collect_view()}
                    <Show when=move || people.with(|p| p.is_empty())><span class="hint">"No one is online."</span></Show>
                </div>
                <div class="player-actions ark-by-id">
                    <input type="text" inputmode="numeric" placeholder="Steam ID" title="For someone who is offline" aria-label="Steam ID"
                        prop:value=move || by_id.get() on:input=move |e| by_id.set(event_target_value(&e)) />
                    {[("Whitelist", "AllowPlayerToJoinNoCheck"), ("Remove", "DisallowPlayerToJoinNoCheck"), ("Ban", "BanPlayer"), ("Unban", "UnbanPlayer")].into_iter().map(|(label, cmd)| view! {
                        <button type="button" on:click=move |_| {
                            let v = by_id.get_untracked();
                            let v = v.trim();
                            if v.is_empty() || !v.chars().all(|c| c.is_ascii_digit()) { ark.say("Type the player's Steam ID (numbers only).".to_string(), true); return; }
                            run(format!("{cmd} {v}"));
                        }>{label}</button>
                    }).collect_view()}
                </div>
                {move || picked.get().map(|p| {
                    let (k, b, c, w) = (p.id.clone(), p.id.clone(), p.id.clone(), p.id.clone());
                    view! {
                        <div class="player-actions">
                            <header><span>{p.name.clone()}</span><button type="button" aria-label="Close" on:click=move |_| picked.set(None)>"Done"</button></header>
                            <button type="button" on:click=move |_| copy_text(&c)>"Copy ID"</button>
                            <button type="button" class="is-danger" on:click=move |_| run(format!("KickPlayer {k}"))>"Kick"</button>
                            <button type="button" class="is-danger" on:click=move |_| run(format!("BanPlayer {b}"))>"Ban"</button>
                            <button type="button" on:click=move |_| run(format!("AllowPlayerToJoinNoCheck {w}"))>"Whitelist"</button>
                        </div>
                    }
                })}
            </div>
        </section>
    }
}
