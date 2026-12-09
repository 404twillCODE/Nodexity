//! The console tab.
use super::console_utils::{has_server_timestamp, highlight, log_level, strip_ansi, Level};
use super::{copy_text, Detail, Tab};
use crate::{api, parts::ToggleSwitch, state::{use_app, Tone}};
use leptos::{html, prelude::*, task::spawn_local};
use serde_json::json;
use std::{sync::Arc, time::Duration};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Stdout,
    Stderr,
    Command,
}

#[derive(Clone)]
struct Line {
    id: u64,
    text: Arc<str>,
    time: Arc<str>,
    kind: Kind,
    level: Option<Level>,
}

impl PartialEq for Line {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

const COMMANDS: [&str; 30] = [
    "help", "list", "stop", "kick", "ban", "pardon", "ban-ip", "pardon-ip",
    "whitelist", "op", "deop", "tp", "give", "gamemode", "time", "weather",
    "difficulty", "gamerule", "say", "tell", "me", "seed", "save-all", "save-on",
    "save-off", "reload", "plugins", "version", "tps", "mspt",
];

/// Console state, kept while other tabs are open.
#[derive(Clone, Copy)]
pub(crate) struct Console {
    lines: RwSignal<Vec<Line>>,
    next_id: StoredValue<u64>,
    max: Memo<usize>,
    input: RwSignal<String>,
    search: RwSignal<String>,
    debounced: RwSignal<String>,
    filter: RwSignal<String>,
    history: RwSignal<Vec<String>>,
    history_index: RwSignal<Option<usize>>,
    chat: RwSignal<bool>,
    auto_scroll: RwSignal<bool>,
    user_scrolled: StoredValue<bool>,
    sending: StoredValue<bool>,
    output: NodeRef<html::Div>,
    input_ref: NodeRef<html::Input>,
    search_ref: NodeRef<html::Input>,
}

fn now_time() -> Arc<str> {
    // Not navigator.language: under LANG=C it is "C", which throws and left the console empty.
    String::from(js_sys::Date::new_0().to_locale_time_string("default")).into()
}

impl Console {
    fn line(&self, text: &str, time: Arc<str>, kind: Kind) -> Line {
        let id = self.next_id.get_value() + 1;
        self.next_id.set_value(id);
        Line { id, level: log_level(text), text: text.into(), time, kind }
    }

    fn cleaned(&self, raw: &[&str], kind: Kind) -> Vec<Line> {
        let time = now_time();
        raw.iter()
            .filter_map(|text| {
                let text = strip_ansi(text);
                let text = text.trim();
                (!text.is_empty()).then(|| self.line(text, time.clone(), kind))
            })
            .collect()
    }

    fn append(&self, new: Vec<Line>) {
        if new.is_empty() {
            return;
        }
        let Some(max) = self.max.try_get_untracked() else { return };
        self.lines.try_update(|all| {
            all.extend(new);
            let extra = all.len().saturating_sub(max);
            all.drain(..extra);
        });
    }

    fn scroll_to_bottom(&self) {
        if let Some(Some(el)) = self.output.try_get_untracked() {
            el.set_scroll_top(el.scroll_height());
        }
    }

    /// Scrolls after the browser has laid out, so the height is right.
    fn scroll_after_paint(self) {
        request_animation_frame(move || request_animation_frame(move || self.scroll_to_bottom()));
    }

    /// Sends what is typed, as a command or, in chat mode, as a message.
    fn submit(self, server_name: String, running: bool) {
        let c = self;
        let text = c.input.with_untracked(|i| i.trim().to_string());
        if text.is_empty() || !running || c.sending.get_value() {
            return;
        }
        c.sending.set_value(true);
        let chat = c.chat.get_untracked();
        let command = if chat { format!("say {text}") } else { text.clone() };
        c.history.update(|h| {
            h.retain(|old| *old != command);
            h.insert(0, command.clone());
            h.truncate(50);
        });
        c.history_index.set(None);
        c.input.set(String::new());
        let shown = if chat { format!("[Chat] {text}") } else { format!("> {command}") };
        c.append(vec![c.line(&shown, now_time(), Kind::Command)]);
        spawn_local(async move {
            let result = api::reply("send_server_command", json!({ "serverName": server_name, "command": command })).await;
            if c.sending.try_set_value(false).is_some() {
                return;
            }
            if result["success"] != true {
                let error = format!("Error: {}", result["error"].as_str().unwrap_or("Unable to send command"));
                c.append(vec![c.line(&error, now_time(), Kind::Stderr)]);
            }
            c.focus_input();
        });
    }

