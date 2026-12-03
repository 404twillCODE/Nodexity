//! The "Advanced" tab: details, memory and deletion.
use super::{files::format_size, Detail};
use crate::{api, parts::StatusBadge, state::{use_app, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[component]
pub(crate) fn Advanced(d: Detail, on_back: Callback<()>) -> impl IntoView {
    let app = use_app();
    let name = move || d.server_name();
    let version = move || d.with_server(|s| s.version.clone());
    let port = move || d.with_server(|s| s.port);
    let allocated = move || d.with_server(|s| s.ram_gb);
    let locked = move || d.running.get() || d.saving_ram.get();
    let cannot_save = move || locked() || d.ram.get() == allocated().unwrap_or(4.0);

    // Adding up a large world takes a moment, so it is asked for only when this tab opens.
    let disk = RwSignal::new(None::<String>);
    spawn_local(async move {
        let Some(server_name) = d.name.try_get_value() else { return };
        let result = api::reply("get_servers_disk_usage", json!({})).await;
        let size = result["serverSizes"].get(&server_name).and_then(Value::as_f64);
        disk.try_set(Some(size.map_or_else(|| "Unknown".to_string(), format_size)));
    });

    let save_ram = move |_| {
        d.saving_ram.set(true);
        let (server_name, ram) = (d.name.get_value(), d.ram.get_untracked());
        spawn_local(async move {
            let result = api::reply("update_server_ram", json!({ "serverName": server_name, "ramGb": ram })).await;
            if result["success"] == true {
                app.refresh_servers().await;
                app.notify(Tone::Success, "RAM updated", format!("Allocation set to {ram}GB. Applies on next start."));
            } else {
                app.notify(Tone::Error, "RAM update failed", result["error"].as_str().unwrap_or("Unable to update RAM."));
            }
            d.saving_ram.try_set(false);
        });
    };

    let delete = move |_| {
        if !d.confirm_delete.get_untracked() {
            d.confirm_delete.set(true);
            return;
        }
        let server_name = d.name.get_value();
        spawn_local(async move {
            let result = app.server_action("delete_server", server_name, None).await;
            if result["success"] == true {
                on_back.try_run(());
            } else {
                app.notify(Tone::Error, "Delete failed", result["error"].as_str().unwrap_or("Unable to delete the server."));
                d.confirm_delete.try_set(false);
            }
        });
    };

    view! {
        <div class="h-full overflow-y-auto p-8 custom-scrollbar">
            <div class="max-w-2xl mx-auto">
                <h2 class="text-xl font-semibold text-text-primary font-mono mb-2">"Advanced server controls"</h2><p class="text-sm text-text-secondary mb-6">"Memory, server details, and maintenance. Change gameplay in Game settings."</p>
                <div class="space-y-6">
                    <div class="system-card p-6">
                        <h3 class="text-sm font-semibold text-text-primary font-mono mb-4 uppercase tracking-wider">"Server Information"</h3>
                        <div class="space-y-3 text-sm text-text-secondary font-mono">
                            <div class="flex justify-between items-center"><span>"Name:"</span><span class="text-text-primary">{name}</span></div>
                            <div class="flex justify-between items-center"><span>"Version:"</span><span class="text-text-primary">{version}</span></div>
                            <div class="flex justify-between items-center"><span>"Port:"</span><span class="text-text-primary">{port}</span></div>
                            <div class="flex justify-between items-center"><span>"Disk used:"</span><span class="text-text-primary">
                                {move || disk.get().unwrap_or_else(|| "Measuring...".to_string())}
                            </span></div>
                            <div class="flex justify-between items-center"><span>"Status:"</span><StatusBadge status=Signal::derive(move || d.with_server(|s| s.status.clone())) /></div>
                        </div>
                    </div>

                    <div class="system-card p-6">
                        <h3 class="text-sm font-semibold text-text-primary font-mono mb-2 uppercase tracking-wider">"External access"</h3>
                        <p class="text-xs text-text-muted font-mono">
                            "To give this server a public address, use "<strong class="text-text-secondary">"Connect tunnels"</strong>" in the sidebar for instructions on using playit.gg, ngrok, Cloudflare Tunnel, or other tools. Point the tunnel at port "<strong class="text-text-primary">{port}</strong>"."
                        </p>
                    </div>

                    <div class="system-card p-6">
                        <h3 class="text-sm font-semibold text-text-primary font-mono mb-4 uppercase tracking-wider">"RAM Configuration"</h3>
                        <div class="space-y-4">
                            <div>
                                <label class="block text-sm text-text-secondary font-mono mb-2">"Allocated RAM (GB)"</label>
                                <div class="flex items-center gap-4">
                                    <input type="number" min="1" max="64"
                                        prop:value=move || d.ram.get().to_string()
                                        on:input=move |e| {
                                            let digits: String = event_target_value(&e).chars().take_while(char::is_ascii_digit).collect();
                                            d.ram.set(digits.parse::<f64>().unwrap_or(1.0).clamp(1.0, 64.0));
                                        }
                                        disabled=locked
                                        class="flex-1 bg-background border border-border px-4 py-2 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded disabled:opacity-50 disabled:cursor-not-allowed" />
                                    <span class="text-text-muted font-mono text-sm">"GB"</span>
                                </div>
                                <p class="text-xs text-text-muted font-mono mt-2">
                                    {move || if d.running.get() { "Stop the server to change RAM allocation" } else { "This setting will be applied the next time you start the server" }}
                                </p>
                            </div>
                            <button on:click=save_ram disabled=cannot_save class="btn-primary disabled:opacity-50 disabled:cursor-not-allowed"
                                class:press=move || !cannot_save()>
                                {move || if d.saving_ram.get() { "SAVING..." } else { "SAVE RAM SETTINGS" }}
                            </button>
                        </div>
                    </div>

                    {move || d.usage.get().filter(|_| d.running.get()).map(|usage| {
                        let gb = allocated().filter(|g| *g > 0.0).unwrap_or(4.0);
                        view! {
                            <div class="system-card p-6">
                                <h3 class="text-sm font-semibold text-text-primary font-mono mb-4 uppercase tracking-wider">"Performance Metrics"</h3>
                                <div class="space-y-3 text-sm text-text-secondary font-mono">
                                    <div class="flex justify-between items-center"><span>"CPU Usage:"</span><span class="text-text-primary">
                                        {if usage.cpu > 0.0 { format!("{:.1}%", usage.cpu) } else { "< 0.1%".to_string() }}
                                    </span></div>
                                    <div class="flex justify-between items-center"><span>"Current RAM Usage:"</span><span class="text-text-primary">
                                        {format!("{:.0} MB ({:.2} GB)", usage.ram_mb, usage.ram)}
                                    </span></div>
                                    <div class="flex justify-between items-center"><span>"Allocated RAM:"</span><span class="text-text-primary font-semibold">{format!("{gb} GB")}</span></div>
                                    <div class="mt-3 pt-3 border-t border-border">
                                        <div class="flex justify-between items-center"><span>"Usage Percentage:"</span><span class="text-text-primary">
                                            {format!("{:.1}%", usage.ram_mb / (gb * 1024.0) * 100.0)}
                                        </span></div>
                                    </div>
                                </div>
                                <p class="text-xs text-text-muted font-mono mt-4">"Note: CPU usage may show 0% on Windows. RAM usage reflects actual memory consumption by the server process."</p>
                            </div>
                        }
                    })}

                    <div class="system-card p-6 border-2 border-red-500/30">
                        <h3 class="text-sm font-semibold text-red-400 font-mono mb-4 uppercase tracking-wider">"Danger Zone"</h3>
                        <div class="space-y-4">
                            <div>
                                <p class="text-xs text-text-muted font-mono mb-4">"Permanently delete this server and all its files. This action cannot be undone."</p>
                                <button on:click=delete class=move || if d.confirm_delete.get() {
                                    "bg-red-500 hover:bg-red-600 px-6 py-3 rounded font-mono text-sm uppercase tracking-wider transition-colors text-white w-full press"
                                } else {
                                    "bg-red-500/20 hover:bg-red-500/30 border-2 border-red-500/50 px-6 py-3 rounded font-mono text-sm uppercase tracking-wider transition-colors text-red-400 w-full press"
                                }>
                                    {move || if d.confirm_delete.get() { "CONFIRM DELETE SERVER" } else { "DELETE SERVER" }}
                                </button>
                                {move || d.confirm_delete.get().then(|| view! {
                                    <p class="text-xs text-red-400 font-mono mt-2 text-center">"Click again to confirm deletion"</p>
                                })}
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    }
}
