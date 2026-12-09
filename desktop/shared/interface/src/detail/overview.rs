//! The overview tab: panels you can move, resize, close and add back.
use super::{Detail, Tab};
use crate::{graph::Spark, layout::{self, Panel}, look::Address, state::{use_app, App}};
use leptos::{html, prelude::*};
use serde_json::json;
use wasm_bindgen::JsCast;

/// Minutes of history the graphs can show.
pub const GRAPH_MINUTES: [u64; 4] = [1, 5, 15, 30];
/// Where the layout is kept in the app's settings.
const SAVED: &str = "serverPanels";

#[derive(Clone, Copy)]
struct Board {
    app: App,
    panels: RwSignal<Vec<Panel>>,
    grid: NodeRef<html::Div>,
    /// The panel being moved, and the one it would trade places with.
    moving: RwSignal<Option<&'static str>>,
    /// Where the moved panel was picked up, and how far it has gone.
    grab: StoredValue<(i32, i32)>,
    shift: RwSignal<(i32, i32)>,
    over: RwSignal<Option<&'static str>>,
    /// The panel being resized, with its top left corner.
    sizing: StoredValue<Option<(&'static str, f64, f64)>>,
}

impl Board {
    fn keep(self) {
        self.app.save_settings(json!({ SAVED: layout::save(&self.panels.get_untracked()) }));
    }
}

/// The panel under the pointer.
fn panel_at(x: f64, y: f64) -> Option<&'static str> {
    let under = document().element_from_point(x as f32, y as f32)?;
    let id = under.closest("[data-panel]").ok().flatten()?.get_attribute("data-panel")?;
    layout::PANELS.iter().map(|p| p.0).find(|known| *known == id)
}

fn number(value: String, unit: String) -> impl IntoView {
    view! { <p class="big">{value}<small>{unit}</small></p> }
}

fn graph_minutes(app: App) -> u64 {
    app.settings.with(|s| s["graphMinutes"].as_u64()).filter(|m| GRAPH_MINUTES.contains(m)).unwrap_or(5)
}

/// The usual operator commands for one player.
fn player_actions(d: Detail, name: String, chosen: RwSignal<Option<String>>) -> impl IntoView {
    // Ban and kick are asked twice.
    let sure = RwSignal::new("");
    let name = StoredValue::new(name);
    let run = move |command: &'static str| {
        let line = command.replace('@', &name.get_value());
        let server_name = d.name.get_value();
        leptos::task::spawn_local(async move {
            let _ = crate::api::reply("send_server_command", json!({ "serverName": server_name, "command": line })).await;
        });
    };
    let button = move |label: &'static str, command: &'static str| view! {
        <button type="button" on:click=move |_| run(command)>{label}</button>
    };
    let twice = move |label: &'static str, command: &'static str| view! {
        <button type="button" class="is-danger" on:click=move |_| {
            if sure.get_untracked() == label {
                run(command);
                chosen.set(None);
            } else {
                sure.set(label);
            }
        }>{move || if sure.get() == label { "Sure?" } else { label }}</button>
    };
    view! {
        <div class="player-actions" role="group">
            <header><strong>{name.get_value()}</strong><button type="button" aria-label="Close" on:click=move |_| chosen.set(None)>"✕"</button></header>
            {button("Make op", "op @")}
            {button("Remove op", "deop @")}
            {button("Whitelist", "whitelist add @")}
            {button("Survival", "gamemode survival @")}
            {button("Creative", "gamemode creative @")}
            {button("Spectator", "gamemode spectator @")}
            {twice("Kick", "kick @")}
            {twice("Ban", "ban @")}
        </div>
    }
}

