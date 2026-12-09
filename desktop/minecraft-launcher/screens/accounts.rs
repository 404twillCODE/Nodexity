//! Account: sign in with Microsoft (a code to type at microsoft.com/link), switch or sign out.
//! Minecraft must be owned by the account; there is no offline play.
use super::{call, failed, use_lc, Login};
use crate::state::{use_app, Tone};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[component]
fn Code(code: String) -> impl IntoView {
    view! {
        <div class="lc-code" aria-label=format!("Your code is {code}")>
            {code.chars().enumerate().map(|(n, c)| view! { <b style=format!("--i: {n}")>{c.to_string()}</b> }).collect_view()}
        </div>
    }
}

#[component]
fn Setup() -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let id = RwSignal::new(String::new());
    let save = move |_| {
        let value = id.get_untracked().trim().to_string();
        if value.is_empty() {
            app.notify(Tone::Error, "Paste the id first", "It is on the app's Overview page in Azure.");
            return;
        }
        spawn_local(async move {
            let reply = call("settings_set", json!({ "azureClientId": value })).await;
            match failed(&reply) {
                Some(e) => app.notify(Tone::Error, "Could not save", e),
                None => {
                    app.notify(Tone::Success, "Saved", "");
                    lc.refresh_accounts();
                }
            }
        });
    };
    view! {
        <div class="system-card lc-setup">
            <h2>"One setup step"</h2>
            <p>"Minecraft only lets you sign in through an app that is registered with Microsoft. Nodexity does not ship one, so you make your own. It is free and takes a few minutes:"</p>
            <ol class="lc-steps">
                <li>"Open "<a class="link" href="https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade">"Azure, App registrations"</a>" and choose New registration."</li>
                <li>"For account types pick the option that includes personal Microsoft accounts."</li>
                <li>"Under Authentication, turn on Allow public client flows. Do not make a secret."</li>
                <li>"Copy the Application (client) id into the box below."</li>
                <li>"Ask Mojang to approve the app with "<a class="link" href="https://aka.ms/AppRegInfo">"this form"</a>". Until they do, Minecraft refuses it and sign-in says so."</li>
            </ol>
            <label class="lc-field">
                <span>"Application (client) id"</span>
                <input type="text" placeholder="00000000-0000-0000-0000-000000000000" prop:value=move || id.get() on:input=move |e| id.set(event_target_value(&e)) />
            </label>
            <div class="lc-actions"><button type="button" class="pill is-go" disabled=move || id.with(|v| v.trim().is_empty()) on:click=save>"Save"</button></div>
        </div>
    }
}

#[component]
pub fn Accounts() -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    lc.refresh_accounts();
    let list = Memo::new(move |_| lc.accounts.with(|a| a["accounts"].as_array().cloned().unwrap_or_default()));
    let configured = Memo::new(move |_| lc.accounts.with(|a| a["clientIdSet"] == true));
    let start = move |_| {
        lc.login.set(Login::Starting);
        spawn_local(async move {
            let reply = call("login_start", json!({})).await;
            match failed(&reply) {
                Some(e) => { lc.login.try_set(Login::Failed(e)); }
                None => {
                    lc.login.try_set(Login::Waiting(
                        reply["userCode"].as_str().unwrap_or("").to_string(),
                        reply["uri"].as_str().unwrap_or("https://microsoft.com/link").to_string(),
                    ));
                }
            }
        });
    };
    let cancel = move |_| {
        lc.login.set(Login::Idle);
        spawn_local(async move { let _ = call("login_cancel", json!({})).await; });
    };
    let act = move |command: &'static str, uuid: String| spawn_local(async move {
        let reply = call(command, json!({ "uuid": uuid })).await;
        if let Some(e) = failed(&reply) {
            app.notify(Tone::Error, "Could not do that", e);
        }
        lc.refresh_accounts();
    });
    view! {
        <div class="home lc-accounts custom-scrollbar">
            <div class="home-head">
                <div>
                    <h1>"Account"</h1>
                    <p class="home-count"><i></i>"Your Microsoft account that owns Minecraft"</p>
                </div>
            </div>
            <Show when=move || !configured.get()>
                <Setup />
            </Show>
            <div class="lc-people">
                <For each=move || list.get() key=|a| a["uuid"].as_str().unwrap_or("").to_string() children=move |a: Value| {
                    let uuid = a["uuid"].as_str().unwrap_or("").to_string();
                    let name = a["name"].as_str().unwrap_or("").to_string();
                    let (pick, out) = (uuid.clone(), uuid.clone());
                    let selected = a["selected"] == true;
                    view! {
                        <article class="lc-person" class:is-selected=selected>
                            <span class="lc-avatar" aria-hidden="true">{name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()}</span>
                            <div><strong>{name}</strong><small>{if selected { "Playing with this account" } else { "Signed in" }}</small></div>
                            {(!selected).then(|| view! { <button type="button" class="pill" on:click=move |_| act("select_account", pick.clone())>"Use"</button> })}
                            <button type="button" class="pill is-quiet" on:click=move |_| act("logout", out.clone())>"Sign out"</button>
                        </article>
                    }
                } />
            </div>
            {move || match lc.login.get() {
                Login::Idle | Login::Starting if configured.get() => view! {
                    <div class="lc-actions">
                        <button type="button" class="pill is-go is-big" disabled=move || lc.login.get() == Login::Starting on:click=start>
                            {move || if list.with(Vec::is_empty) { "Sign in with Microsoft" } else { "Add another account" }}
                        </button>
                        <button type="button" class="pill is-quiet" on:click=move |_| {
                            spawn_local(async move {
                                let _ = call("settings_set", json!({ "azureClientId": "" })).await;
                                lc.refresh_accounts();
                            });
                        }>"Change app id"</button>
                    </div>
                }.into_any(),
                Login::Waiting(code, uri) => view! {
                    <div class="system-card lc-waiting">
                        <p>"Open this page and type the code:"</p>
                        <a class="pill is-go" href=uri.clone()>{uri.replace("https://", "")}</a>
                        <Code code=code />
                        <p class="hint">"Waiting for you to finish…"</p>
                        <button type="button" class="pill" on:click=cancel>"Cancel"</button>
                    </div>
                }.into_any(),
                Login::Failed(e) => view! {
                    <div class="system-card lc-waiting">
                        <p class="lc-note is-error">{e}</p>
                        <button type="button" class="pill" on:click=start>"Try again"</button>
                        <button type="button" class="pill is-quiet" on:click=move |_| {
                            lc.login.set(Login::Idle);
                            spawn_local(async move {
                                let _ = call("settings_set", json!({ "azureClientId": "" })).await;
                                lc.refresh_accounts();
                            });
                        }>"Change app id"</button>
                    </div>
                }.into_any(),
                _ => ().into_any(),
            }}
            <p class="hint lc-storage">{move || match lc.accounts.with(|a| a["storage"].as_str().map(String::from)).as_deref() {
                Some("keyring") => "Your sign-in is kept encrypted, with the key in this computer's credential store.",
                Some("machine") => "No credential store was available, so your sign-in is kept in an encrypted file that only hides it from casual looks.",
                _ => "Nothing is stored until you sign in. Only a refresh token is kept, never your password.",
            }}</p>
        </div>
    }
}
