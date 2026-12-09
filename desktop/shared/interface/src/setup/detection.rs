//! The first-time system scan.
use crate::api;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::time::Duration;

/// Name, title and description of each scan step.
const STAGES: [(&str, &str, &str); 4] = [
    ("CPU", "Detecting CPU", "Getting to know the processor behind your servers."),
    ("Memory", "Detecting memory", "Checking how much room your servers have to run."),
    ("Storage", "Detecting storage", "Finding a home for your servers, worlds, and backups."),
    ("Java", "Checking Java", "Looking for the runtime that powers Minecraft."),
];

fn scan_icon(kind: usize) -> impl IntoView {
    let shape = match kind {
        0 => view! { <rect x="6" y="6" width="12" height="12" rx="2" /><rect x="9" y="9" width="6" height="6" rx="1" /><path d="M9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3" /> }.into_any(),
        1 => view! { <rect x="3" y="6" width="18" height="11" rx="2" /><path d="M7 10v3m5-3v3m5-3v3M6 17v3m4-3v3m4-3v3m4-3v3" /> }.into_any(),
        2 => view! { <rect x="4" y="3" width="16" height="18" rx="2" /><circle cx="12" cy="10" r="4" /><path d="m12 10 4 4M8 18h.01M11 18h5" /> }.into_any(),
        3 => view! { <path d="M5 10h12v5a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5Zm12 1h1a3 3 0 0 1 0 6h-1M9 3c-3 2 3 2 0 5m5-5c-3 2 3 2 0 5M4 22h15" /> }.into_any(),
        _ => view! { <path d="m5 12 4 4L19 6" /> }.into_any(),
    };
    view! {
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{shape}</svg>
    }
}

/// A JSON string or number as plain text.
fn text(value: &Value) -> String {
    value.as_str().map_or_else(|| if value.is_null() { String::new() } else { value.to_string() }, str::to_string)
}

fn usage_bar(used: &Value, total: &Value, label: String) -> impl IntoView {
    let (used, total) = (used.as_f64().unwrap_or(0.0), total.as_f64().unwrap_or(0.0));
    let percentage = if total > 0.0 { (used / total * 100.0).clamp(0.0, 100.0) } else { 0.0 };
    view! {
        <div class="scan-usage" role="meter" aria-label=label aria-valuemin="0" aria-valuemax="100" aria-valuenow=percentage.round().to_string()>
            <div style:width=format!("{percentage}%")></div>
        </div>
    }
}

#[derive(Clone, Copy)]
struct Scan {
    app: crate::state::App,
    system: RwSignal<Value>,
    /// `{ installed, version }`, `Null` until checked.
    java: RwSignal<Value>,
    java_error: RwSignal<bool>,
    error: RwSignal<Option<&'static str>>,
    rechecking: RwSignal<bool>,
}

impl Scan {
    fn detect(self) {
        spawn_local(async move {
            if !js_sys::Reflect::has(&window(), &"__TAURI__".into()).unwrap_or(false) {
                self.error.try_set(Some("Open Nodexity on your desktop to scan this computer."));
                return;
            }
            let hardware = api::call::<Value>("get_system_info", json!({})).await;
            let runtime = api::call::<Value>("check_java", json!({})).await;
            let Ok(hardware) = hardware else {
                self.error.try_set(Some("We couldn’t read your system information. Try the scan again."));
                return;
            };
            self.system.try_set(hardware);
            match runtime {
                Ok(found) => {
                    self.java.try_set(found);
                }
                Err(_) => {
                    self.java.try_set(json!({ "installed": false, "version": null }));
                    self.java_error.try_set(true);
                }
            }
        });
    }

    fn recheck_java(self) {
        // Also the dashboard badge, which was filled in at app start.
        self.app.check_java();
        self.rechecking.set(true);
        spawn_local(async move {
            match api::call::<Value>("check_java", json!({})).await {
                Ok(found) => {
                    self.java.try_set(found);
                    self.java_error.try_set(false);
                }
                Err(_) => {
                    self.java_error.try_set(true);
                }
            }
            self.rechecking.try_set(false);
        });
    }