fn body(d: Detail, id: &'static str) -> AnyView {
    let app = use_context::<App>();
    let range = Signal::derive(move || app.map_or(5, graph_minutes) as f64 * 60.0);
    let times = Signal::derive(move || d.usage_history.with(|h| h.iter().map(|s| s.0).collect::<Vec<_>>()));
    match id {
        "cpu" => {
            let values = Signal::derive(move || d.usage_history.with(|h| h.iter().map(|s| s.1).collect::<Vec<_>>()));
            view! {
                {move || match d.usage.get() {
                    Some(u) => number(if u.cpu < 10.0 { format!("{:.1}", u.cpu) } else { format!("{:.0}", u.cpu) }, d.cores.get().map_or("%".into(), |n| format!("% of {n} cores"))).into_any(),
                    None => number("–".into(), idle(d)).into_any(),
                }}
                <Spark values=values timestamps=times time_range_seconds=range max=Signal::derive(|| 100.0) floor=2.0 color="#5ee08a" />
            }.into_any()
        }
        "memory" => {
            let values = Signal::derive(move || d.usage_history.with(|h| h.iter().map(|s| s.2).collect::<Vec<_>>()));
            let given = move || d.with_server(|s| s.ram_gb).filter(|g| *g > 0.0).unwrap_or(4.0);
            let max = Signal::derive(move || given() * 1024.0);
            view! {
                {move || match d.usage.get() {
                    Some(u) => number(format!("{:.1}", u.ram_mb / 1024.0), format!("of {} GB", given())).into_any(),
                    None => number("–".into(), format!("of {} GB", given())).into_any(),
                }}
                <Spark values=values timestamps=times time_range_seconds=range max=max floor=64.0 color="#8b7cff" />
            }.into_any()
        }
        "players" => {
            // The server's own list; join lines cover the moment before it first answers.
            let names = Memo::new(move |_| {
                let listed = d.player_names.get();
                let mut all = if listed.is_empty() { d.story.get().online } else { listed };
                // Never a chat line mistaken for a name: these end up in commands.
                all.retain(|n| n.len() <= 32 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.'));
                all
            });
            let chosen = RwSignal::new(None::<String>);
            view! {
                {move || match d.players.get() {
                    Some((online, max)) => number(format!("{online}"), format!("of {max}")).into_any(),
                    None => number("–".into(), idle(d)).into_any(),
                }}
                <div class="names">
                    {move || (d.running.get() && d.players.get().map_or(true, |p| p.0 > 0.0)).then(|| names.get().into_iter().map(|n| {
                        let hue = n.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into())) % 360;
                        let (mine, pick) = (n.clone(), n.clone());
                        view! {
                            <button type="button" aria-pressed=move || chosen.with(|c| c.as_ref() == Some(&mine)).to_string()
                                on:click=move |_| chosen.update(|c| *c = (c.as_ref() != Some(&pick)).then(|| pick.clone()))>
                                <i style=format!("background: hsl({hue} 60% 58%)")></i>{n}
                            </button>
                        }
                    }).collect_view())}
                </div>
                {move || chosen.get().filter(|_| d.running.get()).map(|name| player_actions(d, name, chosen))}
                {move || (d.running.get() && names.with(|n| !n.is_empty()) && chosen.with(Option::is_none))
                    .then(|| view! { <p class="hint">"Click a player for admin controls."</p> })}
            }.into_any()
        }
        "console" => console(d).into_any(),
        "activity" => {
            let events = Memo::new(move |_| d.story.get().events);
            view! {
                <ul class="events">
                    {move || events.get().into_iter().map(|(time, what)| {
                        let kind = if what.ends_with("joined") || what.ends_with("left") { "is-player" }
                            else if what.contains("behind") { "is-warning" }
                            else if what == "World saved" || what == "Ready to join" { "is-good" }
                            else { "is-server" };
                        view! { <li class=kind><i></i><span>{what}</span><time>{short(&time)}</time></li> }
                    }).collect_view()}
                </ul>
                {move || events.with(Vec::is_empty).then(|| view! { <p class="hint">"Joins, saves and starts from the console show up here."</p> })}
            }.into_any()
        }
        "join" => view! {
            <div class="join">
                <p>{move || format!("In Minecraft Java {}, choose Multiplayer → Add Server and paste the address.", d.with_server(|s| s.version.clone()))}</p>
                <Address server=Signal::derive(move || d.server.get()) local=d.local_address />
                <p class="hint">"On this computer you can also use localhost:" {move || d.with_server(|s| s.port)} ". The local address works for people on your network."</p>
            </div>
        }.into_any(),
        _ => view! {
            <dl class="facts">
                <div><dt>"Version"</dt><dd>{move || d.with_server(|s| s.version.clone())}</dd></div>
                <div><dt>"Type"</dt><dd>{move || d.with_server(|s| s.server_type.clone().unwrap_or_default())}</dd></div>
                <div><dt>"Port"</dt><dd>{move || d.with_server(|s| s.port)}</dd></div>
            </dl>
            <button type="button" class="link" on:click=move |_| d.tab.set(Tab::Properties)>"Change game settings →"</button>
        }.into_any(),
    }
}

/// "7:24:21 PM" as "7:24 PM".
fn short(time: &str) -> String {
    if time.len() == 5 {
        return time.to_string();
    }
    let Some((clock, after)) = time.split_once(' ') else {
        return time.rsplit_once(':').map_or(time, |(hm, _)| hm).to_string();
    };
    format!("{} {after}", clock.rsplit_once(':').map_or(clock, |(hm, _)| hm))
}

