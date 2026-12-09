//! Which screen shows, and the frame around it.
use crate::{api, detail::ServerDetail, discord::DiscordView, servers::ServerList, settings::SettingsView, setup,
    sidebar::Sidebar, state::{App, Tone}, titlebar::TitleBar, tunnels::TunnelsView, updates::UpdateCenter, parts::Toasts};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[derive(Clone, PartialEq)]
pub enum Page {
    Home,
    Servers,
    Settings,
    Discord,
    Tunnels,
    #[cfg(feature = "launcher")]
    Launcher,
    #[cfg(feature = "ark")]
    Ark,
    Server(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Boot,
    Detection,
    Options,
}

#[component]
fn ClosePrompt() -> impl IntoView {
    let open = RwSignal::new(false);
    api::listen("close-prompt", move |_| open.set(true));
    let answer = move |confirmed: bool| {
        open.set(false);
        api::send("close_prompt_response", json!({ "confirmed": confirmed }));
    };
    view! {
        <Show when=move || open.get()>
            <div class="nodexity-app app-confirm-dialog close-scene">
                <div class="close-card" role="dialog" aria-label="Close Nodexity">
                    <div class="close-block" aria-hidden="true"><i></i></div>
                    <h2>"Close Nodexity?"</h2>
                    <p>"Your running servers will be stopped."</p>
                    <div>
                        <button class="btn-secondary press" on:click=move |_| answer(false)>"Keep playing"</button>
                        <button class="btn-primary press" on:click=move |_| answer(true)>"Close"</button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

/// `?part=minecraft|play|ark` on the page's address: this window shows that part by itself.
pub fn part_window() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|p| p.strip_prefix("part=").map(String::from))
        .filter(|p| matches!(p.as_str(), "minecraft" | "play" | "ark"))
}

pub fn in_part_window() -> bool {
    part_window().is_some()
}

/// The page chosen in Settings to open on; a part this copy does not have falls back to Home.
fn start_page(app: &App, name: &str) -> Page {
    // Without Minecraft the first part that is left is the home screen of this copy.
    if !app.part_on("minecraft") {
        #[cfg(feature = "ark")]
        if app.part_on("ark") && (name == "ark" || !app.part_on("launcher")) { return Page::Ark; }
        #[cfg(feature = "launcher")]
        if app.part_on("launcher") && (name == "play" || !app.part_on("ark")) { return Page::Launcher; }
        return Page::Home;
    }
    match name {
        "servers" => Page::Servers,
        #[cfg(feature = "launcher")]
        "play" if app.part_on("launcher") => Page::Launcher,
        #[cfg(feature = "ark")]
        "ark" if app.part_on("ark") => Page::Ark,
        _ => { let _ = app; Page::Home }
    }
}

fn is_ark(page: RwSignal<Page>) -> bool {
    #[cfg(feature = "ark")]
    return page.with(|p| *p == Page::Ark);
    #[cfg(not(feature = "ark"))]
    return { let _ = page; false };
}

/// ARK draws its own landscape and rail, so while it shows the Minecraft ones are hidden. Its rail
/// carries the same dock (Play with friends, Discord, Settings) and a Minecraft item in place of
/// the Play launcher; those three pages open inside the ARK landscape.
fn ark_screen(page: RwSignal<Page>, overlay: RwSignal<Option<Page>>) -> Option<AnyView> {
    #[cfg(feature = "ark")]
    if is_ark(page) {
        let minecraft = expect_context::<App>().part_on("minecraft");
        use crate::ark::DockItem;
        let item = move |label: &'static str, icon: &'static str, target: Page| DockItem {
            label,
            icon,
            active: Signal::derive({ let target = target.clone(); move || overlay.with(|o| o.as_ref() == Some(&target)) }),
            on_click: Callback::new(move |()| overlay.set(Some(target.clone()))),
        };
        let dock = vec![
            item("Tunnels", "M13 3L5 14h6l-1 7 8-11h-6l1-7z", Page::Tunnels),
            item("Discord", "M5 6h14a2 2 0 012 2v8a2 2 0 01-2 2h-5l-4 3v-3H5a2 2 0 01-2-2V8a2 2 0 012-2zM8.5 12h.01M12 12h.01M15.5 12h.01", Page::Discord),
            item("Settings", "M4 7h10m4 0h2M4 17h4m4 0h8M14 7a2 2 0 104 0 2 2 0 00-4 0zM8 17a2 2 0 104 0 2 2 0 00-4 0z", Page::Settings),
        ];
        provide_context(crate::tunnels::InArk(true));
        let make = ViewFn::from(move || match overlay.get() {
            Some(Page::Tunnels) => view! { <TunnelsView /> }.into_any(),
            Some(Page::Discord) => view! { <DiscordView /> }.into_any(),
            Some(Page::Settings) => view! { <SettingsView /> }.into_any(),
            _ => ().into_any(),
        });
        return Some(view! {
            <div class="app-workspace flex flex-1 min-h-0 overflow-hidden">
                <crate::ark::ArkRoot
                    back=Callback::new(move |_| { overlay.set(None); page.set(if minecraft { Page::Servers } else { Page::Home }) })
                    back_label=if minecraft { "Minecraft" } else { "Home" }
                    dock=dock
                    overlay=make
                    overlay_open=Signal::derive(move || overlay.with(Option::is_some))
                    on_leave_overlay=Callback::new(move |()| overlay.set(None)) />
            </div>
        }.into_any());
    }
    let _ = (page, overlay);
    None
}

#[component]
fn Workspace() -> impl IntoView {
    let app = expect_context::<App>();
    let part = part_window();
    let page = RwSignal::new(match part.as_deref() {
        Some("minecraft") => Page::Servers,
        #[cfg(feature = "launcher")]
        Some("play") => Page::Launcher,
        #[cfg(feature = "ark")]
        Some("ark") => Page::Ark,
        _ => start_page(&app, app.settings.get_untracked()["startPage"].as_str().unwrap_or("home")),
    });
    api::listen("update-available", move |payload| {
        if in_part_window() { return; }
        if app.settings.with_untracked(|s| s["notifications"]["updates"] != false) {
            let version = payload["version"].as_str().unwrap_or("");
            app.notify(Tone::Info, "Update available", format!("Nodexity {version} is available."));
        }
    });
    // Decided once, as the app opens: turning the setting on must not replay it over the screen.
    let boot = part.is_none() && app.settings.with_untracked(|s| s["showBootSequence"].as_bool().unwrap_or(true));
    let booted = RwSignal::new(false);
    let tour = RwSignal::new(false);
    let ark_overlay = RwSignal::new(None::<Page>);
    // Whatever way the page leaves ARK (the tour, a card, the dock), its pages must not stay open.
    Effect::new(move |_| if !is_ark(page) { ark_overlay.set(None) });
    provide_context(crate::tour::TourStart(tour));
    view! {
        {part.is_none().then(|| view! { <UpdateCenter /> })}
        <div class="nodexity-app h-screen w-screen flex flex-col bg-background overflow-hidden"
            class:reduce-motion=move || app.setting_bool("reduceAnimations", false)
            class:part-window=in_part_window
            class:still-background=move || !app.setting_bool("movingBackground", true)
            class:no-fireflies=move || !app.setting_bool("fireflies", true)>
            {boot.then(|| view! { <setup::BootSequence on_complete=Callback::new(move |()| booted.set(true)) /> })}
            <Show when=move || !boot || booted.get()>
                <div class="flex flex-col h-full min-h-0 fade-in">
                    <TitleBar />
                    <crate::tour::Tour page=page start=tour />
                    {move || ark_screen(page, ark_overlay)}
                    <div class="app-workspace flex flex-1 min-h-0 overflow-hidden" class:hidden=move || is_ark(page)>
                        <Sidebar page=page />
                        <crate::scene::Scene page=page />
                        {move || {
                            let shown = page.get();
                            view! {
                                <main class="flex-1 min-w-0 min-h-0 overflow-hidden view-in">
                                    {match shown {
                                        Page::Home => view! { <crate::home::HomeView page=page /> }.into_any(),
                                        Page::Servers => view! { <ServerList on_open=Callback::new(move |id| page.set(Page::Server(id))) /> }.into_any(),
                                        Page::Settings => view! { <SettingsView /> }.into_any(),
                                        Page::Discord => view! { <DiscordView /> }.into_any(),
                                        Page::Tunnels => view! { <TunnelsView /> }.into_any(),
                                        #[cfg(feature = "launcher")]
                                        Page::Launcher => view! { <crate::launcher::LauncherView /> }.into_any(),
                                        #[cfg(feature = "ark")]
                                        Page::Ark => ().into_any(),
                                        Page::Server(name) => view! { <ServerDetail server_name=name on_back=Callback::new(move |()| page.set(Page::Servers)) /> }.into_any(),
                                    }}
                                </main>
                            }
                        }}
                    </div>
                </div>
            </Show>
        </div>
        <Toasts />
    }
}

/// `NODEXITY_SMOKE_FILE`: report what rendered, then the app quits. Used by the build checks.
async fn smoke_report() {
    if api::call::<bool>("smoke_enabled", json!({})).await != Ok(true) {
        return;
    }
    set_timeout(
        || spawn_local(async {
            let get = |command: &'static str| async move { api::reply(command, json!({})).await };
            let report = json!({
                "text": document().body().map(|b| b.inner_text()).unwrap_or_default().chars().take(2000).collect::<String>(),
                "update": get("check_for_update").await,
                "java": get("check_java").await,
                "setupComplete": get("is_setup_complete").await,
                "servers": get("list_servers").await,
                "system": get("get_system_info").await,
                "usage": get("get_all_servers_usage").await,
                "disk": get("get_servers_disk_usage").await,
            });
            let _ = api::call::<Value>("smoke_report", json!({ "report": report })).await;
        }),
        std::time::Duration::from_secs(8),
    );
}

#[component]
pub fn Root() -> impl IntoView {
    let app = App::new();
    provide_context(app);
    app.start();
    crate::window::install_handlers();
    crate::fx::install_motion();
    spawn_local(smoke_report());
    let complete = RwSignal::new(None::<bool>);
    // An error skips setup rather than trapping someone in it.
    // A part window opens only once the app itself has been set up.
    // A copy without the Minecraft part has nothing to set up.
    spawn_local(async move {
        let minecraft = api::call::<Value>("app_parts", json!({})).await.map_or(true, |p| p["minecraft"] != false);
        complete.set(Some(in_part_window() || !minecraft || api::call::<bool>("is_setup_complete", json!({})).await.unwrap_or(true)));
    });
    let step = RwSignal::new(Step::Boot);
    let loaded = Memo::new(move |_| app.settings.with(|s| !s.is_null()) && app.parts.with(Option::is_some));
    let boot = Memo::new(move |_| app.setting_bool("showBootSequence", true));
    // A damaged data file must be said out loud, not look like a first run with no servers.
    let broken = RwSignal::new(None::<String>);
    spawn_local(async move { broken.set(api::call::<Option<String>>("config_problem", json!({})).await.ok().flatten()) });
    let screen = Memo::new(move |_| match complete.get() {
        _ if broken.with(Option::is_some) => 5,
        _ if !loaded.get() => 0,
        None => 0,
        Some(true) => 4,
        Some(false) => match step.get() {
            Step::Boot if boot.get() => 1,
            Step::Boot | Step::Detection => 2,
            Step::Options => 3,
        },
    });
    view! {
        {move || match screen.get() {
            0 => view! {
                // Only for the instant it takes to read the settings, so it is just the sky.
                <div class="app-startup-loading h-screen w-screen"></div>
            }.into_any(),
            1 => view! {
                <div class="h-screen w-screen flex flex-col bg-background overflow-hidden">
                    <setup::BootSequence on_complete=Callback::new(move |()| step.set(Step::Detection)) />
                </div>
            }.into_any(),
            2 => view! { <setup::Detection on_next=Callback::new(move |()| step.set(Step::Options)) /> }.into_any(),
            5 => view! {
                <div class="nodexity-app h-screen w-screen flex flex-col bg-background overflow-hidden">
                    <TitleBar />
                    <div class="flex-1 flex items-center justify-center p-8">
                        <div class="system-card max-w-xl p-6" role="alert">
                            <h2 class="text-lg font-semibold text-text-primary font-mono mb-3">"Nodexity cannot read its data file"</h2>
                            <p class="text-sm text-text-secondary mb-3">"Your server folders have not been touched. Nothing will be changed while the file is unreadable. Close Nodexity, then repair the file or restore it from a copy."</p>
                            <p class="text-xs text-text-muted font-mono break-all">{move || broken.get()}</p>
                        </div>
                    </div>
                </div>
            }.into_any(),
            3 => view! { <setup::Options on_complete=Callback::new(move |()| complete.set(Some(true))) /> }.into_any(),
            _ => view! { <Workspace /> }.into_any(),
        }}
        // Without this the first-run screens cannot be moved, minimized or closed.
        {move || (screen.get() < 4).then(|| view! { <TitleBar strip=true /> })}
        {(!in_part_window()).then(|| view! { <ClosePrompt /> })}
    }
}