    fn result_body(self, index: usize) -> AnyView {
        let system = self.system.get_untracked();
        match index {
            0 => view! {
                <h2 class="scan-cpu-name">{text(&system["cpu"]["model"])}</h2>
                <div class="scan-facts">
                    <span><strong>{text(&system["cpu"]["cores"])}</strong>" cores"</span>
                    <span><strong>{text(&system["cpu"]["threads"])}</strong>" threads"</span>
                    <span>{text(&system["arch"])}</span>
                </div>
            }.into_any(),
            1 => {
                let memory = &system["memory"];
                view! {
                    <h2 class="scan-big-value">{text(&memory["totalGB"])}<span>"GB RAM"</span></h2>
                    <div class="scan-stat-row">
                        <span><strong>{text(&memory["freeGB"])}" GB"</strong>" available"</span>
                        <span>{text(&memory["usedGB"])}" GB in use"</span>
                    </div>
                    {usage_bar(&memory["usedGB"], &memory["totalGB"], "Memory in use".to_string())}
                }.into_any()
            }
            2 => {
                let drives = system["drives"].as_array().cloned().unwrap_or_default();
                if drives.is_empty() {
                    return view! { <p class="scan-empty-note">"No local drives reported. You can choose a storage folder in the next step."</p> }.into_any();
                }
                view! {
                    <div class="scan-drives custom-scrollbar">
                        {drives.iter().map(|drive| {
                            let (letter, label) = (text(&drive["letter"]), text(&drive["label"]));
                            let name = if label != letter { label.clone() } else { "Local drive".to_string() };
                            view! {
                                <div class="scan-drive">
                                    <div class="scan-stat-row"><strong title=label>{letter.clone()}" "{name}</strong><span>{text(&drive["totalGB"])}" GB"</span></div>
                                    {usage_bar(&drive["usedGB"], &drive["totalGB"], format!("{letter} storage in use"))}
                                    <div class="scan-drive-free">{text(&drive["freeGB"])}" GB available"</div>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }
            _ => {
                let found = Memo::new(move |_| self.java.with(|j| (j["installed"] == true, text(&j["version"]))));
                (move || {
                    let (installed, version) = found.get();
                    if installed {
                        let version = if version.is_empty() { "Installed".to_string() } else { version };
                        view! {
                            <h2 class="scan-big-value"><span class="scan-java-check">"✓"</span>" Java "<span>{version}</span></h2>
                            <p class="scan-empty-note">"Runtime found. The Java version needed depends on your Minecraft version."</p>
                        }.into_any()
                    } else {
                        view! {
                            <h2 class="scan-cpu-name">{move || if self.java_error.get() { "Couldn’t check Java" } else { "Java isn’t installed yet" }}</h2>
                            <p class="scan-empty-note">"Minecraft needs Java to start a server."</p>
                            <div class="scan-java-actions">
                                <button class="scan-small-button" on:click=move |_| self.recheck_java() disabled=move || self.rechecking.get()>
                                    {move || if self.rechecking.get() { "Checking…" } else { "Check again" }}
                                </button>
                            </div>
                        }.into_any()
                    }
                }).into_any()
            }
        }
    }
}

#[component]
pub fn Detection(on_next: Callback<()>) -> impl IntoView {
    let reduce = super::reduced_motion();
    let scan = Scan {
        app: crate::state::use_app(),
        system: RwSignal::new(Value::Null),
        java: RwSignal::new(Value::Null),
        java_error: RwSignal::new(false),
        error: RwSignal::new(None),
        rechecking: RwSignal::new(false),
    };
    let error = scan.error;
    let active_stage = RwSignal::new(0usize);
    let revealed_count = RwSignal::new(0usize);
    let has_system = Memo::new(move |_| scan.system.with(|s| !s.is_null()));
    let complete = Memo::new(move |_| active_stage.get() == STAGES.len());
    let installed = Memo::new(move |_| scan.java.with(|j| j["installed"] == true));
    let ready = Memo::new(move |_| complete.get() && installed.get());
    scan.detect();

    // Introduce the component first, reveal its real result, then give it time to be read.
    let timers = StoredValue::new(Vec::<TimeoutHandle>::new());
    let clear = move || {
        timers.try_update_value(|all| all.drain(..).for_each(|t| t.clear()));
    };
    Effect::new(move |_| {
        let stage = active_stage.get();
        let ready_to_run = has_system.get() && error.get().is_none() && !complete.get();
        clear();
        if !ready_to_run {
            return;
        }
        let reveal = set_timeout_with_handle(move || { revealed_count.try_set(stage + 1); }, Duration::from_millis(if reduce { 100 } else { 1000 }));
        let advance = set_timeout_with_handle(move || { active_stage.try_update(|s| *s += 1); }, Duration::from_millis(if reduce { 900 } else { 3100 }));
        timers.update_value(|all| all.extend([reveal, advance].into_iter().flatten()));
    });
    on_cleanup(clear);

    let retry = move || {
        error.set(None);
        scan.java_error.set(false);
        scan.system.set(Value::Null);
        scan.java.set(Value::Null);
        active_stage.set(0);
        revealed_count.set(0);
        scan.detect();
    };

    let current = move || active_stage.get().min(STAGES.len() - 1);
    let title = Memo::new(move |_| {
        if error.get().is_some() {
            "Let’s try that again"
        } else if complete.get() {
            if ready.get() { "System scan complete" } else { "One more thing: Java" }
        } else {
            STAGES[current()].1
        }
    });
    let description = move || {
        error.get().unwrap_or_else(|| {
            if !complete.get() {
                STAGES[current()].2
            } else if ready.get() {
                "Your system is detected. Next, choose how you want to set up Nodexity."
            } else {
                "Your hardware is ready. Download Java below to continue."
            }
        })
    };
    // Which icon animates in (4 stands for "complete"), and which one is drawn.
    let emblem = Memo::new(move |_| {
        let key = if complete.get() { 4 } else { active_stage.get() };
        let kind = if ready.get() { 4 } else { current().min(3) };
        (key, kind)
    });

    let stage_item = move |index: usize, name: &'static str| {
        let done = move || revealed_count.get() > index;
        let active = move || !complete.get() && active_stage.get() == index;
        let warning = move || done() && index == 3 && !installed.get();
        view! {
            <li class=move || format!("{} {} {}", if done() { "is-done" } else { "" }, if active() { "is-active" } else { "" }, if warning() { "has-warning" } else { "" })
                aria-current=move || active().then_some("step")>
                <span class="scan-stage-track"><span style:transform=move || format!("scaleX({})", if done() { "1" } else if active() { "0.35" } else { "0" })></span></span>
                <span class="scan-stage-label">
                    <span>
                        {move || if !done() { format!("0{}", index + 1) } else if warning() { "!".to_string() } else { "✓".to_string() }}
                        " "
                        <span>{name}</span>
                    </span>
                    <span>{move || if done() { if warning() { "Needs Java" } else { "Detected" } } else if active() { "Scanning" } else { "Up next" }}</span>
                </span>
            </li>
        }
    };

    let result_slot = move |index: usize, name: &'static str| {
        let revealed = Memo::new(move |_| revealed_count.get() > index && has_system.get());
        let missing = move || index == 3 && !installed.get();
        view! {
            <div class=move || format!("scan-result-slot {}", if revealed.get() { "is-revealed" } else { "" })>
                {move || if revealed.get() {
                    view! {
                        <article class=move || format!("scan-result {}", if active_stage.get() == index { "just-detected" } else { "" })>
                            <div class="scan-result-header">
                                <span>{scan_icon(index)}{match index { 0 => "Processor", 3 => "Java runtime", _ => name }}</span>
                                <span class=move || if missing() { "scan-warning-text" } else { "scan-detected-mark" }>
                                    {move || if missing() { "ACTION NEEDED" } else { "DETECTED" }}
                                </span>
                            </div>
                            {untrack(|| scan.result_body(index))}
                        </article>
                    }.into_any()
                } else {
                    view! {
                        <div class="scan-placeholder" aria-hidden="true">
                            {scan_icon(index)}
                            <span>{match index { 0 => "Your processor", 1 => "Your memory", 2 => "Your storage", _ => "Java runtime" }}</span>
                            <span class="scan-placeholder-line"></span>
                        </div>
                    }.into_any()
                }}
            </div>
        }
    };

    view! {
        <main class="setup-scan fade-in">
            <section class="scan-shell" aria-label="First-time system setup">
                <header class="scan-header">
                    <div class="scan-brand"><span class="scan-brand-mark">{scan_icon(0)}</span>" NODEXITY"</div>
                    <span class="scan-eyebrow">"FIRST-TIME SETUP "<span>"/"</span>" 01"</span>
                </header>

                <div class="scan-body custom-scrollbar">
                    <div class="scan-intro"><span class="scan-eyebrow">"WELCOME TO NODEXITY"</span><span class="scan-private">"Local scan · stays on this computer"</span></div>
                    <div class="scan-hero">
                        <div class=move || format!("scan-emblem {} {}",
                            if !complete.get() && error.get().is_none() && !reduce { "is-scanning" } else { "" },
                            if complete.get() && !ready.get() { "needs-java" } else { "" })>
                            {move || {
                                let (_, kind) = emblem.get();
                                view! { <span class="scan-icon-in">{scan_icon(kind)}</span> }
                            }}
                        </div>
                        <div class="scan-heading-area" aria-live="polite" aria-atomic="true">
                            {move || {
                                let shown = title.get();
                                view! {
                                    <div class="scan-title-in">
                                        <h1>{shown}</h1>
                                        <p>{description}</p>
                                    </div>
                                }
                            }}
                        </div>
                    </div>

                    <ol class="scan-stages" aria-label="System scan progress">
                        {STAGES.into_iter().enumerate().map(|(index, stage)| stage_item(index, stage.0)).collect_view()}
                    </ol>

                    <div class="scan-results" aria-label="Detected system specifications">
                        {STAGES.into_iter().enumerate().map(|(index, stage)| result_slot(index, stage.0)).collect_view()}
                    </div>

                    <Show when=move || complete.get()>
                        <section class="scan-java-downloads" aria-label="Java downloads">
                            <h2>"Java for every Minecraft version"</h2>
                            <p class="scan-empty-note">"All are selected. Download them now, or later in Settings."</p>
                            <crate::javaget::JavaDownloads on_done=Callback::new(move |()| scan.recheck_java()) />
                        </section>
                    </Show>
                </div>

                <footer class="scan-footer">
                    <span role="status" class=move || if ready.get() { "scan-ready" } else { "" }>
                        <span class="scan-status-dot"></span>
                        {move || if error.get().is_some() {
                            "Scan paused".to_string()
                        } else if complete.get() {
                            if ready.get() { "All checks complete" } else { "Java needs your attention" }.to_string()
                        } else {
                            format!("{} of 4 checks complete", revealed_count.get())
                        }}
                    </span>
                    <div class="scan-footer-actions">
                        {move || complete.get().then(|| view! {
                            <button class="scan-replay" on:click=move |_| { revealed_count.set(0); active_stage.set(0); }>"Replay scan"</button>
                        })}
                        {move || if error.get().is_some() {
                            view! { <button class="scan-continue" on:click=move |_| retry()>"Try again "<span aria-hidden="true">"↻"</span></button> }.into_any()
                        } else {
                            view! { <button class="scan-continue" disabled=move || !ready.get() on:click=move |_| on_next.run(())>"Continue "<span aria-hidden="true">"→"</span></button> }.into_any()
                        }}
                    </div>
                </footer>
            </section>
        </main>
    }
}
