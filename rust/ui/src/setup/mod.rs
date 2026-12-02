use leptos::prelude::*;

#[component]
pub fn BootSequence(on_complete: Callback<()>) -> impl IntoView {
    on_complete.run(());
}

#[component]
pub fn SetupProgress(#[prop(optional)] startup: bool, #[prop(into)] status: Signal<String>, #[prop(into)] title: String) -> impl IntoView {
    let _ = (startup, status, title);
}

#[component]
pub fn Detection(on_next: Callback<()>) -> impl IntoView {
    let _ = on_next;
}

#[component]
pub fn Options(on_complete: Callback<()>) -> impl IntoView {
    let _ = on_complete;
}
