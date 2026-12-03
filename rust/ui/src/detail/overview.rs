//! The overview tab: how to join, and the activity graphs.
use super::{copy_text, Detail, Tab};
use crate::{graph::AreaGraph, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};

const RANGES: [(&str, f64); 4] = [("5 min", 300.0), ("10 min", 600.0), ("30 min", 1800.0), ("1 hr", 3600.0)];

#[component]
fn ServerJoinGuide(d: Detail) -> impl IntoView {
    let app = use_app();
    let port = move || d.with_server(|s| s.port);
    let status = Memo::new(move |_| d.with_server(|s| s.status.clone()));
    let starting = move || status.get() == "STARTING";
    let copy = move |address: String| spawn_local(async move {
        if copy_text(&address).await {
            app.notify(Tone::Success, "Address copied", "Paste it into Minecraft’s Server Address field.");
        } else {
            app.notify(Tone::Error, "Could not copy address", "You can select and copy the address below.");
        }
    });
    view! {
        <section class="join-guide" aria-label="How to play on your server">
            <div class="join-guide-heading"><div>
                <span class="app-eyebrow">{move || if d.running.get() { "READY TO PLAY" } else if starting() { "GETTING YOUR WORLD READY" } else { "YOUR NEXT STEP" }}</span>
                <h2>{move || if d.running.get() { "Your world is ready. Jump in." } else if starting() { "Your server is starting up" } else { "Start your server, then join Minecraft" }}</h2>
                <p>{move || if d.running.get() {
                    format!("Open Minecraft Java {}, choose Multiplayer → Add Server, and paste an address below.", d.with_server(|s| s.version.clone()))
                } else if starting() {
                    "The first start can take longer while Minecraft prepares the world. Watch its progress in the console.".to_string()
                } else {
                    "Use Start server above. When it’s ready, connect using the same Minecraft version.".to_string()
                }}</p>
            </div><button class="btn-secondary" on:click=move |_| d.tab.set(Tab::Console)>{move || if starting() { "Watch startup" } else { "Open console" }}</button></div>
            <div class="join-addresses">
                <div><span>"Playing on this computer"</span><button title="Copy address for this computer" on:click=move |_| copy(format!("localhost:{}", d.with_server(|s| s.port)))><code>"localhost:"{port}</code><small>"Copy address"</small></button></div>
                <div><span>"Friends on the same Wi-Fi / network"</span>{move || match d.local_address.get() {
                    Some(address) => {
                        let shown = address.clone();
                        view! {
                            <button title="Copy address for your network" on:click=move |_| copy(format!("{address}:{}", d.with_server(|s| s.port)))><code>{shown}":"{port}</code><small>"Copy address"</small></button>
                        }.into_any()
                    }
                    None => view! { <p>"Network address unavailable. Use this computer’s local network address and port "{port}"."</p> }.into_any(),
                }}</div>
            </div>
            <div class="join-guide-footer"><p>"Friends outside your network? Open "<strong>"Connect tunnels"</strong>" in the sidebar to set up an internet address. These local addresses only work on your computer or network."</p><button on:click=move |_| d.tab.set(Tab::Properties)>"Change difficulty & game rules →"</button></div>
        </section>
    }
}