    /// The newest lines for the overview's console panel: (number, time, text, extra class).
    pub(crate) fn tail(&self, most: usize) -> Vec<(u64, Arc<str>, Arc<str>, &'static str)> {
        self.lines.with(|all| all[all.len().saturating_sub(most)..].iter().map(|l| {
            let class = match (l.level, l.kind) {
                (Some(Level::Error), _) => "is-error",
                (Some(Level::Warn), _) => "is-warning",
                (_, Kind::Command) => "is-command",
                _ => "",
            };
            (l.id, l.time.clone(), l.text.clone(), class)
        }).collect())
    }

    /// Who is on and what happened, as far as the lines still held can tell.
    pub(crate) fn story(&self) -> crate::layout::Story {
        self.lines.with(|all| crate::layout::story(all.iter().filter(|l| l.kind != Kind::Command).map(|l| (&*l.time, &*l.text))))
    }

    pub(crate) fn typed(&self) -> RwSignal<String> {
        self.input
    }

    pub(crate) fn send_typed(self, server_name: String, running: bool) {
        // The panel has no message mode, so it always sends commands.
        self.chat.set(false);
        self.submit(server_name, running);
    }

    fn focus_input(&self) {
        if let Some(Some(input)) = self.input_ref.try_get_untracked() {
            let _ = input.focus();
        }
    }
}

/// Sets up the console for one server: stored log, live lines and keyboard shortcuts.
pub(crate) fn use_console(name: StoredValue<String>, tab: RwSignal<Tab>) -> Console {
    let app = use_app();
    let max = Memo::new(move |_| app.settings.with(|s| s["maxConsoleLines"].as_u64().filter(|n| *n > 0).unwrap_or(1000) as usize));
    let console = Console {
        lines: RwSignal::new(Vec::new()),
        next_id: StoredValue::new(0),
        max,
        input: RwSignal::new(String::new()),
        search: RwSignal::new(String::new()),
        debounced: RwSignal::new(String::new()),
        filter: RwSignal::new("all".into()),
        history: RwSignal::new(Vec::new()),
        history_index: RwSignal::new(None),
        chat: RwSignal::new(false),
        auto_scroll: RwSignal::new(true),
        user_scrolled: StoredValue::new(false),
        sending: StoredValue::new(false),
        output: NodeRef::new(),
        input_ref: NodeRef::new(),
        search_ref: NodeRef::new(),
    };

    let wanted_scroll = Memo::new(move |_| app.setting_bool("consoleAutoScroll", true));
    Effect::new(move |_| console.auto_scroll.set(wanted_scroll.get()));

    Effect::new(move |_| {
        let max = max.get();
        spawn_local(async move {
            let Some(server_name) = name.try_get_value() else { return };
            let result = api::reply("get_server_logs", json!({ "serverName": server_name, "maxLines": max })).await;
            if result["success"] != true || console.lines.try_with_untracked(|_| ()).is_none() {
                return;
            }
            let Some(stored) = result["lines"].as_array() else { return };
            let raw: Vec<&str> = stored.iter().filter_map(|l| l.as_str()).collect();
            let mut lines = console.cleaned(&raw, Kind::Stdout);
            let extra = lines.len().saturating_sub(max);
            lines.drain(..extra);
            console.lines.set(lines);
        });
    });
    api::send("setup_log_streaming", json!({ "serverName": name.get_value() }));

    api::listen("server-log", move |event| {
        if name.try_with_value(|n| event["serverName"] == n.as_str()) != Some(true) {
            return;
        }
        let kind = if event["type"] == "stderr" { Kind::Stderr } else { Kind::Stdout };
        let raw: Vec<&str> = event["data"].as_str().unwrap_or("").split('\n').collect();
        console.append(console.cleaned(&raw, kind));
    });

    let pending = StoredValue::new_local(None::<TimeoutHandle>);
    Effect::new(move |_| {
        let query = console.search.get();
        if let Some(old) = pending.get_value() {
            old.clear();
        }
        pending.set_value(set_timeout_with_handle(move || { console.debounced.try_set(query); }, Duration::from_millis(150)).ok());
    });

    Effect::new(move |_| {
        if tab.get() == Tab::Console {
            console.user_scrolled.set_value(false);
            console.scroll_after_paint();
        }
    });
    Effect::new(move |_| {
        let any = console.lines.with(|l| !l.is_empty());
        if console.auto_scroll.get() && any && !console.user_scrolled.get_value() {
            console.scroll_after_paint();
        }
    });

    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if !(e.ctrl_key() || e.meta_key()) || tab.try_get_untracked() != Some(Tab::Console) {
            return;
        }
        match e.key().as_str() {
            "f" => {
                e.prevent_default();
                if let Some(input) = console.search_ref.get_untracked() {
                    let _ = input.focus();
                    input.select();
                }
            }
            "k" => {
                e.prevent_default();
                console.lines.set(Vec::new());
            }
            _ => {}
        }
    });
    on_cleanup(move || {
        keys.remove();
        if let Some(Some(timer)) = pending.try_get_value() {
            timer.clear();
        }
    });
    console
}

