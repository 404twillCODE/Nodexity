//! File browser and editor: text, hex and NBT.
use super::{code::CodeEditor, nbt::NbtEditor, typing};
use crate::{api, state::{use_app, App, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

fn is_binary_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".dat", ".dat_old", ".nbt"].iter().any(|ext| lower.ends_with(ext))
}

fn from_base64(text: &str) -> Vec<u8> {
    window().atob(text).map(|s| s.chars().map(|c| c as u8).collect()).unwrap_or_default()
}

fn to_base64(bytes: &[u8]) -> String {
    let text: String = bytes.iter().map(|&b| char::from(b)).collect();
    window().btoa(&text).unwrap_or_default()
}

fn hex_line(chunk: &[u8]) -> String {
    chunk.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

fn hex_dump(bytes: &[u8]) -> String {
    bytes
        .chunks(16)
        .enumerate()
        .map(|(i, chunk)| {
            let ascii: String = chunk.iter().map(|&b| if (32..127).contains(&b) { char::from(b) } else { '.' }).collect();
            format!("{:08x}  {:<48}  {ascii}", i * 16, hex_line(chunk))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn hex_editable(bytes: &[u8]) -> String {
    bytes.chunks(16).map(hex_line).collect::<Vec<_>>().join("\n")
}

fn parse_hex(text: &str) -> Option<Vec<u8>> {
    text.split_whitespace()
        .map(|t| (t.len() == 2 && t.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u8::from_str_radix(t, 16).ok()).flatten())
        .collect()
}

pub(super) fn format_size(bytes: f64) -> String {
    if bytes < 1024.0 {
        format!("{bytes} B")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else if bytes < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}

#[derive(Clone, Copy)]
struct Editor {
    server: StoredValue<String>,
    selected: RwSignal<Option<String>>,
    content: RwSignal<String>,
    /// The file on disk has Windows line endings.
    crlf: StoredValue<bool>,
    base64: RwSignal<Option<String>>,
    hex: RwSignal<String>,
    editing: RwSignal<bool>,
    saving: RwSignal<bool>,
    binary: RwSignal<bool>,
    gzipped: RwSignal<bool>,
    /// The NBT tree, meaningful while `nbt_format` is set.
    nbt: RwSignal<Value>,
    /// A load number and the format, so each loaded tree is drawn afresh.
    nbt_format: RwSignal<Option<(u32, String)>>,
    loads: StoredValue<u32>,
    /// Which file is being shown, so a slow reply for an earlier one is thrown away.
    ticket: StoredValue<u32>,
    /// True once what is on screen really came from the file. Nothing can be edited before that.
    loaded: RwSignal<bool>,
    /// What looked wrong when Save was pressed, and the text it was said about.
    warning: RwSignal<Option<(String, String)>>,
    /// Why the chosen file is not shown.
    refused: RwSignal<Option<String>>,
}

impl Editor {
    fn args(&self, path: &str) -> Value {
        json!({ "serverName": self.server.get_value(), "filePath": path })
    }

    fn clear(&self) {
        self.ticket.update_value(|t| *t += 1);
        self.loaded.set(false);
        self.editing.set(false);
        self.warning.set(None);
        self.refused.set(None);
        self.content.set(String::new());
        self.base64.set(None);
        self.hex.set(String::new());
        self.gzipped.set(false);
        self.nbt_format.set(None);
        self.nbt.set(Value::Null);
    }

    fn current(&self, ticket: u32) -> bool {
        self.ticket.try_get_value() == Some(ticket)
    }

    async fn read_bytes(self, path: String, ticket: u32) {
        let Some(server) = self.server.try_get_value() else { return };
        let result = api::reply("read_server_file_binary", json!({ "serverName": server, "filePath": path })).await;
        if result["success"] == true && self.current(ticket) {
            if let Some(content) = result["contentBase64"].as_str() {
                self.base64.try_set(Some(content.to_string()));
                self.gzipped.try_set(result["wasGzipped"] == true);
                self.loaded.try_set(true);
            }
        }
    }

    fn open_file(self, name: &str, path: String) {
        self.selected.set(Some(path.clone()));
        self.clear();
        let binary = is_binary_name(name);
        self.binary.set(binary);
        let args = self.args(&path);
        let ticket = self.ticket.get_value();
        spawn_local(async move {
            if binary {
                let mut result = api::reply("read_server_file_nbt", args).await;
                if !self.current(ticket) {
                    return;
                }
                let format = result["type"].as_str().unwrap_or("").to_string();
                if result["success"] == true && result["parsed"].is_object() && !format.is_empty() {
                    let Some(load) = self.loads.try_get_value() else { return };
                    self.loads.set_value(load + 1);
                    self.nbt.try_set(result["parsed"].take());
                    self.nbt_format.try_set(Some((load + 1, format)));
                    self.loaded.try_set(true);
                } else {
                    self.read_bytes(path, ticket).await;
                }
            } else {
                let result = api::reply("read_server_file", args).await;
                if result["success"] == true && self.current(ticket) {
                    let (text, crlf) = typing::from_file(result["content"].as_str().unwrap_or(""));
                    self.crlf.try_set_value(crlf);
                    self.content.try_set(text);
                    self.loaded.try_set(true);
                } else if self.current(ticket) {
                    self.refused.try_set(Some(result["error"].as_str().unwrap_or("Unable to open the file.").to_string()));
                }
            }
        });
    }

    /// Text files get a second look first; a second press of Save keeps them as they are.
    fn check_then_save(self, app: App) {
        let Some(path) = self.selected.get_untracked() else { return };
        let plain = !self.binary.get_untracked() && self.nbt_format.with_untracked(Option::is_none);
        let content = self.content.get_untracked();
        let seen = self.warning.with_untracked(|w| w.as_ref().is_some_and(|w| w.1 == content));
        if !plain || seen || !self.loaded.get_untracked() {
            self.warning.set(None);
            return self.save(app);
        }
        self.saving.set(true);
        let ticket = self.ticket.get_value();
        spawn_local(async move {
            let name = path.rsplit('/').next().unwrap_or("").to_string();
            let found = api::call::<Option<String>>("check_text", json!({ "fileName": name, "content": content })).await;
            if !self.current(ticket) {
                self.saving.try_set(false);
                return;
            }
            match found.ok().flatten() {
                Some(problem) => {
                    self.warning.try_set(Some((problem, content)));
                    self.saving.try_set(false);
                }
                None => {
                    self.warning.try_set(None);
                    self.save(app);
                }
            }
        });
    }

    fn save(self, app: App) {
        let Some(path) = self.selected.get_untracked() else { return };
        if !self.loaded.get_untracked() {
            return;
        }
        self.saving.set(true);
        let mut args = self.args(&path);
        let mut new_base64 = None;
        let command = if self.nbt_format.with_untracked(Option::is_some) {
            args["parsed"] = self.nbt.get_untracked();
            "write_server_file_nbt"
        } else if self.binary.get_untracked() {
            let Some(bytes) = self.hex.with_untracked(|t| parse_hex(t)) else {
                app.notify(Tone::Error, "Invalid hex", "Hex content must be pairs of hex digits (00-ff) separated by spaces or newlines.");
                self.saving.set(false);
                return;
            };
            let content = to_base64(&bytes);
            args["contentBase64"] = json!(content);
            args["wasGzipped"] = json!(self.gzipped.get_untracked());
            new_base64 = Some(content);
            "write_server_file_binary"
        } else {
            args["content"] = json!(typing::to_file(&self.content.get_untracked(), self.crlf.get_value()));
            "write_server_file"
        };
        spawn_local(async move {
            let result = api::reply(command, args).await;
            if result["success"] == true {
                if let Some(content) = new_base64 {
                    self.base64.try_set(Some(content));
                }
                self.editing.try_set(false);
                app.notify(Tone::Success, "File saved", "Changes have been written to disk.");
            } else {
                let error = result["error"].as_str().filter(|e| !e.is_empty()).unwrap_or("Unable to save the file.");
                app.notify(Tone::Error, "Save failed", error);
            }
            self.saving.try_set(false);
        });
    }
}

#[component]
pub fn FileEditor(server_name: String, #[prop(optional, into)] initial_path: String) -> impl IntoView {
    let app = use_app();
    let ed = Editor {
        server: StoredValue::new(server_name),
        selected: RwSignal::new(None),
        content: RwSignal::new(String::new()),
        crlf: StoredValue::new(false),
        base64: RwSignal::new(None),
        hex: RwSignal::new(String::new()),
        editing: RwSignal::new(false),
        saving: RwSignal::new(false),
        binary: RwSignal::new(false),
        gzipped: RwSignal::new(false),
        nbt: RwSignal::new(Value::Null),
        nbt_format: RwSignal::new(None),
        loads: StoredValue::new(0),
        ticket: StoredValue::new(0),
        loaded: RwSignal::new(false),
        warning: RwSignal::new(None),
        refused: RwSignal::new(None),
    };
    let current = RwSignal::new(initial_path);
    let files = RwSignal::new(Vec::<Value>::new());
    let loading = RwSignal::new(false);
    Effect::new(move |_| {
        let args = ed.args(&current.get());
        loading.set(true);
        spawn_local(async move {
            let result = api::reply("get_server_files", args).await;
            if result["success"] == true {
                files.try_set(result["items"].as_array().cloned().unwrap_or_default());
            }
            loading.try_set(false);
        });
    });
    let go_back = move |_| {
        let path = current.get_untracked();
        let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        parts.pop();
        current.set(parts.join("/"));
    };
    let click = move |name: &str, path: String, directory: bool| {
        if directory {
            current.set(path);
            ed.selected.set(None);
            ed.clear();
            ed.binary.set(false);
        } else {
            ed.open_file(name, path);
        }
    };
    let has_nbt = Memo::new(move |_| ed.nbt_format.with(Option::is_some));
    let has_selection = Memo::new(move |_| ed.selected.with(Option::is_some));
    let save_button = move || view! {
        <button on:click=move |_| ed.check_then_save(app) disabled=move || ed.saving.get()
            class=move || if ed.saving.get() { "btn-primary text-xs px-3 py-1 disabled:opacity-50" } else { "btn-primary text-xs px-3 py-1 disabled:opacity-50 press" }>
            {move || if ed.saving.get() { "Saving..." } else if ed.warning.with(|w| w.as_ref().is_some_and(|w| ed.content.with(|c| *c == w.1))) { "Save anyway" } else { "Save" }}
        </button>
    };

    let browser = move || if loading.get() {
        view! { <div class="text-text-muted font-mono text-sm">"Loading..."</div> }.into_any()
    } else {
        view! {
            <div class="space-y-1">
                {files.get().into_iter().map(|file| {
                    let text = |key: &str| file[key].as_str().unwrap_or("").to_string();
                    let (name, path, directory) = (text("name"), text("path"), file["type"] == "directory");
                    let size = (file["type"] == "file").then(|| format_size(file["size"].as_f64().unwrap_or(0.0)));
                    let (label, own, target) = (name.clone(), path.clone(), path);
                    view! {
                        <button on:click=move |_| click(&name, target.clone(), directory)
                            class=move || format!("w-full text-left px-3 py-2 text-sm font-mono rounded transition-colors hover:translate-x-0.5 {}",
                                if ed.selected.with(|s| s.as_deref() == Some(own.as_str())) { "bg-accent/20 text-accent" }
                                else { "text-text-secondary hover:bg-background hover:text-text-primary" })>
                            <div class="flex items-center gap-2">
                                <span>{if directory { "📁" } else { "📄" }}</span>
                                <span class="flex-1 truncate">{label}</span>
                                {size.map(|s| view! { <span class="text-xs text-text-muted">{s}</span> })}
                            </div>
                        </button>
                    }
                }).collect_view()}
            </div>
        }.into_any()
    };

    let buttons = move || if has_nbt.get() {
        view! {
            <button on:click=move |_| {
                    ed.nbt_format.set(None);
                    ed.loaded.set(false);
                    if let Some(path) = ed.selected.get_untracked() {
                        spawn_local(ed.read_bytes(path, ed.ticket.get_value()));
                    }
                }
                class="btn-secondary text-xs px-3 py-1 press">"View as hex"</button>
            {save_button()}
        }.into_any()
    } else if ed.editing.get() {
        view! {
            <button on:click=move |_| {
                    ed.editing.set(false);
                    if ed.binary.get_untracked() && ed.base64.with_untracked(Option::is_some) {
                        ed.hex.set(String::new());
                    } else if let Some(path) = ed.selected.get_untracked() {
                        let name = path.rsplit('/').next().unwrap_or("").to_string();
                        ed.open_file(&name, path);
                    }
                }
                class="btn-secondary text-xs px-3 py-1 press">"Cancel"</button>
            {save_button()}
        }.into_any()
    } else {
        view! {
            <button on:click=move |_| {
                    if ed.binary.get_untracked() {
                        if let Some(content) = ed.base64.get_untracked() {
                            ed.hex.set(hex_editable(&from_base64(&content)));
                        }
                    }
                    ed.editing.set(true);
                }
                disabled=move || !ed.loaded.get()
                class="btn-secondary text-xs px-3 py-1 press disabled:opacity-50">"Edit"</button>
        }.into_any()
    };

    let body = move || if let Some((_, format)) = ed.nbt_format.get() {
        view! {
            <div class="flex-1 overflow-auto min-h-0">
                <NbtEditor root=ed.nbt nbt_format=format />
            </div>
        }.into_any()
    } else if ed.binary.get() {
        if ed.editing.get() {
            view! {
                <textarea prop:value=move || ed.hex.get() on:input=move |e| ed.hex.set(event_target_value(&e))
                    class="flex-1 w-full p-4 font-mono text-sm bg-background text-text-primary resize-none focus:outline-none custom-scrollbar"
                    style="font-family: ui-monospace, monospace"
                    placeholder="Hex bytes: 00 01 02 ff ... (two hex digits per byte, space or newline separated)"></textarea>
            }.into_any()
        } else {
            view! {
                <pre class="flex-1 w-full p-4 font-mono text-sm text-text-primary overflow-auto custom-scrollbar whitespace-pre">
                    {move || ed.base64.get().map_or_else(|| "—".to_string(), |c| hex_dump(&from_base64(&c)))}
                </pre>
            }.into_any()
        }
    } else if let Some(reason) = ed.refused.get() {
        view! {
            <div class="flex-1 flex items-center justify-center p-6 text-center text-text-muted text-sm" role="status">{reason}</div>
        }.into_any()
    } else {
        view! {
            <CodeEditor path=ed.selected.get().unwrap_or_default() content=ed.content editing=ed.editing />
        }.into_any()
    };

    view! {
        <div class="h-full flex overflow-hidden">
            <div class="w-64 border-r border-border bg-background-secondary overflow-y-auto custom-scrollbar">
                <div class="p-4">
                    <div class="flex items-center gap-2 mb-4">
                        {move || (!current.with(String::is_empty)).then(|| view! {
                            <button on:click=go_back class="text-text-secondary hover:text-text-primary font-mono text-sm">"←"</button>
                        })}
                        <div class="text-xs text-text-muted font-mono uppercase tracking-wider">
                            {move || { let path = current.get(); if path.is_empty() { "ROOT".to_string() } else { path } }}
                        </div>
                    </div>
                    {browser}
                </div>
            </div>

            <div class="flex-1 flex flex-col overflow-hidden">
                {move || if !has_selection.get() {
                    view! {
                        <div class="flex-1 flex items-center justify-center">
                            <div class="text-center">
                                <div class="text-4xl mb-4 opacity-20">"📄"</div>
                                <div class="text-text-muted font-mono text-sm">"Select a file to view or edit"</div>
                            </div>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="border-b border-border bg-background-secondary px-4 py-2 flex items-center justify-between">
                            <div class="text-sm font-mono text-text-primary">{move || ed.selected.get()}</div>
                            <div class="flex gap-2">{buttons}</div>
                        </div>
                        {move || ed.warning.get().map(|(problem, _)| view! {
                            <p class="px-4 py-2 text-xs font-mono text-yellow-400 border-b border-border" role="alert">{problem}</p>
                        })}
                        {body}
                    }.into_any()
                }}
            </div>
        </div>
    }
}