#[component]
fn Graphs(d: Detail) -> impl IntoView {
    let range = Signal::derive(move || RANGES[d.range.get()].1);
    let times = Signal::derive(move || d.usage_history.with(|h| h.iter().map(|s| s.0).collect::<Vec<_>>()));
    let cpu = Signal::derive(move || d.usage_history.with(|h| h.iter().map(|s| s.1).collect::<Vec<_>>()));
    let ram = Signal::derive(move || d.usage_history.with(|h| h.iter().map(|s| s.2).collect::<Vec<_>>()));
    let ram_max = Signal::derive(move || match d.with_server(|s| s.ram_gb).filter(|g| *g > 0.0) {
        Some(gb) => gb * 1024.0,
        None => d.usage_history.with(|h| if h.is_empty() { 4096.0 } else { h.iter().fold(1.0, |m, s| s.2.max(m)) }),
    });
    let player_times = Signal::derive(move || d.player_history.with(|h| h.iter().map(|s| s.0).collect::<Vec<_>>()));
    let player_values = Signal::derive(move || d.player_history.with(|h| h.iter().map(|s| s.1).collect::<Vec<_>>()));
    let player_max = Signal::derive(move || d.players.get().map_or(20.0, |p| p.1).max(1.0));
    view! {
        <div class="flex-1 min-h-0 min-w-0 overflow-hidden">
            <AreaGraph values=cpu timestamps=times time_range_seconds=range max=Signal::derive(|| 100.0) label="Processor"
                format_tick=Callback::new(|v: f64| format!("{}%", v.round()))
                current_value=Signal::derive(move || d.usage.get().map(|u| format!("{:.1}%", u.cpu))) />
        </div>
        <div class="flex-1 min-h-0 min-w-0 overflow-hidden">
            <AreaGraph values=ram timestamps=times time_range_seconds=range max=ram_max label="Memory"
                format_tick=Callback::new(|v: f64| format!("{:.1} GB", v / 1024.0))
                current_value=Signal::derive(move || d.usage.get().map(|u| format!("{} MB", u.ram_mb.round()))) />
        </div>
        <div class="flex-1 min-h-0 min-w-0 overflow-hidden">
            <AreaGraph values=player_values timestamps=player_times time_range_seconds=range max=player_max label="Players"
                format_tick=Callback::new(|v: f64| format!("{}", v.round()))
                current_value=Signal::derive(move || d.players.get().map(|(online, max)| format!("{online} / {max}"))) />
        </div>
    }
}

#[component]
pub(crate) fn Overview(d: Detail) -> impl IntoView {
    let start_error = Memo::new(move |_| d.server.get()
        .filter(|s| s.status == "STOPPED")
        .and_then(|s| s.last_start_error)
        .filter(|e| !e.is_empty()));
    view! {
        <div class="server-overview h-full overflow-y-auto custom-scrollbar">
            <ServerJoinGuide d=d />
            {move || start_error.get().map(|error| view! {
                <div class="app-server-start-error" role="alert"><strong>"Let’s get your server running"</strong><p>{error}</p><button on:click=move |_| d.tab.set(Tab::Console)>"View startup logs"</button></div>
            })}
            <div class="overview-section-heading"><div><h2>"Server activity"</h2><p>"Live resource use while your server is running. History stays here as you switch tabs."</p></div></div>
            <div class="flex items-center justify-end gap-1 mb-1.5 flex-shrink-0 flex-wrap">
                <span class="text-text-muted text-xs mr-1.5">"Show last"</span>
                {RANGES.iter().enumerate().map(|(index, &(label, _))| view! {
                    <button type="button" on:click=move |_| d.range.set(index)
                        aria-pressed=move || (d.range.get() == index).to_string()
                        class=move || format!("px-2 py-0.5 text-xs font-mono rounded transition-colors {}", if d.range.get() == index {
                            "bg-accent/20 text-accent border border-accent/40"
                        } else {
                            "text-text-muted hover:text-text-primary border border-transparent hover:border-border"
                        })>
                        {label}
                    </button>
                }).collect_view()}
            </div>
            <div class="overview-graphs">
                <Show when=move || d.running.get() fallback=|| view! {
                    <div class="flex-1 min-h-0 flex items-center justify-center border border-border rounded-lg bg-background-secondary">
                        <div class="text-center">
                            <p class="text-text-muted font-mono text-sm uppercase tracking-wider">"Server not running"</p>
                            <p class="text-text-muted/70 font-mono text-xs mt-1">"Start the server to see CPU, RAM, and player graphs"</p>
                        </div>
                    </div>
                }>
                    <Graphs d=d />
                </Show>
            </div>
            <p class="text-xs text-text-muted leading-relaxed">"Processor shows how much CPU the server uses. Memory shows the server process against its configured allocation. Players shows who is connected; these graphs do not measure server tick rate."</p>
        </div>
    }
}
