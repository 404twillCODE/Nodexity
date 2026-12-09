//! Network: the ports to open, the address to share, and clusters.
use super::api::{rpc, copy_text};
use super::model::Ark;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[component]
pub fn Network(id: String) -> impl IntoView {
    let ark = expect_context::<Ark>();
    let id = StoredValue::new(id);
    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
    let info = RwSignal::new(Value::Null);
    let public = RwSignal::new(None::<String>);
    let looking = RwSignal::new(false);
    let cluster = RwSignal::new(me().launch.cluster_id.unwrap_or_default());
    spawn_local(async move {
        if let Ok(v) = rpc("net", json!({ "id": id.get_value() })).await { let _ = info.try_set(v); }
    });
    let find_public = move || {
        looking.set(true);
        spawn_local(async move {
            match rpc("public_address", json!({})).await {
                Ok(v) => { let _ = public.try_set(v["address"].as_str().map(String::from)); }
                Err(e) => ark.say(e, true),
            }
            let _ = looking.try_set(false);
        });
    };
    let game_port = move || me().launch.port;
    let locked = move || matches!(me().status.as_str(), "running" | "starting" | "stopping");
    let local = move || info.with(|i| i["localAddress"].as_str().map(String::from));
    let join_port = move || if me().launch.game == "asa" { me().launch.port } else { me().launch.query_port };
    let mates = move || {
        let mine = me().launch.cluster_id;
        ark.clusters.get().into_iter().find(|c| Some(&c.id) == mine.as_ref()).map(|c| c.servers).unwrap_or_default()
    };
    view! {
        <div class="ark-settings custom-scrollbar">
            <section class="ark-card">
                <h2>"Friends on your network"</h2>
                <p class="hint">{move || info.with(|i| i["how"].as_str().unwrap_or("").to_string())}</p>
                <div class="ark-join">
                    <button type="button" class="pill is-big" disabled=move || local().is_none() on:click=move |_| { if let Some(a) = info.with(|i| i["join"].as_str().map(String::from)) { copy_text(&a); ark.say("Copied", false); } }>
                        {move || info.with(|i| i["join"].as_str().map(|a| format!("{a}  ·  copy")).unwrap_or_else(|| "No network found".into()))}
                    </button>
                </div>
            </section>
            <section class="ark-card">
                <h2>"Friends elsewhere"</h2>
                <ol class="ark-steps">
                    <li>"In your router, give this computer a fixed address."</li>
                    <li>"Forward the ports below to it."</li>
                    <li>"Share your public address with the port after the colon."</li>
                </ol>
                <table class="ark-ports">
                    <thead><tr><th>"Port"</th><th>"Type"</th><th>"For"</th><th></th></tr></thead>
                    <tbody>
                        {move || info.with(|i| i["ports"].as_array().cloned().unwrap_or_default()).into_iter().map(|p| view! {
                            <tr class:is-private=p["forward"] != true>
                                <td><code>{p["port"].to_string()}</code></td>
                                <td>{p["proto"].as_str().unwrap_or("").to_string()}</td>
                                <td>{p["what"].as_str().unwrap_or("").to_string()}</td>
                                <td>{if p["forward"] == true { "Forward" } else { "Keep private" }}</td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
                <div class="ark-actions">
                    <button class="pill" disabled=move || looking.get() on:click=move |_| find_public()>{move || if looking.get() { "Looking…" } else { "Find my public address" }}</button>
                    {move || public.get().map(|a| { let c = format!("{a}:{}", join_port()); let shown = c.clone(); view! {
                        <button class="pill is-go" on:click=move |_| { copy_text(&c); ark.say("Copied", false); }>{format!("{shown}  ·  copy")}</button> } })}
                </div>
                <p class="hint">"Asking for the public address contacts a lookup website, only when you press the button. No router access? Use Tunnels instead."</p>
            </section>
            <section class="ark-card">
                <h2>{move || info.with(|i| i["firewallTitle"].as_str().unwrap_or("Firewall").to_string())}</h2>
                <p class="hint">"If friends on your network cannot join, run this once (Windows: administrator terminal)."</p>
                <p class="ark-line"><code>{move || info.with(|i| i["firewall"].as_str().unwrap_or("").to_string())}</code></p>
                <div class="ark-actions"><button class="pill" on:click=move |_| copy_text(&info.with_untracked(|i| i["firewall"].as_str().unwrap_or("").to_string()))>"Copy command"</button></div>
            </section>
            <section class="ark-card">
                <h2>"Cluster"</h2>
                <p class="hint">"Servers in the same cluster let survivors, dinos and items travel between maps. Use the same name on each, and give each its own ports."</p>
                <div class="ark-fields">
                    <label class="ark-field"><span>"Cluster name"</span>
                        <input type="text" maxlength="30" placeholder="none" disabled=locked prop:value=move || cluster.get() on:input=move |e| cluster.set(event_target_value(&e)) /></label>
                </div>
                <div class="ark-actions">
                    <button class="pill is-go" disabled=locked on:click=move |_| ark.act("update", json!({ "id": id.get_value(), "clusterId": cluster.get_untracked() }), Some("Cluster saved"))>"Save"</button>
                </div>
                <Show when=move || !mates().is_empty()>
                    <p class="hint">"In this cluster: " {move || mates().into_iter().map(|m| m.name).collect::<Vec<_>>().join(", ")}</p>
                </Show>
                <p class="hint">{move || format!("Game port {}  ·  Saved in the cluster folder next to the servers.", game_port())}</p>
            </section>
        </div>
    }
}
