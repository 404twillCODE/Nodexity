//! ARK: Survival Evolved / Ascended server manager screens.
//!
//! `ArkRoot` is the whole part: its own landscape, side rail, pages and notices. The shared app
//! only has to show it (see `desktop/ark-server/INTEGRATION.md`). Nothing in this folder uses another
//! file of the app, so the part can be built, shown and removed on its own.
mod api;
mod art;
mod backups;
mod create;
mod list;
mod model;
mod mods;
mod net;
mod server;
mod settings;

use leptos::prelude::*;
use model::{Ark, Route};

/// Set by the app when ARK is one part of a bigger window: the rail then ends with a button
/// that goes back to the app's own screens.
#[derive(Clone)]
struct Dock(Vec<DockItem>);

#[derive(Clone)]
struct Back {
    label: String,
    go: Callback<()>,
}

/// The ARK emblem as one SVG path (24 x 24, drawn with a stroke or filled): a volcano with its
/// flame. The app uses it on the Home card and the dock.
pub const ICON: &str = "M2.5 20.5 9.5 8.5l3.2 5.2 2-3.2 6.8 10ZM9.5 8.5C8.2 6.3 9 4.2 10.8 3c.2 1.9 1.9 2.4 1.7 5";

/// One round button of the app's bottom dock (Tunnels, Discord, Settings) shown on the ARK rail.
#[derive(Clone)]
pub struct DockItem {
    pub label: &'static str,
    /// SVG path `d`, 24 x 24, drawn with a stroke like the Minecraft dock icons.
    pub icon: &'static str,
    pub active: Signal<bool>,
    pub on_click: Callback<()>,
}

