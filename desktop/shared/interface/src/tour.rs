//! A short guided tour of the app: it only talks about the parts this copy has, it can be skipped
//! at any point, it shows once on the first start and can be taken again from Settings or Home.
use wasm_bindgen::JsCast;
use crate::{app::Page, state::use_app};
use leptos::{ev, prelude::*, task::spawn_local};
use serde_json::json;

/// Setting this opens the tour (Settings and Home have a button for it).
#[derive(Clone, Copy)]
pub struct TourStart(pub RwSignal<bool>);

#[derive(Clone)]
struct Step {
    page: Page,
    /// What to light up; `None` is a plain card in the middle.
    target: Option<&'static str>,
    title: &'static str,
    text: &'static str,
}

/// Text that names only the parts this copy has; kept for the life of the app.
fn said(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn steps(app: crate::state::App) -> Vec<Step> {
    let mut names: Vec<&str> = Vec::new();
    if app.part_on("minecraft") { names.push("Servers"); }
    if app.part_on("launcher") { names.push("Play"); }
    if app.part_on("ark") { names.push("ARK"); }
    let what = match (app.part_on("minecraft"), app.part_on("launcher"), app.part_on("ark")) {
        (true, true, true) => "runs Minecraft and ARK servers and launches Minecraft".to_string(),
        (false, false, true) => "runs ARK servers".to_string(),
        (false, true, false) => "launches Minecraft".to_string(),
        (true, false, false) => "runs Minecraft servers".to_string(),
        (false, true, true) => "runs ARK servers and launches Minecraft".to_string(),
        (true, true, false) => "runs Minecraft servers and launches Minecraft".to_string(),
        (true, false, true) => "runs Minecraft and ARK servers".to_string(),
        _ => "keeps your games in one place".to_string(),
    };
    let mut all = vec![
        Step { page: Page::Home, target: None, title: "Welcome to Nodexity",
            text: said(format!("This takes under a minute. Nodexity {what}, all in one place. You can skip the tour whenever you like, and take it again from Settings.")) },
        Step { page: Page::Home, target: Some(".hub-grid"), title: "Home: your parts",
            text: "Each card is one part of Nodexity, and only the parts installed on this computer are here. Click a card to open it. Home always brings you back to this page." },
        Step { page: Page::Home, target: Some(".rail-pages"), title: "The dock",
            text: said(format!("This dock jumps straight to a part or a page: {}Play with friends, Discord and Settings. Hover an icon to see its name.", names.iter().map(|n| format!("{n}, ")).collect::<String>())) },
    ];
    if app.part_on("minecraft") { all.push(
Step { page: Page::Servers, target: Some(".home-head"), title: "Minecraft servers",
            text: "Create a server with the Create server button: pick Paper, Fabric, Forge and others, then a version. Start it with one click. Open a server to see its console, players, files, plugins and mods, worlds and settings." }); }
    #[cfg(feature = "launcher")]
    if app.part_on("launcher") { all.push(Step { page: Page::Launcher, target: None, title: "Play Minecraft",
        text: "This is the launcher. Create an instance (a copy of Minecraft with its own mods), then press Play. Browse finds mods, modpacks, resource packs and shaders from Modrinth. To play you sign in with your Microsoft account on the Account tab, which also explains the one-time setup." }); }
    #[cfg(feature = "ark")]
    if app.part_on("ark") { all.push(Step { page: Page::Ark, target: None, title: "ARK servers",
        text: "Here you host ARK: Survival Evolved or Ascended. New server downloads the server files (a lot of disk space, Nodexity checks first), then you can start it, watch the console, manage players, mods and backups, and see which ports to open. The button at the bottom of the rail brings you back." }); }
    all.push(Step { page: Page::Tunnels, target: None, title: "Play with friends",
        text: "Friends outside your home network need a way in. This page helps you share a server's address, and explains each option in plain words." });
    all.push(Step { page: Page::Discord, target: None, title: "Discord",
        text: "Connect a Discord bot to start, stop and check your Minecraft servers from a Discord channel. It is optional." });
    all.push(Step { page: Page::Settings, target: None, title: "Settings",
        text: "Choose the screen Nodexity opens on, turn animations down, set backups and notifications, read the patch notes, and take this tour again. That is everything. Enjoy." });
    all
}

fn measure(selector: &str) -> Option<(f64, f64, f64, f64)> {
    let el = document().query_selector(selector).ok()??;
    let r = el.get_bounding_client_rect();
    (r.width() > 0.0 && r.height() > 0.0).then(|| (r.x(), r.y(), r.width(), r.height()))
}

fn modal_open() -> bool {
    document().query_selector(".fixed.inset-0, .app-modal-layer, .app-confirm-dialog").ok().flatten().is_some()
}

async fn sleep(ms: i32) {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(done).await;
}

#[component]
pub fn Tour(page: RwSignal<Page>, start: RwSignal<bool>) -> impl IntoView {
    let app = use_app();
    let all = StoredValue::new(steps(app));
    let total = all.with_value(Vec::len);
    let open = RwSignal::new(false);
    let index = RwSignal::new(0usize);
    let rect = RwSignal::new(None::<(f64, f64, f64, f64)>);

    // First start: after the other first-run screens and any open message are gone.
    spawn_local(async move {
        if app.settings.get_untracked()["tourDone"] == true || crate::app::in_part_window() {
            return;
        }
        sleep(1500).await;
        for _ in 0..40 {
            if !modal_open() { break; }
            sleep(700).await;
        }
        if app.settings.get_untracked()["tourDone"] != true {
            index.set(0);
            open.try_set(true);
        }
    });
    Effect::new(move |_| {
        if start.get() {
            start.set(false);
            index.set(0);
            open.set(true);
        }
    });

    let finish = move || {
        open.set(false);
        rect.set(None);
        app.save_settings(json!({ "tourDone": true }));
        page.set(Page::Home);
    };
    let go = move |to: usize| {
        if to >= total { finish(); } else { index.set(to); }
    };

    // Move to the step's page, then follow the lit-up part while it is on screen.
    Effect::new(move |_| {
        if !open.get() { return; }
        let i = index.get();
        let step = all.with_value(|s| s[i].clone());
        if page.with_untracked(|p| *p != step.page) {
            page.set(step.page.clone());
        }
        rect.set(None);
        let target = step.target;
        spawn_local(async move {
            sleep(500).await;
            while open.get_untracked() && index.get_untracked() == i {
                rect.try_set(target.and_then(measure));
                sleep(400).await;
            }
        });
    });
    window_event_listener(ev::keydown, move |e| {
        if !open.get_untracked() { return; }
        // A focused button answers Enter itself; this must not move a second step.
        let on_button = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|el| el.tag_name() == "BUTTON");
        match e.key().as_str() {
            "Escape" => finish(),
            "Enter" if on_button => {}
            "ArrowRight" | "Enter" => go(index.get_untracked() + 1),
            "ArrowLeft" => go(index.get_untracked().saturating_sub(1)),
            _ => {}
        }
    });

    let card_style = move || {
        let win = window();
        let (vw, vh) = (win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1280.0), win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0));
        match rect.get() {
            Some((x, y, w, h)) => {
                let left = x.clamp(16.0, (vw - 400.0).max(16.0));
                if y + h + 250.0 < vh { format!("left:{left}px;top:{}px", y + h + 16.0) }
                else if y > 260.0 { format!("left:{left}px;top:{}px", (y - 240.0).max(16.0)) }
                else { format!("left:{}px;top:{}px", (x + w + 16.0).min(vw - 400.0).max(16.0), (y + 16.0).min(vh - 260.0).max(16.0)) }
            }
            None => "left:50%;top:50%;transform:translate(-50%,-50%)".to_string(),
        }
    };
    let hole = move || match rect.get() {
        Some((x, y, w, h)) => format!("left:{}px;top:{}px;width:{}px;height:{}px", x - 8.0, y - 8.0, w + 16.0, h + 16.0),
        None => "left:50%;top:50%;width:0;height:0".to_string(),
    };
    let step = move || all.with_value(|s| s[index.get().min(total - 1)].clone());

    view! {
        <Show when=move || open.get()>
            <div class="tour" role="dialog" aria-modal="true" aria-label="Tour of Nodexity">
                <div class="tour-hole" class:is-none=move || rect.with(Option::is_none) style=hole></div>
                <div class="tour-card" style=card_style>
                    <p class="tour-count">{move || format!("{} of {}", index.get() + 1, total)}</p>
                    <h2>{move || step().title}</h2>
                    <p>{move || step().text}</p>
                    <div class="tour-bar">
                        <button type="button" class="tour-skip" on:click=move |_| finish()>"Skip tour"</button>
                        <span>
                            {move || (index.get() > 0).then(|| view! {
                                <button type="button" class="btn-secondary press" on:click=move |_| go(index.get_untracked() - 1)>"Back"</button>
                            })}
                            <button type="button" class="btn-primary press" on:click=move |_| go(index.get_untracked() + 1)>
                                {move || if index.get() + 1 >= total { "Done" } else { "Next" }}
                            </button>
                        </span>
                    </div>
                </div>
            </div>
        </Show>
    }
}
