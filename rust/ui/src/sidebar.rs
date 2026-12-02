use crate::app::Page;
use crate::state::use_app;
use leptos::prelude::*;
use serde_json::json;

fn icon(page: &Page) -> AnyView {
    match page {
        Page::Settings => view! { <svg class="w-5 h-5 shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z" /><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" /></svg> }.into_any(),
        Page::Discord => view! { <svg class="w-5 h-5 shrink-0" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028 14.09 14.09 0 0 0 1.226-1.994.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.03zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" /></svg> }.into_any(),
        _ => view! { <svg class="w-5 h-5 shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01" /></svg> }.into_any(),
    }
}

#[component]
pub fn Sidebar(page: RwSignal<Page>) -> impl IntoView {
    let app = use_app();
    let collapsed = Memo::new(move |_| app.setting_bool("sidebarCollapsed", false));
    let current = move |target: &Page| page.with(|p| p == target || (matches!(p, Page::Server(_)) && *target == Page::Servers));
    let item = move |target: Page, label: &'static str| {
        let (a, b, go) = (target.clone(), target.clone(), target.clone());
        view! {
            <button aria-label=label
                aria-current=move || current(&a).then_some("page")
                title=move || collapsed.get().then_some(label)
                class=move || format!("app-classic-nav-item press w-full text-left flex items-center gap-3 px-3 py-3 text-sm font-mono uppercase tracking-wider transition-all {} {}",
                    if collapsed.get() { "justify-center px-2" } else { "" },
                    if current(&b) { "text-accent bg-accent/10 border-l-2 border-accent" } else { "text-text-secondary hover:text-text-primary hover:bg-background" })
                on:click=move |_| page.set(go.clone())>
                {icon(&target)}
                {move || (!collapsed.get()).then(|| view! { <span>{label}</span> })}
            </button>
        }
    };
    view! {
        <div role="complementary" aria-label="Main navigation"
            style:width=move || if collapsed.get() { "56px" } else { "256px" }
            class="app-sidebar app-sidebar-classic shrink-0 border-r border-border bg-background-secondary h-full flex flex-col overflow-hidden transition-[width] duration-200">
            <nav class="flex-1 p-2 pt-4 space-y-0.5">
                {item(Page::Servers, "SERVERS")}
                {item(Page::Settings, "SETTINGS")}
                {item(Page::Discord, "DISCORD")}
            </nav>
            <div class="shrink-0">
                <div class="px-2 pt-2 pb-1">
                    <button type="button" title=move || collapsed.get().then_some("Connect tunnels")
                        class=move || format!("w-full text-center flex items-center gap-3 rounded-md text-xs font-mono uppercase tracking-wider transition-all duration-150 border {} {}",
                            if collapsed.get() { "justify-center px-2 py-2.5" } else { "px-3 py-2" },
                            if current(&Page::Tunnels) { "text-accent border-accent/50 bg-accent/10" } else { "text-text-secondary border-border bg-background/50 hover:border-accent/30 hover:text-text-primary hover:bg-background" })
                        on:click=move |_| page.set(Page::Tunnels)>
                        {view! { <svg class="w-4 h-4 shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z" /></svg> }.into_any()}
                        {move || (!collapsed.get()).then(|| view! { <span>"Connect tunnels"</span> })}
                    </button>
                </div>
                <div class=move || format!("py-2 bg-background/30 flex items-center gap-1.5 flex-wrap {}", if collapsed.get() { "justify-center px-1" } else { "px-3 justify-between" })>
                    {move || (!collapsed.get()).then(|| view! {
                        <div class="text-[10px] text-text-muted font-mono uppercase tracking-wider leading-tight">
                            <span>{concat!("v", env!("CARGO_PKG_VERSION"))}</span>
                            <span class="opacity-50 mx-1">"·"</span>
                            <a href="https://modrinth.com" class="hover:text-accent transition-colors">"Modrinth"</a>
                        </div>
                    })}
                    <div class="flex items-center gap-1.5">
                        <a href="https://discord.gg/rFJeUQ6CbE" class="text-text-muted hover:text-[#5865F2] transition-colors p-0.5" title="Discord" aria-label="Discord">
                            {view! { <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028 14.09 14.09 0 0 0 1.226-1.994.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.03zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" /></svg> }.into_any()}
                        </a>
                        <a href="https://nodexity.com/donate" class="text-text-muted hover:text-red-400 transition-colors p-0.5" title="Donate" aria-label="Donate">
                            {view! { <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z" /></svg> }.into_any()}
                        </a>
                    </div>
                </div>
                <button type="button"
                    title=move || if collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                    aria-label=move || if collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                    class="w-full flex items-center justify-center gap-2 py-2 text-text-muted hover:text-text-primary hover:bg-background/50 transition-colors border-t border-border"
                    on:click=move |_| app.save_settings(json!({ "sidebarCollapsed": !collapsed.get_untracked() }))>
                    <span class="transition-transform duration-200" style:transform=move || if collapsed.get() { "rotate(180deg)" } else { "none" }>
                        {view! { <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 19l-7-7 7-7m8 14l-7-7 7-7" /></svg> }.into_any()}
                    </span>
                    {move || (!collapsed.get()).then(|| view! { <span class="text-[10px] font-mono uppercase tracking-wider">"Collapse"</span> })}
                </button>
            </div>
        </div>
    }
}
