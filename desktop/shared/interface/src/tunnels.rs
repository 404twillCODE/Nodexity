//! How to reach a server from outside your network, one card per tool, with your port filled in.
use crate::{detail::copy_text, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};

#[path = "playit_card.rs"]
mod playit_card;
use playit_card::PlayitCard;

/// Provided by the app while the page opens from ARK: the page then talks about ARK servers.
#[derive(Clone, Copy)]
pub struct InArk(pub bool);

/// The page for ARK: its servers' UDP ports, and playit.gg, the one tool here that carries UDP.
#[cfg(feature = "ark")]
#[component]
fn ArkTunnels() -> impl IntoView {
    let app = use_app();
    let chosen = RwSignal::new(None::<String>);
    let current = Memo::new(move |_| {
        let all = crate::ark::port_rows();
        all.iter().find(|s| chosen.with(|c| c.as_ref() == Some(&s.id))).cloned().or_else(|| all.into_iter().next())
    });
    let copy = move |text: String| spawn_local(async move {
        if copy_text(&text).await {
            app.notify(Tone::Success, "Copied", text);
        }
    });
    view! {
        <div class="app-page app-tunnels h-full overflow-y-auto p-6">
            <div class="app-page-header">
                <h1>"Play with friends"</h1>
            </div>
            {move || current.get().is_none().then(|| view! {
                <p class="tunnel-empty">"Create an ARK server first, then come back here to give friends an address."</p>
            })}
            <div class="tunnel-pick">
                <span>"Setting up for"</span>
                {move || crate::ark::port_rows().into_iter().map(|s| {
                    let (mine, pick) = (s.id.clone(), s.id.clone());
                    view! {
                        <button type="button" aria-pressed=move || current.with(|c| c.as_ref().is_some_and(|c| c.id == mine)).to_string()
                            on:click=move |_| chosen.set(Some(pick.clone()))>{s.name}<small>{s.ports.first().map(|p| p.0).unwrap_or_default()}</small></button>
                    }
                }).collect_view()}
            </div>
            <div class="tunnels">
                <section class="tunnel is-best">
                    <header><h2>"playit.gg"</h2><em>"Easiest"</em></header>
                    <p>"Free, made for games, and it carries UDP, which ARK needs. Friends just type the address."</p>
                    <ol>
                        <li>"Download and open the playit app."<a class="btn-primary" href="https://playit.gg/download">"Get playit"</a></li>
                        <li>"Add a UDP tunnel for each port of this server:"
                            {move || current.get().map(|s| s.ports.into_iter().map(|(port, what)| {
                                view! {
                                    <button type="button" class="tunnel-command" title="Copy" on:click=move |_| copy(port.to_string())>
                                        <code>{format!("{port}  ·  UDP  ·  {what}")}</code><span aria-hidden="true">"⧉"</span>
                                    </button>
                                }
                            }).collect_view())}
                        </li>
                        <li>"Share the address playit gives you. In ARK, friends pick Join Game, search Unofficial for your server name, or type the address with the game port."</li>
                    </ol>
                </section>
                <section class="tunnel">
                    <header><h2>"ngrok and Cloudflare Tunnel"</h2></header>
                    <p>"These carry web and TCP traffic only. ARK uses UDP, so friends could not connect through them. Use playit.gg, or forward the ports in your router (Network tab of the server)."</p>
                </section>
            </div>
        </div>
    }
}

#[component]
pub fn TunnelsView() -> impl IntoView {
    #[cfg(feature = "ark")]
    if use_context::<InArk>().is_some_and(|a| a.0) {
        return view! { <ArkTunnels /> }.into_any();
    }
    view! { <MinecraftTunnels /> }.into_any()
}

#[component]
fn MinecraftTunnels() -> impl IntoView {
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