#[component]
pub(crate) fn ConsoleTab(d: Detail) -> impl IntoView {
    let app = use_app();
    let c = d.console;
    let running = d.running;

    // Without a search only the last 500 lines are drawn; a search shows every match.
    let visible = Memo::new(move |_| {
        let filter = c.filter.get();
        let query = c.debounced.get();
        let searching = !query.trim().is_empty();
        let query = query.to_lowercase();
        c.lines.with(|lines| {
            let mut found: Vec<Line> = lines.iter().rev()
                .filter(|l| match filter.as_str() {
                    "all" => true,
                    "stderr" => l.level == Some(Level::Error),
                    "warn" => l.level == Some(Level::Warn),
                    "command" => l.kind == Kind::Command,
                    _ => l.kind == Kind::Stdout,
                })
                .filter(|l| !searching || l.text.to_lowercase().contains(&query) || l.time.to_lowercase().contains(&query))
                .take(if searching { usize::MAX } else { 500 })
                .cloned()
                .collect();
            found.reverse();
            found
        })
    });
    let empty = Memo::new(move |_| visible.with(|v| v.is_empty()));
    let wrap = Memo::new(move |_| app.setting_bool("consoleWordWrap", true));
    let stamps = Memo::new(move |_| app.setting_bool("showTimestamps", true));
    let font = Memo::new(move |_| app.settings.with(|s| s["consoleFontSize"].as_f64().filter(|n| *n > 0.0).unwrap_or(13.0)));

    let suggestions = Memo::new(move |_| {
        let query = c.input.with(|i| i.trim().to_lowercase());
        if c.chat.get() || query.is_empty() {
            return Vec::new();
        }
        COMMANDS.iter().filter(|cmd| cmd.starts_with(&query)).take(5).copied().collect::<Vec<_>>()
    });

    let submit = move || c.submit(d.name.get_value(), running.get_untracked());

    let key_down = move |e: leptos::ev::KeyboardEvent| {
        let history = c.history.get_untracked();
        let index = c.history_index.get_untracked();
        match e.key().as_str() {
            "Enter" => {
                e.prevent_default();
                submit();
            }
            "ArrowUp" => {
                e.prevent_default();
                if !history.is_empty() {
                    let next = index.map_or(history.len() - 1, |i| i.saturating_sub(1));
                    c.history_index.set(Some(next));
                    c.input.set(history[next].clone());
                }
            }
            "ArrowDown" => {
                e.prevent_default();
                if let Some(i) = index {
                    match history.get(i + 1) {
                        Some(command) => {
                            c.history_index.set(Some(i + 1));
                            c.input.set(command.clone());
                        }
                        None => {
                            c.history_index.set(None);
                            c.input.set(String::new());
                        }
                    }
                }
            }
            "Tab" if !suggestions.with_untracked(Vec::is_empty) => {
                e.prevent_default();
                c.input.set(suggestions.with_untracked(|s| s[0].to_string()));
            }
            _ => {
                if index.is_some() {
                    c.history_index.set(None);
                }
            }
        }
    };

    let copy_logs = move |_| {
        let text = c.lines.with_untracked(|l| l.iter().map(|l| &*l.text).collect::<Vec<_>>().join("\n"));
        spawn_local(async move {
            if copy_text(&text).await {
                app.notify(Tone::Success, "Logs copied", "");
            } else {
                app.notify(Tone::Error, "Could not copy logs", "");
            }
        });
    };

    let row = move |line: Line| {
        let base = match (line.level, line.kind) {
            (Some(Level::Error), _) => "text-red-400 bg-red-400/10 hover:bg-red-400/15",
            (Some(Level::Warn), _) => "text-yellow-200 bg-yellow-400/5",
            (_, Kind::Command) => "text-accent bg-accent/10 hover:bg-accent/15",
            _ => "text-text-primary hover:bg-background-secondary/50",
        };
        let text = line.text.clone();
        let class = move || {
            let marked = c.debounced.with(|q| !q.is_empty() && text.to_lowercase().contains(&q.to_lowercase()));
            format!("group py-1 px-2 rounded transition-colors {base} {}", if marked { "ring-1 ring-accent/50" } else { "" })
        };
        let content = move || {
            let full = if stamps.get() && !has_server_timestamp(&line.text) {
                format!("[{}] {}", line.time, line.text)
            } else {
                line.text.to_string()
            };
            let query = c.debounced.get();
            if query.trim().is_empty() {
                full.into_any()
            } else {
                highlight(&full, &query).into_iter().map(|(part, hit)| if hit {
                    view! { <mark class="bg-accent/30 text-accent">{part}</mark> }.into_any()
                } else {
                    part.into_any()
                }).collect_view().into_any()
            }
        };
        view! {
            <div class=class>
                <span class=move || if wrap.get() { "whitespace-pre-wrap break-words" } else { "whitespace-pre" }>{content}</span>
            </div>
        }
    };

    let cannot_send = move || !running.get() || c.input.with(|i| i.trim().is_empty());

    view! {
        <div class="grid grid-rows-[auto_1fr_auto] h-full min-h-0 bg-background overflow-hidden">
            <div class="console-toolbar border-b border-border p-3 bg-background-secondary/50">
                <div class="overview-section-heading"><div><h2>"Server console"</h2><p>"Watch what your server is doing. Use the shortcuts below or type a command."</p></div><button type="button" class="btn-secondary" on:click=copy_logs>"Copy logs"</button></div>
                <div class="flex items-center gap-3 mb-2">
                    <div class="flex-1 relative">
                        <input
                            aria-label="Search console"
                            data-console-search=d.name.get_value()
                            node_ref=c.search_ref
                            type="text"
                            prop:value=move || c.search.get()
                            on:input=move |e| c.search.set(event_target_value(&e))
                            placeholder="Search console... (Ctrl+F)"
                            class="w-full bg-background border border-border px-4 py-2 pl-10 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 rounded transition-colors"
                        />
                        <svg class="absolute left-3 top-1/2 transform -translate-y-1/2 w-4 h-4 text-text-muted" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
                        </svg>
                        {move || (!c.search.with(String::is_empty)).then(|| view! {
                            <button on:click=move |_| c.search.set(String::new())
                                class="absolute right-3 top-1/2 transform -translate-y-1/2 text-text-muted hover:text-text-primary transition-colors">
                                <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
                                </svg>
                            </button>
                        })}
                    </div>
                    <select aria-label="Filter log level" prop:value=move || c.filter.get()
                        on:change=move |e| c.filter.set(event_target_value(&e)) class="select-custom">
                        {[("all", "All messages"), ("stdout", "Output"), ("stderr", "Errors"), ("warn", "Warnings"), ("command", "Commands")]
                            .map(|(value, label)| view! { <option value=value selected=c.filter.get_untracked() == value>{label}</option> })
                            .collect_view()}
                    </select>
                </div>
            </div>

            <div
                node_ref=c.output
                class="console-output min-h-0 overflow-y-auto overflow-x-auto font-mono text-sm custom-scrollbar p-4"
                aria-label="Server log output"
                style=move || format!("font-size: {}px; font-family: Consolas, \"Courier New\", monospace;", font.get())
                on:scroll=move |_| {
                    if let Some(el) = c.output.get_untracked() {
                        c.user_scrolled.set_value(el.scroll_height() - el.scroll_top() - el.client_height() >= 50);
                    }
                }
            >
                <Show
                    when=move || !empty.get()
                    fallback=move || view! {
                        <div class="text-text-muted text-sm text-center py-8">
                            {move || if !running.get() {
                                "Start the server to see console output"
                            } else if !c.search.with(String::is_empty) {
                                "No lines match your search."
                            } else {
                                "Console output will appear here..."
                            }}
                        </div>
                    }
                >
                    <div class="space-y-0">
                        <For each=move || visible.get() key=|l| l.id children=row />
                    </div>
                </Show>
            </div>

            <div class="border-t border-border p-4 bg-background-secondary/50">
                <form on:submit=move |e| { e.prevent_default(); submit(); } class="space-y-2">
                    <div class="console-shortcuts" aria-label="Command shortcuts">
                        {[("Who’s online?", "list"), ("Save world", "save-all"), ("Command help", "help")].map(|(label, command)| view! {
                            <button type="button" disabled=move || !running.get() on:click=move |_| {
                                c.chat.set(false);
                                c.input.set(command.into());
                                c.focus_input();
                            }>{label}</button>
                        }).collect_view()}
                        <span>{move || if c.chat.get() { "Message every player in the game." } else { "Commands run as the server. No / needed." }}</span>
                    </div>
                    {move || (!suggestions.with(Vec::is_empty)).then(|| view! {
                        <div class="flex gap-2 flex-wrap">
                            {suggestions.get().into_iter().map(|suggestion| view! {
                                <button type="button" on:click=move |_| {
                                    c.input.set(suggestion.into());
                                    c.focus_input();
                                } class="px-3 py-1 bg-accent/10 border border-accent/30 text-accent text-xs font-mono rounded hover:bg-accent/20 transition-colors fade-in press">
                                    {suggestion}
                                </button>
                            }).collect_view()}
                        </div>
                    })}

                    <div class="flex gap-2 items-center">
                        <div class="flex-1 relative">
                            <input
                                aria-label=move || if c.chat.get() { "Message players" } else { "Server command" }
                                node_ref=c.input_ref
                                type="text"
                                prop:value=move || c.input.get()
                                on:input=move |e| c.input.set(event_target_value(&e))
                                on:keydown=key_down
                                placeholder=move || if !running.get() {
                                    "Server must be running to send commands".to_string()
                                } else if c.chat.get() {
                                    "Type a message to send in chat...".to_string()
                                } else {
                                    format!("Enter command for {}... (↑↓ for history, Tab for autocomplete)", d.server_name())
                                }
                                disabled=move || !running.get()
                                class="w-full bg-background border border-border px-4 py-3 pl-10 pr-12 text-text-primary font-mono text-sm focus:outline-none focus:border-accent/50 disabled:opacity-50 disabled:cursor-not-allowed rounded-lg transition-all shadow-sm focus:shadow-md focus:shadow-accent/10"
                            />
                            <span class="absolute left-3 top-1/2 transform -translate-y-1/2 text-accent font-mono text-sm pointer-events-none">">"</span>
                            {move || c.history_index.get().map(|i| view! {
                                <span class="absolute right-3 top-1/2 transform -translate-y-1/2 text-text-muted text-xs font-mono">
                                    {format!("{}/{}", i + 1, c.history.with(Vec::len))}
                                </span>
                            })}
                        </div>
                        <button type="submit" disabled=cannot_send class="btn-primary disabled:opacity-50 disabled:cursor-not-allowed px-6 py-3"
                            class:press=move || !cannot_send()>"SEND"</button>
                    </div>
                    <div class="flex items-center justify-between flex-wrap gap-2">
                        <div class="flex items-center gap-4 text-xs text-text-muted font-mono">
                            <span>"↑↓ History"</span>
                            <span>"•"</span>
                            <span>"Tab Autocomplete"</span>
                        </div>
                        <div class="flex items-center gap-3">
                            <div class="flex items-center gap-2 text-text-secondary font-mono text-xs">
                                <span>"Auto-scroll"</span>
                                <ToggleSwitch
                                    checked=c.auto_scroll
                                    on_change=move |checked| {
                                        c.auto_scroll.set(checked);
                                        if checked {
                                            c.user_scrolled.set_value(false);
                                            c.scroll_to_bottom();
                                        }
                                        app.save_settings(json!({ "consoleAutoScroll": checked }));
                                    }
                                    label="Auto-scroll console"
                                />
                            </div>
                            <span class="text-text-muted font-mono text-xs">
                                {move || format!("{} / {} lines{}", visible.with(Vec::len), c.lines.with(Vec::len),
                                    if c.search.with(String::is_empty) { "" } else { " (filtered)" })}
                            </span>
                            <button type="button" class="text-xs text-accent font-mono" on:click=move |_| {
                                c.user_scrolled.set_value(false);
                                c.auto_scroll.set(true);
                                c.scroll_to_bottom();
                            }>"Jump to latest"</button>
                            <button type="button" on:click=move |_| c.lines.set(Vec::new())
                                class="text-xs text-text-muted font-mono hover:text-text-primary transition-colors px-3 py-1 rounded border border-border hover:border-accent/30">
                                "Clear view (Ctrl+K)"
                            </button>
                            <button type="button" on:click=move |_| c.chat.update(|on| *on = !*on)
                                class=move || format!("px-3 py-1 rounded text-xs font-mono transition-colors {}", if c.chat.get() {
                                    "bg-accent/20 border border-accent/40 text-accent"
                                } else {
                                    "bg-background-secondary/50 border border-border text-text-secondary hover:border-accent/30"
                                })>
                                {move || if c.chat.get() { "Switch to commands" } else { "Message players" }}
                            </button>
                        </div>
                    </div>
                </form>
            </div>
        </div>
    }
}
