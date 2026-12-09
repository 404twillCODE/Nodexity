//! The Minecraft launcher: play Minecraft with your own instances, mods and modpacks.
//! One component, [`LauncherView`], holds every launcher screen and its own navigation, so it can sit
//! in the main window or fill a window of its own. Backend calls go through one command,
//! `launcher_call`, and everything slow reports back with `launcher-event` events.
mod accounts;
mod browse;
mod create;
mod instance;
mod library;

use crate::{api, look, state::{use_app, App, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// Which launcher screen is open.
#[derive(Clone, PartialEq)]
pub enum Nav {
    Library,
    Create,
    /// Browsing Modrinth, for an instance or for none in particular.
    Browse(Option<String>),
    Instance(String),
    Accounts,
}

/// One thing (mod, resource pack, shader) in an instance.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub kind: String,
    pub project_id: Option<String>,
    pub version_number: String,
    pub file: String,
    pub title: String,
    pub dependency: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Inst {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub symbol: Option<String>,
    pub color: Option<String>,
    pub ram_mb: Option<u32>,
    pub jvm_args: String,
    pub java_path: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub playtime_secs: u64,
    pub last_played: Option<u64>,
    pub installed: bool,
    pub state: String,
    pub content: Vec<Item>,
}

/// What is happening to an instance right now, from the backend's `state` and `progress` events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub state: String,
    pub message: String,
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

#[derive(Clone, PartialEq)]
pub enum Phase {
    Idle,
    /// Installing or starting.
    Busy,
    Running,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Login {
    #[default]
    Idle,
    Starting,
    /// (code, address)
    Waiting(String, String),
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct Lc {
    pub nav: RwSignal<Nav>,
    pub instances: RwSignal<Vec<Inst>>,
    pub loaded: RwSignal<bool>,
    pub runs: RwSignal<HashMap<String, Run>>,
    pub logs: RwSignal<HashMap<String, Vec<String>>>,
    pub accounts: RwSignal<Value>,
    pub login: RwSignal<Login>,
    /// Kept here because event handlers run outside the component, where context cannot be looked up.
    pub app: App,
}

pub fn use_lc() -> Lc {
    expect_context::<Lc>()
}

/// A launcher command. Replies are `{ success, error, .. }`.
pub async fn call(command: &str, args: Value) -> Value {
    api::reply("launcher_call", json!({ "command": command, "args": args })).await
}

pub fn failed(reply: &Value) -> Option<String> {
    (reply["success"] != true).then(|| reply["error"].as_str().unwrap_or("Something went wrong.").to_string())
}

#[wasm_bindgen(inline_js = r#"
export function lc_burst(x, y) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches || document.querySelector('.reduce-motion')) return;
  const colors = ['#5ee08a', '#2f9e55', '#8a5a34', '#c8cfd8', '#ffd23c'];
  for (let i = 0; i < 18; i++) {
    const bit = document.createElement('span');
    bit.className = 'burst';
    const angle = Math.PI * 2 * i / 18, far = 50 + Math.random() * 110;
    bit.style.cssText = `left:${x}px;top:${y}px;--x:${Math.cos(angle) * far}px;--y:${Math.sin(angle) * far - 40}px;--c:${colors[i % colors.length]};--s:${6 + Math.random() * 8}px`;
    bit.addEventListener('animationend', () => bit.remove());
    document.body.append(bit);
  }
}
"#)]
extern "C" {
    pub fn lc_burst(x: f64, y: f64);
}

impl Lc {
    pub fn refresh(self) {
        spawn_local(async move {
            let reply = call("instances", json!({})).await;
            if let Ok(list) = serde_json::from_value::<Vec<Inst>>(reply["instances"].clone()) {
                self.instances.try_set(list);
                self.loaded.try_set(true);
            } else if failed(&reply).is_some() {
                self.loaded.try_set(true);
            }
        });
    }

    pub fn refresh_accounts(self) {
        spawn_local(async move {
            let reply = call("accounts", json!({})).await;
            if reply["success"] == true {
                self.accounts.try_set(reply);
            }
        });
    }

    pub fn go(self, nav: Nav) {
        if self.nav.with_untracked(|n| *n != nav) {
            self.nav.set(nav);
        }
    }

    pub fn phase(self, id: &str) -> Phase {
        let from_run = self.runs.with(|r| r.get(id).map(|r| r.state.clone()));
        let state = from_run.unwrap_or_else(|| self.instances.with(|all| all.iter().find(|i| i.id == id).map(|i| i.state.clone()).unwrap_or_default()));
        match state.as_str() {
            "installing" | "launching" | "busy" => Phase::Busy,
            "running" => Phase::Running,
            _ => Phase::Idle,
        }
    }

    pub fn run(self, id: &str) -> Run {
        self.runs.with(|r| r.get(id).cloned().unwrap_or_default())
    }

    pub fn inst(self, id: &str) -> Option<Inst> {
        self.instances.with(|all| all.iter().find(|i| i.id == id).cloned())
    }

    pub fn has_account(self) -> bool {
        self.accounts.with(|a| a["accounts"].as_array().is_some_and(|l| !l.is_empty()))
    }

    pub fn account_name(self) -> Option<String> {
        self.accounts.with(|a| {
            let list = a["accounts"].as_array()?;
            let chosen = list.iter().find(|x| x["selected"] == true).or_else(|| list.first())?;
            chosen["name"].as_str().map(String::from)
        })
    }

    /// The Play button: sign-in check first, then start. `at` is where the blocks burst from.
    pub fn play(self, id: String, at: Option<(f64, f64)>) {
        let app = self.app;
        if !self.has_account() {
            app.notify(Tone::Info, "Sign in first", "Minecraft needs your Microsoft account.");
            self.go(Nav::Accounts);
            return;
        }
        if let Some((x, y)) = at {
            lc_burst(x, y);
        }
        self.runs.update(|r| {
            r.insert(id.clone(), Run { state: "installing".into(), message: "Getting ready".into(), ..Default::default() });
        });
        spawn_local(async move {
            let reply = call("play", json!({ "id": id })).await;
            if let Some(e) = failed(&reply) {
                self.runs.try_update(|r| { r.remove(&id); });
                app.notify(Tone::Error, "Could not start", e);
            }
        });
    }

    pub fn stop(self, id: String) {
        spawn_local(async move {
            let _ = call("stop", json!({ "id": id })).await;
        });
    }

    fn on_event(self, p: Value) {
        let app = self.app;
        let id = p["id"].as_str().unwrap_or("").to_string();
        match p["kind"].as_str().unwrap_or("") {
            "state" => {
                let state = p["state"].as_str().unwrap_or("").to_string();
                let message = p["message"].as_str().unwrap_or("").to_string();
                self.runs.update(|r| {
                    let run = r.entry(id.clone()).or_default();
                    run.state = state.clone();
                    run.message = message.clone();
                    if state != "installing" {
                        run.done = 0;
                        run.total = 0;
                        run.stage.clear();
                    }
                });
                match state.as_str() {
                    "running" => self.logs.update(|l| { l.insert(id.clone(), Vec::new()); }),
                    "error" | "crashed" => {
                        let name = self.inst(&id).map(|i| i.name).unwrap_or_default();
                        app.notify(Tone::Error, if state == "crashed" { format!("{name} closed with an error") } else { format!("{name} could not start") }, message);
                    }
                    _ => {}
                }
                if matches!(state.as_str(), "ready" | "stopped" | "crashed" | "error") {
                    self.refresh();
                }
            }
            "progress" => self.runs.update(|r| {
                let run = r.entry(id).or_default();
                run.stage = p["stage"].as_str().unwrap_or("").to_string();
                run.done = p["done"].as_u64().unwrap_or(0);
                run.total = p["total"].as_u64().unwrap_or(0);
            }),
            "log" => {
                let line = p["line"].as_str().unwrap_or("").to_string();
                self.logs.update(|l| {
                    let lines = l.entry(id).or_default();
                    lines.push(line);
                    if lines.len() > 1500 {
                        lines.drain(..300);
                    }
                });
            }
            "instances" => self.refresh(),
            "login" => match p["state"].as_str().unwrap_or("") {
                "done" => {
                    self.login.set(Login::Idle);
                    self.refresh_accounts();
                    app.notify(Tone::Success, "Signed in", p["name"].as_str().unwrap_or("").to_string());
                }
                "error" => self.login.set(Login::Failed(p["message"].as_str().unwrap_or("Sign-in failed.").to_string())),
                _ => self.login.set(Login::Idle),
            },
            "pack" => match p["state"].as_str().unwrap_or("") {
                "downloading" => app.notify(Tone::Info, "Getting the modpack", "It will appear in your library."),
                "done" => {
                    self.refresh();
                    self.go(Nav::Instance(id_of(&p)));
                }
                "error" => app.notify(Tone::Error, "Could not add the modpack", p["message"].as_str().unwrap_or("").to_string()),
                _ => {}
            },
            _ => {}
        }
    }
}

fn id_of(p: &Value) -> String {
    p["id"].as_str().unwrap_or("").to_string()
}

fn hash(text: &str, salt: u64) -> u64 {
    let mixed = text.bytes().fold(0xcbf2_9ce4_8422_2325 ^ salt, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    mixed >> 17
}

/// Symbol and colour of an instance's block: its own choice, else one picked from its id.
pub fn looks(i: &Inst) -> (usize, usize) {
    let symbol = i.symbol.as_deref().and_then(|w| look::SYMBOLS.iter().position(|s| s.0 == w)).unwrap_or((hash(&i.id, 11) % look::SYMBOLS.len() as u64) as usize);
    let color = i.color.as_deref().and_then(|w| look::COLORS.iter().position(|c| c.0 == w)).unwrap_or((hash(&i.id, 12) % look::COLORS.len() as u64) as usize);
    (symbol, color)
}

pub fn block(i: &Inst) -> impl IntoView {
    let (symbol, color) = looks(i);
    look::tile(symbol, color, None)
}

pub fn loader_label(loader: &str) -> &'static str {
    match loader {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "Vanilla",
    }
}

pub fn kind_of(i: &Inst) -> String {
    match i.loader.as_str() {
        "vanilla" | "" => format!("Minecraft {}", i.mc_version),
        l => format!("{} · {}", loader_label(l), i.mc_version),
    }
}

pub fn playtime(secs: u64) -> String {
    match secs {
        0 => "Not played yet".into(),
        s if s < 3600 => format!("{} min played", (s / 60).max(1)),
        s => format!("{:.1} h played", s as f64 / 3600.0),
    }
}

pub fn count(n: u64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1_000_000.0),
        n if n >= 1_000 => format!("{:.0}K", n as f64 / 1_000.0),
        n => n.to_string(),
    }
}

