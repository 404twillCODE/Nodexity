//! CPU, memory, disk and player totals across all servers.
use crate::{api, state::use_app};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Copy, Default)]
struct Stats {
    cpu: f64,
    ram: f64,
    ram_mb: f64,
    disk_gb: f64,
    online: u64,
    max: u64,
    running: usize,
    total: usize,
}

impl Stats {
    fn differs(&self, last: &Stats) -> bool {
        (last.cpu - self.cpu).abs() > 0.5
            || (last.ram_mb - self.ram_mb).abs() > 10.0
            || (last.disk_gb - self.disk_gb).abs() > 0.01
            || (last.online, last.max, last.running, last.total) != (self.online, self.max, self.running, self.total)
    }
}

fn percent(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { (part / whole * 100.0).min(100.0) } else { 0.0 }
}

#[component]
pub fn AggregateStatsPanel(scrolling: StoredValue<bool>) -> impl IntoView {
    let app = use_app();
    let stats = RwSignal::new(None::<Stats>);
    let disk_used = RwSignal::new(0.0_f64);
    let disk_total = RwSignal::new(0.0_f64);
    let memory_mb = RwSignal::new(0.0_f64);
    let disk_seen = Memo::new(move |_| disk_used.get());
    let rate = Memo::new(move |_| app.settings.with(|s| s["statusRefreshRate"].as_f64().unwrap_or(2.0).clamp(1.0, 10.0)));

    let load_usage = move || {
        if scrolling.try_get_value() != Some(false) {
            return;
        }
        let Some(servers) = app.servers.try_get_untracked() else { return };
        let Some(disk_gb) = disk_used.try_get_untracked() else { return };
        spawn_local(async move {
            let usage = api::reply("get_all_servers_usage", json!({})).await;
            if usage["success"] != true {
                return;
            }
            let mut next = Stats {
                cpu: usage["totalCPU"].as_f64().unwrap_or(0.0),
                ram: usage["totalRAM"].as_f64().unwrap_or(0.0),
                ram_mb: usage["totalRAMMB"].as_f64().unwrap_or(0.0),
                disk_gb,
                total: servers.len(),
                ..Stats::default()
            };
            for server in servers.iter().filter(|s| s.status == "RUNNING") {
                next.running += 1;
                let players = api::reply("get_player_count", json!({ "serverName": server.id })).await;
                if players["success"] == true {
                    if let Some(online) = players["online"].as_u64() {
                        next.online += online;
                        next.max += players["max"].as_u64().unwrap_or(0);
                    }
                }
            }
            // Players but no reported maximum: treat the maximum as at least those online.
            if next.online > 0 && next.max == 0 {
                next.max = next.online;
            }
            if stats.try_get_untracked().is_some_and(|last| last.map_or(true, |last| next.differs(&last))) {
                stats.try_set(Some(next));
            }
        });
    };
    let load_disk = move || {
        spawn_local(async move {
            let disk = api::reply("get_servers_disk_usage", json!({})).await;
            if disk["success"] == true {
                disk_used.try_set(disk["totalSizeGB"].as_f64().unwrap_or(0.0));
            }
        });
    };
    let load_system = move || {
        spawn_local(async move {
            let (Ok(info), Ok(settings)) = (
                api::call::<Value>("get_system_info", json!({})).await,
                api::call::<Value>("get_app_settings", json!({})).await,
            ) else {
                return;
            };
            let free = info["memory"]["freeGB"].as_f64().filter(|v| *v > 0.0);
            if let Some(gb) = free.or_else(|| info["memory"]["totalGB"].as_f64().filter(|v| *v > 0.0)) {
                memory_mb.try_set(gb * 1024.0);
            }
            let Some(drives) = info["drives"].as_array().filter(|d| !d.is_empty()) else { return };
            let directory = settings["serversDirectory"].as_str().unwrap_or("").to_lowercase();
            let found = drives.iter().find(|d| {
                d["letter"].as_str().is_some_and(|l| !l.is_empty() && directory.starts_with(&l.to_lowercase()))
            });
            let total = found
                .and_then(|d| d["totalGB"].as_f64())
                .unwrap_or_else(|| drives.iter().map(|d| d["totalGB"].as_f64().unwrap_or(0.0)).sum());
            disk_total.try_set(total);
        });
    };

    let timers = StoredValue::new_local(Vec::<IntervalHandle>::new());
    let clear = move || {
        timers.try_update_value(|all| all.drain(..).for_each(|t| t.clear()));
    };
    Effect::new(move |_| {
        app.servers.track();
        disk_seen.track();
        // No faster than every 2s, even with several servers running.
        let every = Duration::from_secs_f64(rate.get().max(2.0));
        clear();
        load_usage();
        load_disk();
        load_system();
        let started = [set_interval_with_handle(load_usage, every), set_interval_with_handle(load_disk, Duration::from_secs(20))];
        timers.update_value(|all| all.extend(started.into_iter().flatten()));
    });
    on_cleanup(move || {
        if let Some(all) = timers.try_get_value() {
            all.into_iter().for_each(|t| t.clear());
        }
    });

    let ready = Memo::new(move |_| stats.with(Option::is_some));
    let now = move || stats.get().unwrap_or_default();
    let label = "flex items-center gap-2 text-xs text-text-muted font-mono uppercase tracking-wider mb-2";
    let value = "text-2xl font-semibold text-text-primary font-mono";
    let small = "text-xs text-text-muted font-mono mt-1";
    let track = "mt-3 h-1.5 w-full rounded-full bg-background-secondary";

    move || ready.get().then(|| view! {
        <div class="app-metrics fade-in">
            <div class="app-metrics-grid">
                <div class="app-metric">
                    <div class=label>
                        <svg class="h-4 w-4 text-accent" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                            <rect x="7" y="7" width="10" height="10" rx="2" />
                            <path stroke-linecap="round" stroke-linejoin="round" d="M9 1v4M15 1v4M9 19v4M15 19v4M1 9h4M1 15h4M19 9h4M19 15h4" />
                        </svg>
                        "CPU Usage"
                    </div>
                    <div class=value>{move || format!("{:.1}%", now().cpu)}</div>
                    <div class=track>
                        <div class="h-full rounded-full bg-accent transition-all" style=move || format!("width: {}%", now().cpu.min(100.0))></div>
                    </div>
                </div>
                <div class="app-metric">
                    <div class=label>
                        <svg class="h-4 w-4 text-accent" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                            <rect x="3" y="7" width="18" height="10" rx="2" />
                            <path stroke-linecap="round" stroke-linejoin="round" d="M7 11h2M11 11h2M15 11h2" />
                        </svg>
                        "RAM Usage"
                    </div>
                    <div class=value>{move || format!("{:.0} MB", now().ram_mb)}</div>
                    <div class=small>{move || format!("({:.2} GB)", now().ram)}</div>
                    <div class=track>
                        <div class="h-full rounded-full bg-accent/80 transition-all" style=move || format!("width: {}%", percent(now().ram_mb, memory_mb.get()))></div>
                    </div>
                </div>
                <div class="app-metric">
                    <div class=label>
                        <svg class="h-4 w-4 text-accent" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                            <rect x="3" y="5" width="18" height="14" rx="2" />
                            <circle cx="12" cy="12" r="3" />
                            <circle cx="12" cy="12" r="1" />
                        </svg>
                        "Disk Usage"
                    </div>
                    <div class=value>{move || {
                        let gb = disk_used.get();
                        if gb >= 1.0 { format!("{gb:.2} GB") } else { format!("{:.0} MB", gb * 1024.0) }
                    }}</div>
                    <div class=small>{move || format!("of {:.0} GB disk", disk_total.get())}</div>
                    <div class=track>
                        <div class="h-full rounded-full bg-accent/60 transition-all" style=move || format!("width: {}%", percent(disk_used.get(), disk_total.get()))></div>
                    </div>
                </div>
                <div class="app-metric">
                    <div class=label>
                        <svg class="h-4 w-4 text-accent" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2" />
                            <circle cx="9" cy="7" r="4" />
                            <path stroke-linecap="round" stroke-linejoin="round" d="M23 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75" />
                        </svg>
                        "Players"
                    </div>
                    <div class=value>{move || {
                        let s = now();
                        if s.max > 0 { format!("{} / {}", s.online, s.max) } else { s.online.to_string() }
                    }}</div>
                    <div class=track>
                        <div class="h-full rounded-full bg-accent transition-all" style=move || format!("width: {}%", percent(now().online as f64, now().max as f64))></div>
                    </div>
                    <div class=small>{move || format!("{} / {} servers running", now().running, now().total)}</div>
                </div>
            </div>
        </div>
    })
}
