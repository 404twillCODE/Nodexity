use super::plugins::AddonManager;
use leptos::prelude::*;

#[component]
pub fn ModManager(server_name: String) -> impl IntoView {
    view! { <AddonManager server_name=server_name mods=true /> }
}
