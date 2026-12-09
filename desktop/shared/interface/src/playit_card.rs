//! "Public address with playit.gg": the person gets playit themselves; Nodexity only finds it,
//! runs it while asked, and keeps the address playit gave them for each server.
use crate::{api, detail::copy_text, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;

const CSS: &str = "
.playit-card { margin: 0 0 16px; padding: 22px; border-radius: 20px; border: 1px solid #5ee08a55; background: #12151ae8; }
.playit-card header { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.playit-card h2 { font-size: 20px; font-weight: 800; }
.playit-card .playit-state { font-size: 12px; padding: 3px 12px; border-radius: 99px; background: #ffffff12; }
.playit-card .playit-state[data-state=running] { background: #5ee08a33; color: #5ee08a; }
.playit-card .playit-state[data-state=needs_claim] { background: #f5c04233; color: #f5c042; }
.playit-card > p { margin: 8px 0 14px; color: var(--soft, #aab); font-size: 13px; line-height: 1.6; }
.playit-card ol { list-style: none; margin: 0; padding: 0; counter-reset: step; }
.playit-card li { counter-increment: step; display: grid; grid-template-columns: 28px 1fr; gap: 4px 12px; padding: 12px 0; border-top: 1px solid #ffffff14; font-size: 13px; line-height: 1.6; }
.playit-card li::before { content: counter(step); grid-row: 1 / span 3; width: 24px; height: 24px; border-radius: 99px; background: #ffffff14; text-align: center; line-height: 24px; font-size: 12px; font-weight: 700; }
.playit-card li > strong { font-size: 14px; }
.playit-card .playit-row { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
.playit-card code { font-size: 12px; word-break: break-all; color: #dfe6ef; }
.playit-card pre { margin: 8px 0 0; padding: 10px 12px; max-height: 150px; overflow: auto; border-radius: 10px; background: #0b0d11; border: 1px solid #ffffff14; font-size: 11px; line-height: 1.5; white-space: pre-wrap; word-break: break-all; color: #aab4c2; }
.playit-card input { flex: 1 1 260px; min-width: 0; padding: 9px 12px; border-radius: 8px; border: 1px solid #505050; background: #0b0d11; color: #fff; font-size: 13px; }
.playit-card .playit-problem { color: #ff8a8a; font-size: 12px; }
.playit-card .playit-note { color: var(--faint, #889); font-size: 12px; }
";

fn state_text(state: &str) -> &'static str {
    match state {
        "running" => "Running",
        "starting" => "Starting…",
        "needs_claim" => "Needs claiming",
        "stopped" => "Stopped",
        _ => "playit not found",
    }
}

#[component]
pub fn PlayitCard(#[prop(into)] server_id: Signal<Option<String>>) -> impl IntoView {
    let app = use_app();
    let status = RwSignal::new(Value::Null);
    let problem = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let address_problem = RwSignal::new(None::<String>);

    let apply = move |reply: Value| {
        if reply["success"] == true {
            problem.set(None);
            status.set(reply);
        } else if reply["canceled"] != true {
            problem.set(Some(reply["error"].as_str().unwrap_or("Something went wrong. Try again.").to_string()));
        }
    };
    let refresh = move || spawn_local(async move {
        let reply = api::reply("playit_status", json!({})).await;
        if reply["success"] == true {
            status.try_set(reply);
        }
    });
    refresh();
    if let Ok(handle) = set_interval_with_handle(refresh, Duration::from_millis(1500)) {
        on_cleanup(move || handle.clear());
    }
    let run = move |command: &'static str| {
        busy.set(true);
        spawn_local(async move {
            let reply = api::reply(command, json!({})).await;
            busy.try_set(false);
            apply(reply);
        });
    };

    // The address already saved for the chosen server fills the box.
    let saved = Memo::new(move |_| {
        let id = server_id.get();
        app.servers.with(|all| all.iter().find(|s| Some(&s.id) == id.as_ref()).or_else(|| all.first())
            .and_then(|s| s.public_address.clone()).unwrap_or_default())
    });
    Effect::new(move |_| {
        draft.set(saved.get());
        address_problem.set(None);
    });
    let target = move || app.servers.with(|all| {
        let id = server_id.get_untracked();
        all.iter().find(|s| Some(&s.id) == id.as_ref()).or_else(|| all.first()).map(|s| (s.id.clone(), s.name.clone()))
    });
    let save_address = move || {
        let Some((id, _)) = target() else { return };
        let text = draft.get_untracked();
        spawn_local(async move {
            let reply = api::reply("update_server_details", json!({ "serverName": id, "changes": { "publicAddress": text } })).await;
            if reply["success"] == true {
                address_problem.try_set(None);
                app.refresh_servers().await;
                app.notify(Tone::Success, "Join address saved", if text.trim().is_empty() { "Removed.".to_string() } else { text.trim().to_string() });
            } else {
                address_problem.try_set(Some(reply["error"].as_str().unwrap_or("Could not save the address.").to_string()));
            }
        });
    };
    let copy = move |text: String| spawn_local(async move {
        if copy_text(&text).await {
            app.notify(Tone::Success, "Join address copied", text);
        } else {
            app.notify(Tone::Error, "Could not copy", text);
        }
    });
    let open = move |url: String| spawn_local(async move {
        let reply = api::reply("open_external", json!({ "url": url })).await;
        if reply["success"] == false {
            problem.try_set(Some(format!("Could not open the browser. Open this yourself: {url}")));
        }
    });

    let state = move || status.with(|s| s["state"].as_str().unwrap_or("not_found").to_string());
    let has_path = move || status.with(|s| s["path"].as_str().is_some() && s["pathMissing"] != true);
    let active = move || matches!(state().as_str(), "starting" | "running" | "needs_claim");

    view! {
        <section class="playit-card" aria-labelledby="playit-title">
            <style>{CSS}</style>
            <header>
                <h2 id="playit-title">"Public address with playit.gg"</h2>
                <span class="playit-state" data-state=state>{move || state_text(&state())}</span>
            </header>
            <p>"playit.gg gives your server an address friends can type from anywhere. You download and install playit yourself; Nodexity never downloads or installs it, it only starts the copy you already have."</p>
            <ol>
                <li>
                    <strong>"Get playit"</strong>
                    <div class="playit-row">
                        <button type="button" class="btn-primary" on:click=move |_| open("https://playit.gg/download".into())>"Open playit.gg/download"</button>
                        <span class="playit-note">"Install it, then come back here."</span>
                    </div>
                </li>
                <li>
                    <strong>"Point Nodexity at it"</strong>
                    <div class="playit-row">
                        <button type="button" class="btn-secondary" prop:disabled=move || busy.get() || active() on:click=move |_| run("playit_find")>"Look for playit"</button>
                        <button type="button" class="btn-secondary" prop:disabled=move || busy.get() || active() on:click=move |_| run("playit_pick")>"Choose the file…"</button>
                    </div>
                    <div>
                        {move || if has_path() {
                            view! { <span class="playit-note">"Using: "</span><code>{status.with(|s| s["path"].as_str().unwrap_or_default().to_string())}</code> }.into_any()
                        } else if status.with(|s| s["pathMissing"] == true) {
                            view! { <span class="playit-problem">"The playit file you chose is gone. Look for it again or choose it again."</span> }.into_any()
                        } else {
                            view! { <span class="playit-note">"No playit chosen yet. If you installed it, press Look for playit; otherwise choose its file."</span> }.into_any()
                        }}
                    </div>
                </li>
                <li>
                    <strong>"Start the tunnel"</strong>
                    <div class="playit-row">
                        {move || if active() {
                            view! { <button type="button" class="btn-secondary" prop:disabled=move || busy.get() on:click=move |_| run("playit_stop")>"Stop tunnel"</button> }.into_any()
                        } else {
                            view! { <button type="button" class="btn-primary" prop:disabled=move || busy.get() || !has_path() on:click=move |_| run("playit_start")>"Start tunnel"</button> }.into_any()
                        }}
                        {move || status.with(|s| s["claimLink"].as_str().map(str::to_string)).map(|link| view! {
                            <button type="button" class="btn-primary" on:click=move |_| open(link.clone())>"Claim this tunnel in your browser"</button>
                        })}
                    </div>
                    <div>
                        {move || match state().as_str() {
                            "needs_claim" => Some("playit asks you to link it to your playit account once. Press the button, sign in on playit.gg, and add a Minecraft Java tunnel for your server's port."),
                            "running" => Some("The tunnel is running. Keep Nodexity open while friends play."),
                            "starting" => Some("Starting playit…"),
                            _ => None,
                        }.map(|t| view! { <p class="playit-note">{t}</p> })}
                        {move || problem.get().map(|p| view! { <p class="playit-problem">{p}</p> })}
                        {move || status.with(|s| s["error"].as_str().map(str::to_string)).filter(|_| !active()).map(|p| view! { <p class="playit-problem">{p}</p> })}
                        {move || {
                            let lines: Vec<String> = status.with(|s| s["log"].as_array().map(|a| a.iter().filter_map(|l| l.as_str().map(str::to_string)).collect()).unwrap_or_default());
                            (!lines.is_empty()).then(|| view! { <pre aria-label="Latest playit messages">{lines.join("\n")}</pre> })
                        }}
                    </div>
                </li>
                <li>
                    <strong>{move || match target() {
                        Some((_, name)) => format!("Paste the address playit gave you, for {name}"),
                        None => "Paste the address playit gave you".to_string(),
                    }}</strong>
                    {move || if target().is_none() {
                        view! { <div class="playit-note">"Create a server first, then you can save its join address here."</div> }.into_any()
                    } else {
                        view! {
                            <form class="playit-row" on:submit=move |e| { e.prevent_default(); save_address(); }>
                                <input type="text" aria-label="Join address" placeholder="name.playit.gg:12345"
                                    prop:value=move || draft.get() on:input=move |e| { draft.set(event_target_value(&e)); address_problem.set(None); } />
                                <button type="submit" class="btn-primary">"Save"</button>
                                <button type="button" class="btn-secondary" prop:disabled=move || saved.get().is_empty()
                                    on:click=move |_| copy(saved.get_untracked())>"Copy join address"</button>
                            </form>
                        }.into_any()
                    }}
                    <div>
                        {move || address_problem.get().map(|p| view! { <p class="playit-problem">{p}</p> })}
                        <p class="playit-note">"Saved per server. It shows as the Join address on the server's page."</p>
                    </div>
                </li>
            </ol>
        </section>
    }
}