/// A log line without its "[19:24:21] [Server thread/INFO]:" front, and how to colour it.
fn said(text: &str) -> (String, &'static str) {
    let message = text.split_once("]: ").map_or(text, |(_, rest)| rest).to_string();
    let class = if message.ends_with(" joined the game") || message.ends_with(" left the game") { "is-player" } else { "" };
    (message, class)
}

fn idle(d: Detail) -> String {
    if d.running.get() { "waiting…".into() } else { "server is off".into() }
}

fn console(d: Detail) -> impl IntoView {
    let c = d.console;
    let output = NodeRef::<html::Div>::new();
    let lines = Memo::new(move |_| c.tail(120));
    // Stays at the newest line.
    Effect::new(move |_| {
        lines.track();
        request_animation_frame(move || {
            if let Some(Some(el)) = output.try_get_untracked() {
                el.set_scroll_top(el.scroll_height());
            }
        });
    });
    view! {
        <div class="mini-log" node_ref=output aria-label="Latest server log">
            <For each=move || lines.get() key=|l| l.0 children=|(_, time, text, class)| {
                let (message, player) = said(&text);
                view! { <div class=if class.is_empty() { player } else { class }><time>{crate::layout::stamp(&text).map_or_else(|| short(&time), str::to_string)}</time>{message}</div> }
            } />
            {move || lines.with(Vec::is_empty).then(|| view! { <p class="hint">{move || if d.running.get() { "Output will appear here…" } else { "Start the server to see its console." }}</p> })}
        </div>
        <form class="mini-command" on:submit=move |e| { e.prevent_default(); c.send_typed(d.name.get_value(), d.running.get_untracked()); }>
            <input type="text" aria-label="Server command" placeholder="Type a command…" disabled=move || !d.running.get()
                prop:value=move || c.typed().get() on:input=move |e| c.typed().set(event_target_value(&e)) />
        </form>
    }
}

fn frame(d: Detail, board: Board, id: &'static str) -> impl IntoView {
    let size = Memo::new(move |_| board.panels.with(|all| all.iter().find(|p| p.id == id).map_or((4, 5), |p| (p.w, p.h))));
    let title = layout::title(id);
    // Both gestures capture the pointer, so they still end if it is let go outside the window.
    let capture = |e: &leptos::ev::PointerEvent| {
        if let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = el.set_pointer_capture(e.pointer_id());
        }
    };
    view! {
        <section class="panel" data-panel=id data-tilt=if matches!(id, "cpu" | "memory" | "players") { Some("3") } else { None } aria-label=title
            class:is-moving=move || board.moving.get() == Some(id)
            class:is-target=move || board.over.get() == Some(id)
            style=move || format!("grid-column: span {}; grid-row: span {}", size.get().0, size.get().1)
            style:translate=move || {
                if board.moving.get() != Some(id) {
                    return "none".to_string();
                }
                let (x, y) = board.shift.get();
                format!("{x}px {y}px")
            }>
            <header
                on:pointerdown=move |e| {
                    let on_button = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .is_some_and(|t| t.closest("button").ok().flatten().is_some());
                    if e.button() == 0 && !on_button {
                        e.prevent_default();
                        capture(&e);
                        board.grab.set_value((e.client_x(), e.client_y()));
                        board.shift.set((0, 0));
                        board.moving.set(Some(id));
                    }
                }
                on:pointermove=move |e| {
                    if board.moving.get_untracked() == Some(id) {
                        let (x, y) = board.grab.get_value();
                        board.shift.set((e.client_x() - x, e.client_y() - y));
                        let target = panel_at(e.client_x().into(), e.client_y().into()).filter(|t| *t != id);
                        if board.over.get_untracked() != target {
                            board.over.set(target);
                        }
                    }
                }
                on:pointerup=move |_| {
                    board.moving.set(None);
                    if let Some(target) = board.over.get_untracked() {
                        board.over.set(None);
                        board.panels.update(|all| layout::swap(all, id, target));
                        board.keep();
                    }
                }
                on:pointercancel=move |_| { board.moving.set(None); board.over.set(None); }
                on:lostpointercapture=move |_| { board.moving.set(None); board.over.set(None); }>
                <h2>{title}</h2>
                <em aria-hidden="true">"⠿"</em>
                <button type="button" aria-label=format!("Close {title}") title="Close"
                    on:click=move |_| { board.panels.update(|all| all.retain(|p| p.id != id)); board.keep(); }>"✕"</button>
            </header>
            <div class="panel-body">{body(d, id)}</div>
            <span class="panel-resize" role="separator" aria-label=format!("Resize {title}") title="Drag to resize"
                on:pointerdown=move |e| {
                    let corner = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .and_then(|el| el.closest("[data-panel]").ok().flatten())
                        .map(|panel| panel.get_bounding_client_rect());
                    if let (0, Some(rect)) = (e.button(), corner) {
                        e.prevent_default();
                        capture(&e);
                        board.sizing.set_value(Some((id, rect.left(), rect.top())));
                    }
                }
                on:pointermove=move |e| {
                    let Some((which, left, top)) = board.sizing.get_value() else { return };
                    let Some(grid) = board.grid.get_untracked() else { return };
                    let row = window().get_computed_style(&grid).ok().flatten()
                        .and_then(|s| s.get_property_value("grid-auto-rows").ok())
                        .and_then(|v| v.trim_end_matches("px").parse().ok())
                        .unwrap_or(28.0);
                    let (w, h) = layout::cells(f64::from(e.client_x()) - left, f64::from(e.client_y()) - top, grid.client_width().into(), row);
                    let mut next = board.panels.get_untracked();
                    layout::resize(&mut next, which, w, h);
                    if board.panels.with_untracked(|old| *old != next) {
                        board.panels.set(next);
                    }
                }
                on:pointerup=move |_| if board.sizing.get_value().is_some() { board.sizing.set_value(None); board.keep(); }
                on:pointercancel=move |_| board.sizing.set_value(None)></span>
        </section>
    }
}

