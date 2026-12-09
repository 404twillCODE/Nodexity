//! ARK: Survival Evolved / Ascended server manager screens.
//!
//! `ArkRoot` is the whole part: its own landscape, side rail, pages and notices. The shared app
//! only has to show it (see `rust/ARK-INTEGRATION.md`). Nothing in this folder uses another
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
struct Back {
    label: String,
    go: Callback<()>,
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

/// The slim rail: Home, one tile per server, and the plus.
#[component]
pub fn ArkRail() -> impl IntoView {
    let ark = expect_context::<Ark>();
    view! {
        <div role="complementary" aria-label="ARK navigation" class="rail ark-rail">
            <button type="button" class="rail-item rail-home" aria-current=move || ark.route.with(|r| *r == Route::Home).then_some("page")
                on:click=move |_| ark.route.set(Route::Home)>
                <span class="rail-tile"><art::Tile icon="rex" color="ember" /></span>
                <span>"ARK"</span>
            </button>
            <nav class="rail-servers custom-scrollbar" aria-label="Your ARK servers">
                <For each=move || ark.servers.get() key=|s| s.id.clone() children=move |first| {
                    let id = StoredValue::new(first.id.clone());
                    let me = move || id.with_value(|id| ark.server(id)).unwrap_or_default();
                    view! {
                        <button type="button" class="rail-item rail-server" title=move || me().name
                            aria-current=move || ark.route.with(|r| matches!(r, Route::Server(open) if id.with_value(|id| open == id))).then_some("page")
                            on:click=move |_| ark.route.set(Route::Server(id.get_value()))>
                            <span class="rail-tile">
                                <art::Tile icon=Signal::derive(move || me().icon) color=Signal::derive(move || me().color) />
                                <i class=move || format!("dot is-{}", match me().status.as_str() { "running" => "running", "starting" | "installing" | "stopping" => "starting", _ => "stopped" })></i>
                            </span>
                            <span>{move || me().name}</span>
                        </button>
                    }
                } />
                <button type="button" class="rail-item rail-server" title="New ARK server" on:click=move |_| ark.creating.set(true)>
                    <span class="rail-plus">"+"</span>
                    <span>"New"</span>
                </button>
            </nav>
            {use_context::<Back>().map(|b| view! {
                <div class="rail-pages">
                    <button type="button" class="rail-item" title=b.label.clone() on:click=move |_| b.go.run(())>
                        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M10 6 4 12l6 6M4 12h16" /></svg>
                        <span>{b.label.clone()}</span>
                    </button>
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
/// servers instead (then render `ArkRail` there). `back` adds a button at the bottom of the rail
/// (labelled `back_label`) that runs the callback, to return to the app's other screens.
#[component]
pub fn ArkRoot(
    #[prop(optional)] bare: bool,
    #[prop(optional, into)] back: Option<Callback<()>>,
    #[prop(optional, into)] back_label: Option<String>,
) -> impl IntoView {
    let ark = Ark::new();
    provide_context(ark);
    if let Some(go) = back { provide_context(Back { label: back_label.unwrap_or_else(|| "Back".into()), go }); }
    api::every(3000, move || async move { ark.refresh().await });
    view! {
        <div class="ark-root ark-shell">
            <Scene />
            {(!bare).then(|| view! { <ArkRail /> })}
            <main class="ark-main">
                {move || match ark.route.get() {
                    Route::Home => view! { <list::Home /> }.into_any(),
                    Route::Server(id) => view! { <server::ServerPage id=id /> }.into_any(),
                }}
            </main>
            <create::CreateDialog />
            <Notice />
        </div>
    }
}