/// What the Play button says and does, for one instance.
pub fn percent(run: &Run) -> Option<u64> {
    (run.total > 0).then(|| (run.done.min(run.total) * 100 / run.total).min(100))
}

#[component]
fn Tabs() -> impl IntoView {
    let lc = use_lc();
    let current = move |n: &Nav| lc.nav.with(|now| match (now, n) {
        (Nav::Instance(_), Nav::Library) | (Nav::Create, Nav::Library) => true,
        (Nav::Browse(_), Nav::Browse(_)) => true,
        (a, b) => a == b,
    });
    let tab = move |target: Nav, label: &'static str| {
        let (mine, go) = (target.clone(), target);
        view! {
            <button type="button" aria-pressed=move || current(&mine).to_string() on:click=move |_| lc.go(go.clone())>{label}</button>
        }
    };
    view! {
        <nav class="lc-tabs" aria-label="Launcher">
            {tab(Nav::Library, "Library")}
            {tab(Nav::Browse(None), "Browse")}
            {tab(Nav::Accounts, "Account")}
            <span class="lc-who" class:is-off=move || !lc.has_account()>
                {move || lc.account_name().unwrap_or_else(|| "Not signed in".into())}
            </span>
        </nav>
    }
}

#[component]
pub fn LauncherView() -> impl IntoView {
    let lc = Lc {
        nav: RwSignal::new(Nav::Library),
        instances: RwSignal::new(Vec::new()),
        loaded: RwSignal::new(false),
        runs: RwSignal::new(HashMap::new()),
        logs: RwSignal::new(HashMap::new()),
        accounts: RwSignal::new(Value::Null),
        login: RwSignal::new(Login::Idle),
        app: use_app(),
    };
    provide_context(lc);
    api::listen("launcher-event", move |p| lc.on_event(p));
    lc.refresh();
    lc.refresh_accounts();
    view! {
        <div class="lc">
            <Tabs />
            {move || {
                let shown = lc.nav.get();
                view! {
                    <div class="lc-screen">
                        {match shown {
                            Nav::Library => view! { <library::Library /> }.into_any(),
                            Nav::Create => view! { <create::Create /> }.into_any(),
                            Nav::Browse(target) => view! { <browse::Browse target=target /> }.into_any(),
                            Nav::Instance(id) => view! { <instance::InstancePage id=id /> }.into_any(),
                            Nav::Accounts => view! { <accounts::Accounts /> }.into_any(),
                        }}
                    </div>
                }
            }}
        </div>
    }
}
