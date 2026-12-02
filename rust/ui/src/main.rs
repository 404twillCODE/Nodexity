//! The Nodexity screens, in Rust.
mod api;

use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

#[component]
fn App() -> impl IntoView {
    let java = RwSignal::new(String::from("Checking Java"));
    spawn_local(async move {
        let found = api::call::<Value>("check_java", json!({})).await.unwrap_or_default();
        java.set(format!("Java {}", found["version"].as_str().unwrap_or("not found")));
        if api::call::<bool>("smoke_enabled", json!({})).await == Ok(true) {
            let text = document().body().map(|b| b.inner_text()).unwrap_or_default();
            let report = json!({ "report": { "text": text, "java": found } });
            let _ = api::call::<Value>("smoke_report", report).await;
        }
    });
    view! {
        <main class="min-h-screen p-8">
            <h1 class="text-2xl font-semibold text-accent">"Nodexity"</h1>
            <p class="text-text-secondary font-mono">{java}</p>
        </main>
    }
}

fn main() {
    leptos::mount::mount_to_body(App);
}
