use crate::state::use_app;
use leptos::prelude::*;

#[component]
pub fn JavaStatusIndicator() -> impl IntoView {
    let app = use_app();
    view! {
        <div class="flex items-center gap-2 px-3 py-1.5 border border-border bg-background-secondary rounded pop-in">
            <div class=move || app.java.with(|j| {
                let colour = if j["installed"] == true { "bg-accent" } else { "bg-text-muted" };
                let pulse = if j.is_null() { " pulse" } else { "" };
                format!("h-1.5 w-1.5 rounded-full {colour}{pulse}")
            })></div>
            <span class="text-xs font-mono uppercase tracking-wider text-text-secondary">
                {move || app.java.with(|j| {
                    if j.is_null() {
                        "CHECKING JAVA...".to_string()
                    } else if j["installed"] == true {
                        format!("JAVA {}", j["version"].as_str().filter(|v| !v.is_empty()).unwrap_or("OK"))
                    } else {
                        "JAVA NOT FOUND".to_string()
                    }
                })}
            </span>
        </div>
    }
}