#[component]
pub(crate) fn Overview(d: Detail) -> impl IntoView {
    let app = use_app();
    let board = Board {
        app,
        panels: RwSignal::new(app.settings.with_untracked(|s| layout::load(&s[SAVED]))),
        grid: NodeRef::new(),
        moving: RwSignal::new(None),
        grab: StoredValue::new((0, 0)),
        shift: RwSignal::new((0, 0)),
        over: RwSignal::new(None),
        sizing: StoredValue::new(None),
    };
    let adding = RwSignal::new(false);
    let missing = Memo::new(move |_| board.panels.with(|all| {
        layout::PANELS.iter().filter(|p| all.iter().all(|open| open.id != p.0)).map(|p| (p.0, p.1)).collect::<Vec<_>>()
    }));
    let start_error = Memo::new(move |_| d.server.get()
        .filter(|s| s.status == "STOPPED")
        .and_then(|s| s.last_start_error)
        .filter(|e| !e.is_empty()));
    view! {
        <div class="server-overview custom-scrollbar">
            {move || start_error.get().map(|error| view! {
                <div class="app-server-start-error" role="alert"><strong>"Let’s get your server running"</strong><p>{error}</p><button on:click=move |_| d.tab.set(Tab::Console)>"View startup logs"</button></div>
            })}
            <div class="board-add">
                <button type="button" aria-expanded=move || adding.get().to_string() on:click=move |_| adding.update(|open| *open = !*open)>"＋ Add panel"</button>
                <Show when=move || adding.get()>
                    <div class="board-menu">
                        {move || missing.get().into_iter().map(|(id, title)| view! {
                            <button type="button" on:click=move |_| { board.panels.update(|all| layout::add(all, id)); adding.set(false); board.keep(); }>{title}</button>
                        }).collect_view()}
                        {move || missing.with(Vec::is_empty).then(|| view! { <p class="hint">"Every panel is showing."</p> })}
                        <hr />
                        <label>"Graphs show"
                            <select aria-label="Graph time range" on:change=move |e| board.app.save_settings(json!({ "graphMinutes": event_target_value(&e).parse::<u64>().unwrap_or(5) }))>
                                {GRAPH_MINUTES.iter().map(|&m| view! {
                                    <option value=m.to_string() selected=move || graph_minutes(board.app) == m>{format!("last {m} min")}</option>
                                }).collect_view()}
                            </select>
                        </label>
                        <button type="button" on:click=move |_| { board.panels.set(layout::defaults()); adding.set(false); board.keep(); }>"Reset layout"</button>
                    </div>
                </Show>
            </div>
            <div class="board" node_ref=board.grid>
                <For each=move || board.panels.with(|all| all.iter().map(|p| p.id).collect::<Vec<_>>()) key=|id| *id
                    children=move |id| frame(d, board, id) />
            </div>
        </div>
    }
}