/// One ARK server and the ports friends outside the network must reach (all UDP).
#[derive(Clone, PartialEq)]
pub struct PortRow {
    pub id: String,
    pub name: String,
    /// (port, what it is for)
    pub ports: Vec<(u16, &'static str)>,
}

/// The ARK servers with their forwardable ports. Empty outside `ArkRoot`.
pub fn port_rows() -> Vec<PortRow> {
    let Some(ark) = use_context::<Ark>() else { return Vec::new() };
    ark.servers.with(|all| all.iter().map(|s| PortRow {
        id: s.id.clone(),
        name: s.name.clone(),
        ports: vec![(s.launch.port, "Game"), (s.launch.query_port, "Server list and query")],
    }).collect())
}

/// While the app shows one of its own pages (Settings, Discord, Tunnels) inside the ARK landscape.
#[derive(Clone, Copy)]
struct Overlay {
    open: Option<Signal<bool>>,
    leave: Option<Callback<()>>,
}

impl Overlay {
    fn is_open(&self) -> bool {
        self.open.is_some_and(|o| o.get())
    }
}

/// Where the camera stands, in pixels from the middle. Each server has its own spot.
fn camera(route: &Route) -> i32 {
    match route {
        Route::Home => 0,
        Route::Server(id) => {
            let mixed = id.bytes().fold(5u32, |h, b| h.wrapping_mul(33).wrapping_add(b.into()));
            (mixed % 640) as i32 - 320
        }
    }
}

#[component]
fn Scene() -> impl IntoView {
    let ark = expect_context::<Ark>();
    let status = move || ark.route.with(|r| match r {
        Route::Server(id) => ark.servers.with(|all| all.iter().find(|s| s.id == *id).map(|s| s.status.clone())),
        Route::Home => None,
    });
    let dormant = Memo::new(move |_| matches!(status().as_deref(), Some("stopped" | "not-installed")));
    let alive = Memo::new(move |_| match status() {
        Some(s) => s == "running",
        None => ark.servers.with(|all| all.iter().any(|s| s.status == "running")),
    });
    view! {
        <div class="scene ark-scene" aria-hidden="true"
            class:is-home=move || ark.route.with(|r| *r == Route::Home)
            class:is-dormant=move || dormant.get()
            class:is-alive=move || alive.get()
            style=move || format!("--camera: {}px", ark.route.with(camera))>
            <div class="sky"></div>
            <div class="layer ark-stars"></div>
            <div class="layer ark-clouds"></div>
            <div class="ark-glider"><svg viewBox="0 0 64 64" inner_html=art::dino_svg("ptero")></svg></div>
            <div class="layer ark-far"></div>
            <div class="layer ark-lava"></div>
            <div class="layer ark-mid"></div>
            <div class="layer ark-near"></div>
            <div class="embers">{(0..18).map(|i| view! { <i style=format!("--i: {i}; left: {}%", (i * 29 + 7) % 100)></i> }).collect_view()}</div>
            <div class="shade"></div>
        </div>
    }
}

/// Opens an ARK page; if one of the app's own pages is showing it is closed first.
fn open_route(ark: Ark, route: Route) {
    ark.route.set(route);
    leave_overlay();
}

fn leave_overlay() {
    if let Some(o) = use_context::<Overlay>() {
        if o.is_open() {
            if let Some(leave) = o.leave { leave.run(()); }
        }
    }
}

/// Runs `then` after the leaving animation (at once with reduced motion).
fn leave_then(leaving: RwSignal<bool>, then: Callback<()>) {
    let still = document().query_selector(".reduce-motion").ok().flatten().is_some();
    if still {
        then.run(());
        return;
    }
    leaving.set(true);
    set_timeout(move || then.run(()), std::time::Duration::from_millis(260));
}

/// The slim rail: Home, one tile per server, the plus, and the same dock the app's rail has.
#[component]
pub fn ArkRail() -> impl IntoView {
    let ark = expect_context::<Ark>();
    let leaving = use_context::<RwSignal<bool>>();
    let dock = use_context::<Dock>().map(|d| d.0).unwrap_or_default();
    let back = use_context::<Back>();
    let home_open = move || ark.route.with(|r| *r == Route::Home) && !use_context::<Overlay>().is_some_and(|o| o.is_open());
    view! {
        <div role="complementary" aria-label="ARK navigation" class="rail ark-rail">
            <button type="button" class="rail-item rail-home" aria-current=move || home_open().then_some("page")
                on:click=move |_| open_route(ark, Route::Home)>
                <svg class="ark-emblem" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d=ICON /></svg>
                <span>"ARK"</span>
            </button>
            <nav class="rail-servers custom-scrollbar" aria-label="Your ARK servers">
                <For each=move || ark.servers.get() key=|s| s.id.clone() children=move |first| {
                    let id = StoredValue::new(first.id.clone());
                    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
                    view! {
                        <button type="button" class="rail-item rail-server" title=move || me().name
                            aria-current=move || (ark.route.with(|r| matches!(r, Route::Server(open) if id.with_value(|id| open == id)))
                                && !use_context::<Overlay>().is_some_and(|o| o.is_open())).then_some("page")
                            on:click=move |_| open_route(ark, Route::Server(id.get_value()))>
                            <span class="rail-tile">
                                <art::Tile icon=Signal::derive(move || me().icon) color=Signal::derive(move || me().color) />
                                <i class=move || format!("dot is-{}", match me().status.as_str() { "running" => "running", "starting" | "installing" | "stopping" => "starting", _ => "stopped" })></i>
                            </span>
                            <span>{move || me().name}</span>
                        </button>
                    }
                } />
                <button type="button" class="rail-item rail-server" title="New ARK server" on:click=move |_| { ark.creating.set(true); leave_overlay(); }>
                    <span class="rail-plus">"+"</span>
                    <span>"New"</span>
                </button>
            </nav>
            {(back.is_some() || !dock.is_empty()).then(|| view! {
                <div class="rail-pages">
                    {back.map(|b| view! {
                        <button type="button" class="rail-item rail-switch" title=b.label.clone() aria-label=b.label.clone()
                            on:click=move |_| match leaving {
                                Some(l) => leave_then(l, b.go),
                                None => b.go.run(()),
                            }>
                            <svg class="mc-cube" viewBox="0 0 46 46" aria-hidden="true">
                                <path d="M23 6 39 14.5v17L23 40 7 31.5v-17Z" fill="#4fae5b" />
                                <path d="M23 6 39 14.5 23 23 7 14.5Z" fill="#7fd96f" />
                                <path d="M23 23v17L7 31.5v-17Z" fill="#8a5a34" />
                                <path d="M23 23v17l16-8.5v-17Z" fill="#6b4226" />
                                <path d="M23 23 7 14.5M23 23l16-8.5M23 23v17" stroke="#0006" stroke-width="1" fill="none" />
                            </svg>
                            <span>{b.label.clone()}</span>
                        </button>
                    })}
                    {dock.into_iter().map(|d| {
                        let (active, click) = (d.active, d.on_click);
                        view! {
                            <button type="button" class="rail-item" aria-current=move || active.get().then_some("page") on:click=move |_| click.run(())>
                                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d=d.icon /></svg>
                                <span>{d.label}</span>
                            </button>
                        }
                    }).collect_view()}
                </div>
            })}
        </div>
    }
}

#[component]
fn Notice() -> impl IntoView {
    let ark = expect_context::<Ark>();
    view! {
        <Show when=move || ark.toast.with(|t| t.is_some())>
            <div class=move || if ark.toast.with(|t| t.as_ref().is_some_and(|t| t.bad)) { "ark-toast is-bad" } else { "ark-toast" } role="status"
                on:click=move |_| ark.toast.set(None)>
                {move || ark.toast.with(|t| t.as_ref().map(|t| t.text.clone()).unwrap_or_default())}
            </div>
        </Show>
    }
}

/// The whole ARK part. `bare` leaves out the rail, for when the app's own side bar lists the
/// servers instead (then render `ArkRail` there). `back` adds the Minecraft item to the rail
/// (labelled `back_label`) that runs the callback after a short leaving animation. `dock` fills the
/// glass dock at the bottom of the rail. `overlay` is a view the app supplies for its own pages;
/// while `overlay_open` is true it shows in the ARK landscape in place of the ARK page, and
/// choosing anything on the ARK rail calls `on_leave_overlay` first.
#[component]
pub fn ArkRoot(
    #[prop(optional)] bare: bool,
    #[prop(optional, into)] back: Option<Callback<()>>,
    #[prop(optional, into)] back_label: Option<String>,
    #[prop(optional)] dock: Vec<DockItem>,
    #[prop(optional)] overlay: Option<ViewFn>,
    #[prop(optional)] overlay_open: Option<Signal<bool>>,
    #[prop(optional)] on_leave_overlay: Option<Callback<()>>,
) -> impl IntoView {
    let ark = Ark::new();
    provide_context(ark);
    let leaving = RwSignal::new(false);
    provide_context(leaving);
    provide_context(Overlay { open: overlay_open, leave: on_leave_overlay });
    provide_context(Dock(dock));
    if let Some(go) = back { provide_context(Back { label: back_label.unwrap_or_else(|| "Back".into()), go }); }
    api::every(3000, move || async move { ark.refresh().await });
    let overlay = StoredValue::new(overlay);
    let shown = move || overlay.with_value(Option::is_some) && overlay_open.is_some_and(|o| o.get());
    view! {
        <div class="ark-root ark-shell ark-enter" class:is-leaving=move || leaving.get()>
            <Scene />
            {(!bare).then(|| view! { <ArkRail /> })}
            <main class="ark-main">
                {move || if shown() {
                    let make = overlay.get_value();
                    view! { <div class="ark-overlay view-in">{make.map(|m| m.run())}</div> }.into_any()
                } else {
                    match ark.route.get() {
                        Route::Home => view! { <div class="ark-page view-in"><list::Home /></div> }.into_any(),
                        Route::Server(id) => view! { <div class="ark-page view-in"><server::ServerPage id=id /></div> }.into_any(),
                    }
                }}
            </main>
            <create::CreateDialog />
            <Notice />
        </div>
    }
}
