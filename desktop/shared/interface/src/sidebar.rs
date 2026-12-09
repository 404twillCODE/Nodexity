//! The slim rail: home, one picture per server, and the app's own pages.
use crate::app::Page;
use crate::look::ServerIcon;
use crate::servers::CreateServerButton;
use crate::state::{use_app, Server};
use leptos::prelude::*;

fn icon(page: &Page) -> AnyView {
    let path = match page {
        Page::Settings => "M4 7h10m4 0h2M4 17h4m4 0h8M14 7a2 2 0 104 0 2 2 0 00-4 0zM8 17a2 2 0 104 0 2 2 0 00-4 0z",
        Page::Servers => "M5 7h14v4H5zM5 13h14v4H5zM8 9h.01M8 15h.01",
        Page::Discord => "M5 6h14a2 2 0 012 2v8a2 2 0 01-2 2h-5l-4 3v-3H5a2 2 0 01-2-2V8a2 2 0 012-2zM8.5 12h.01M12 12h.01M15.5 12h.01",
        #[cfg(feature = "launcher")]
        Page::Launcher => "M8 5v14l11-7z",
        #[cfg(feature = "ark")]
        Page::Ark => crate::ark::ICON,
        _ => "M13 3L5 14h6l-1 7 8-11h-6l1-7z",
    };
    view! { <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d=path /></svg> }.into_any()
}

fn go_to(page: RwSignal<Page>, target: Page) {
    if page.with_untracked(|p| *p != target) {
        page.set(target);
    }
}

#[component]
pub fn Sidebar(page: RwSignal<Page>) -> impl IntoView {
    let app = use_app();
    let item = move |target: Page, label: &'static str| {
        let (mine, go) = (target.clone(), target.clone());
        view! {
            <button type="button" class="rail-item" aria-current=move || page.with(|p| *p == mine).then_some("page")
                on:click=move |_| go_to(page, go.clone())>
                {icon(&target)}
                <span>{label}</span>
            </button>
        }
    };
    // A window made for one part carries only that part's pages, not the others'.
    let part = crate::app::part_window();
    let alone = part.is_some();
    #[allow(unused_mut)]
    let mut parts: Vec<AnyView> = Vec::new();
    if alone {
        match part.as_deref() {
            Some("minecraft") => parts.push(item(Page::Servers, "Servers").into_any()),
            #[cfg(feature = "launcher")]
            Some("play") => parts.push(item(Page::Launcher, "Play").into_any()),
            _ => {}
        }
    } else {
        if app.part_on("minecraft") {
            parts.push(item(Page::Servers, "Servers").into_any());
        }
        #[cfg(feature = "launcher")]
        if app.part_on("launcher") {
            parts.push(item(Page::Launcher, "Play").into_any());
        }
        #[cfg(feature = "ark")]
        if app.part_on("ark") {
            parts.push(item(Page::Ark, "ARK").into_any());
        }
    }
    let minecraft_only = part.as_deref() == Some("minecraft");
    view! {
        <div role="complementary" aria-label="Main navigation" class="rail">
            <button type="button" class="rail-item rail-home" class:hidden=alone aria-current=move || page.with(|p| *p == Page::Home).then_some("page")
                on:click=move |_| go_to(page, Page::Home)>
                <img src="/art/logo.png" alt="" draggable="false" />
                <span>"Home"</span>
            </button>
            <nav class="rail-servers custom-scrollbar" aria-label="Your servers" class:hidden=move || (alone && !minecraft_only) || !app.part_on("minecraft")>
                <For each=move || app.servers.get() key=|s| s.id.clone() children=move |first: Server| {
                    let id = StoredValue::new(first.id.clone());
                    let server = Memo::new(move |_| id.with_value(|id| app.servers.with(|all| all.iter().find(|s| s.id == *id).cloned())));
                    let current = move || page.with(|p| matches!(p, Page::Server(open) if id.with_value(|id| open == id)));
                    let status = move || server.with(|s| s.as_ref().map(|s| s.status.to_lowercase()).unwrap_or_default());
                    let name = move || server.with(|s| s.as_ref().map(|s| s.name.clone()).unwrap_or_default());
                    view! {
                        <button type="button" class="rail-item rail-server" title=name aria-current=move || current().then_some("page")
                            on:click=move |_| go_to(page, Page::Server(id.get_value()))>
                            <span class="rail-tile"><ServerIcon server=server /><i class=move || format!("dot is-{}", status())></i></span>
                            <span>{name}</span>
                        </button>
                    }
                } />
                <CreateServerButton rail=true />
            </nav>
            <div class="rail-pages">
                {parts}
                {(!alone || minecraft_only).then(|| item(Page::Tunnels, "Tunnels"))}
                {(!alone || minecraft_only).then(|| item(Page::Discord, "Discord"))}
                {item(Page::Settings, "Settings")}
            </div>
        </div>
    }
}
