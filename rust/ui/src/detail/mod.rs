mod files;
mod mods;
mod nbt;
mod plugins;
mod properties;
mod worlds;

use leptos::prelude::*;

#[component]
pub fn ServerDetail(server_name: String, on_back: Callback<()>) -> impl IntoView {
    let _ = (server_name, on_back);
    view! { <div></div> }
}
