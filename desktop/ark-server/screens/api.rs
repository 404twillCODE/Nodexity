//! Calls into the ARK backend. One Tauri command (`ark_call`) carries every call, so the shared
//! app only has to register that one.
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use std::future::Future;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen(inline_js = r#"
export function ark_sleep(ms) { return new Promise((done) => setTimeout(done, ms)); }
export function ark_copy(text) {
  try { return navigator.clipboard.writeText(text); } catch (e) { return Promise.resolve(); }
}
"#)]
extern "C" {
    fn ark_sleep(ms: u32) -> js_sys::Promise;
    fn ark_copy(text: &str) -> js_sys::Promise;
}

pub async fn sleep(ms: u32) {
    let _ = wasm_bindgen_futures::JsFuture::from(ark_sleep(ms)).await;
}

pub fn copy_text(text: &str) {
    let _ = ark_copy(text);
}

/// Runs a backend call. Errors come back as plain-words text.
pub async fn rpc(name: &str, args: Value) -> Result<Value, String> {
    use serde::Serialize;
    // Plain objects, not Maps, so the backend reads them as JSON.
    let payload = json!({ "name": name, "args": args }).serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(|e| e.to_string())?;
    match tauri_invoke("ark_call", payload).await {
        Ok(v) => serde_wasm_bindgen::from_value::<Value>(v).map_err(|e| e.to_string()),
        Err(e) => Err(e.as_string().unwrap_or_else(|| format!("{e:?}"))),
    }
}

/// Calls `f` now and then every `ms` until the component that asked is gone.
pub fn every<F, Fut>(ms: u32, f: F)
where
    F: Fn() -> Fut + 'static,
    Fut: Future<Output = ()> + 'static,
{
    let gone = StoredValue::new(false);
    on_cleanup(move || gone.set_value(true));
    spawn_local(async move {
        while gone.try_get_value() == Some(false) {
            f().await;
            sleep(ms).await;
        }
    });
}

pub fn bytes(n: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let n = n as f64;
    if n >= GB { format!("{:.1} GB", n / GB) } else { format!("{:.0} MB", n / 1048576.0) }
}

pub fn uptime(secs: u64) -> String {
    match secs {
        s if s >= 86400 => format!("{}d {}h", s / 86400, s % 86400 / 3600),
        s if s >= 3600 => format!("{}h {}m", s / 3600, s % 3600 / 60),
        s => format!("{}m", s / 60),
    }
}

/// A JSON number as text, whole when it is whole.
pub fn bytes_free(v: &Value) -> String {
    match v.as_f64() {
        Some(n) if n.fract() == 0.0 => format!("{}", n as i64),
        Some(n) => format!("{n:.1}"),
        None => String::new(),
    }
}
