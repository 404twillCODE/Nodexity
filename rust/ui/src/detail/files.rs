use leptos::prelude::*;

#[component]
pub fn FileEditor(server_name: String, #[prop(optional, into)] initial_path: String) -> impl IntoView {
    let _ = server_name; let _ = initial_path;
    view! { <div></div> }
}
