//! Calls into the Rust backend. Command names and reply shapes are the ones the app has always used.
use leptos::{prelude::*, task::spawn_local};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "event"], js_name = listen)]
    async fn tauri_listen(event: &str, handler: &js_sys::Function) -> Result<JsValue, JsValue>;
}

fn from_js<T: DeserializeOwned>(value: JsValue) -> Result<T, String> {
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

/// Argument names are camelCase, e.g. `json!({ "serverName": name })`.
pub async fn call<T: DeserializeOwned>(command: &str, args: Value) -> Result<T, String> {
    let args = args.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(|e| e.to_string())?;
    let reply = tauri_invoke(command, args).await.map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))?;
    from_js(reply)
}

/// A call whose reply is JSON like `{ success, error, .. }`. A failed call becomes the same shape.
pub async fn reply(command: &str, args: Value) -> Value {
    call::<Value>(command, args).await.unwrap_or_else(|e| json!({ "success": false, "error": e }))
}

pub fn send(command: &'static str, args: Value) {
    spawn_local(async move {
        let _ = call::<Value>(command, args).await;
    });
}

/// Runs `handler` for each backend event until the component that asked is gone.
pub fn listen(event: &'static str, handler: impl Fn(Value) + 'static) {
    let closure = Closure::<dyn Fn(JsValue)>::new(move |e: JsValue| {
        let payload = js_sys::Reflect::get(&e, &"payload".into()).unwrap_or(JsValue::NULL);
        handler(from_js(payload).unwrap_or(Value::Null));
    });
    let function: js_sys::Function = closure.as_ref().unchecked_ref::<js_sys::Function>().clone();
    let held = StoredValue::new_local(Some(closure));
    let off = StoredValue::new_local(None::<js_sys::Function>);
    let gone = StoredValue::new(false);
    spawn_local(async move {
        if let Ok(unlisten) = tauri_listen(event, &function).await {
            let unlisten: js_sys::Function = unlisten.unchecked_into();
            if gone.try_get_value() == Some(false) {
                off.set_value(Some(unlisten));
            } else {
                let _ = unlisten.call0(&JsValue::NULL);
            }
        }
    });
    on_cleanup(move || {
        gone.set_value(true);
        if let Some(unlisten) = off.try_get_value().flatten() {
            let _ = unlisten.call0(&JsValue::NULL);
        }
        // Dropped only after unlisten was asked for.
        if let Some(closure) = held.try_update_value(Option::take).flatten() {
            closure.forget();
        }
    });
}
