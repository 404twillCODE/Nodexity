//! What a browser window does not do by itself inside Tauri: dragging the frameless window and
//! opening web links in the system browser.
use crate::api;
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "export function drag() { window.__TAURI__.window.getCurrentWindow().startDragging(); }")]
extern "C" {
    fn drag();
}

pub fn open_external(url: &str) {
    api::send("open_external", json!({ "url": url }));
}

pub fn install_handlers() {
    let down = window_event_listener(leptos::ev::mousedown, |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let closest = |selector: &str| target.closest(selector).ok().flatten().is_some();
        // The top edge of every screen drags the window, without an invisible bar over the page.
        let top_edge = e.client_y() < 40;
        if e.button() == 0 && !closest(".-webkit-app-region-no-drag, button, a, input, select, textarea, label, [role=dialog], .server-tabs nav, .app-modal-layer, .app-boot-screen")
            && (top_edge || closest(".-webkit-app-region-drag")) {
            drag();
        }
    });
    let click = window_event_listener(leptos::ev::click, |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let Some(link) = target.closest("a[href]").ok().flatten() else { return };
        let href = link.get_attribute("href").unwrap_or_default();
        if href.starts_with("http://") || href.starts_with("https://") {
            e.prevent_default();
            open_external(&href);
        }
    });
    // Both live as long as the app.
    std::mem::forget(down);
    std::mem::forget(click);
}
