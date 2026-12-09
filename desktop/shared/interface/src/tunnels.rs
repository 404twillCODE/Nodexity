//! How to reach a server from outside your network, one card per tool, with your port filled in.
use crate::{detail::copy_text, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};

#[path = "playit_card.rs"]
mod playit_card;
use playit_card::PlayitCard;

#[component]
pub fn TunnelsView() -> impl IntoView {
    let app = use_app();
    let chosen = RwSignal::new(None::<String>);
    let port = Memo::new(move |_| app.servers.with(|all| {
        all.iter().find(|s| chosen.with(|c| c.as_ref() == Some(&s.id))).or_else(|| all.first()).map_or(25565, |s| s.port)
    }));
    let copy = move |text: String| spawn_local(async move {
        if copy_text(&text).await {
            app.notify(Tone::Success, "Copied", text);
        }
    });
    let command = move |make: fn(u32) -> String| view! {
        <button type="button" class="tunnel-command" title="Copy" on:click=move |_| copy(make(u32::from(port.get_untracked())))>
            <code>{move || make(u32::from(port.get()))}</code><span aria-hidden="true">"⧉"</span>
        </button>
    };
    view! {
        <div class="app-page app-tunnels h-full overflow-y-auto p-6">
            <div class="app-page-header">
                <h1>"Play with friends"</h1>
            </div>
            <div class="tunnel-pick">
                <span>"Setting up for"</span>
                {move || app.servers.get().into_iter().map(|s| {
                    let (mine, pick) = (s.id.clone(), s.id.clone());
                    view! {
                        <button type="button" aria-pressed=move || app.servers.with(|all| {
                                chosen.with(|c| c.as_ref().or_else(|| all.first().map(|f| &f.id)) == Some(&mine))
                            }).to_string()
                            on:click=move |_| chosen.set(Some(pick.clone()))>{s.name}<small>{s.port}</small></button>
                    }
                }).collect_view()}
            </div>
            <PlayitCard server_id=Signal::derive(move || chosen.get().or_else(|| app.servers.with(|all| all.first().map(|s| s.id.clone())))) />
            <div class="tunnels">
                <section class="tunnel is-best">
                    <header><h2>"playit.gg, by hand"</h2><em>"Easiest"</em></header>
                    <p>"Free, made for games. Friends just type the address."</p>
                    <ol>
                        <li>"Download and open the playit app."<a class="btn-primary" href="https://playit.gg/download">"Get playit"</a></li>
                        <li>"Add a Minecraft Java tunnel to this port:"{command(|p| p.to_string())}</li>
                        <li>"Copy the address it gives you into your server's public address."</li>
                    </ol>
                </section>
                <section class="tunnel">
                    <header><h2>"ngrok"</h2></header>
                    <p>"Needs a free account. The address changes each time on the free plan."</p>
                    <ol>
                        <li>"Install ngrok and sign in."<a class="btn-secondary" href="https://ngrok.com/download">"Get ngrok"</a></li>
                        <li>"Run:"{command(|p| format!("ngrok tcp {p}"))}</li>
                        <li>"Share the address after \"tcp://\"."</li>
                    </ol>
                </section>
                <section class="tunnel">
                    <header><h2>"Cloudflare Tunnel"</h2><em>"Advanced"</em></header>
                    <p>"Needs your own domain, and friends must run cloudflared too."</p>
                    <ol>
                        <li>"Install cloudflared and create a tunnel."<a class="btn-secondary" href="https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/">"Read the guide"</a></li>
                        <li>"Point a TCP route at:"{command(|p| format!("tcp://localhost:{p}"))}</li>
                    </ol>
                </section>
            </div>
        </div>
    }
}
