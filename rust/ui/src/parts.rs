//! Small pieces used on several screens.
use crate::state::{use_app, Tone};
use leptos::prelude::*;

#[component]
pub fn ToggleSwitch(
    #[prop(into)] checked: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
    #[prop(into)] label: String,
) -> impl IntoView {
    view! {
        <label class="switch ">
            <input class="toggle" type="checkbox" aria-label=label prop:checked=move || checked.get()
                on:change=move |e| on_change(event_target_checked(&e)) />
            <span class="slider"></span>
            <span class="card-side"></span>
        </label>
    }
}

#[component]
pub fn StatusBadge(#[prop(into)] status: Signal<String>) -> impl IntoView {
    let dot = move || match status.get().as_str() {
        "RUNNING" => "h-1.5 w-1.5 rounded-full bg-accent pulse",
        "STARTING" => "h-1.5 w-1.5 rounded-full bg-yellow-500 pulse",
        _ => "h-1.5 w-1.5 rounded-full bg-text-muted",
    };
    view! {
        <div class=move || format!("app-status app-status-{} flex items-center gap-2 pop-in", status.get().to_lowercase())>
            <div class=dot></div>
            <span class="text-xs font-mono uppercase tracking-wider text-text-secondary">{move || status.get().to_lowercase()}</span>
        </div>
    }
}

#[component]
pub fn Toasts() -> impl IntoView {
    let app = use_app();
    view! {
        <div class="app-toast-stack fixed bottom-6 right-6 z-50 flex flex-col gap-3">
            <For each=move || app.toasts.get() key=|t| t.id let:toast>
                <div class=format!("app-toast min-w-[260px] max-w-[360px] rounded border px-4 py-3 shadow-lg {}", match toast.tone {
                    Tone::Success => "border-accent/40 bg-accent/10 text-accent",
                    Tone::Error => "border-red-500/40 bg-red-500/10 text-red-200",
                    Tone::Info => "border-border bg-background-secondary text-text-secondary",
                })>
                    <div class="text-xs font-mono uppercase tracking-wider">{toast.title.clone()}</div>
                    {(!toast.message.is_empty()).then(|| view! { <div class="mt-1 text-sm text-text-secondary">{toast.message.clone()}</div> })}
                </div>
            </For>
        </div>
    }
}
