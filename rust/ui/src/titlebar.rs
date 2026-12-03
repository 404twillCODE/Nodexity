use crate::api;
use leptos::prelude::*;
use serde_json::json;

fn action(name: &str) {
    api::send("window_action", json!({ "action": name }));
}

#[component]
pub fn TitleBar(
    /// Only a slim strip with the window buttons, over screens that have their own heading.
    #[prop(optional)] strip: bool,
) -> impl IntoView {
    view! {
        <div class:setup-strip=strip class="app-titlebar h-10 bg-background-secondary border-b border-border flex items-center justify-between px-4 -webkit-app-region-drag">
            <div class="flex items-center gap-2.5 -webkit-app-region-drag">
                <span class="app-brand-mark" aria-hidden="true">"N"</span>
                <span class="text-xs font-mono text-text-secondary tracking-[0.2em]">"NODEXITY"</span>
            </div>
            <div class="flex items-center gap-2 -webkit-app-region-no-drag">
                <button aria-label="Minimize window" class="titlebar-btn titlebar-btn--minimize press" on:click=|_| action("minimize")>
                    <svg width="12" height="12" viewBox="0 0 12 12" fill="none" class="titlebar-icon">
                        <line x1="2" y1="6" x2="10" y2="6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
                    </svg>
                </button>
                <button aria-label="Maximize window" class="titlebar-btn titlebar-btn--maximize press" on:click=|_| action("maximize")>
                    <svg width="12" height="12" viewBox="0 0 12 12" fill="none" class="titlebar-icon">
                        <rect x="1" y="1" width="10" height="10" stroke="currentColor" stroke-width="1.5" fill="none" />
                    </svg>
                </button>
                <button aria-label="Close window" class="titlebar-btn titlebar-btn--close press" on:click=|_| action("close")>
                    <svg width="14" height="14" viewBox="0 0 12 12" fill="none" class="titlebar-icon">
                        <path d="M3 3L9 9M9 3L3 9" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                    </svg>
                </button>
            </div>
        </div>
    }
}
