//! The NBT tree editor. The tree stays as the backend sent it (`{ "type", "name", "value" }`);
//! longs are `[high, low]` pairs, so no 64-bit value is ever held in a floating point number.
use leptos::prelude::*;
use serde_json::{json, Value};
use wasm_bindgen::JsValue;

#[derive(Clone, PartialEq)]
enum Step {
    Key(String),
    Index(usize),
}

/// Replaces the `value` of the tag at `path`.
fn set_at(tag: &mut Value, path: &[Step], new: Value) {
    let Some((head, rest)) = path.split_first() else {
        tag["value"] = new;
        return;
    };
    let kind = tag["type"].as_str().unwrap_or("").to_string();
    let next = match head {
        Step::Key(key) if kind == "compound" => tag.get_mut("value").and_then(|v| v.get_mut(key.as_str())),
        Step::Index(i) if kind == "list" => tag
            .get_mut("value")
            .and_then(|v| v.get_mut("value"))
            .and_then(|v| v.get_mut(*i))
            .filter(|v| v.get("type").is_some()),
        _ => None,
    };
    if let Some(next) = next {
        set_at(next, rest, new);
    }
}

fn get_at<'a>(tag: &'a Value, path: &[Step]) -> Option<&'a Value> {
    path.iter().try_fold(tag, |tag, step| match step {
        Step::Key(key) => tag.get("value")?.get(key.as_str()),
        Step::Index(i) => tag.get("value")?.get("value")?.get(*i),
    })
}

/// Text for a value, as the page has always shown it.
fn plain(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Number(n) if n.is_f64() => js_sys::Number::from(n.as_f64().unwrap_or(0.0))
            .to_string_with_radix(10)
            .map(String::from)
            .unwrap_or_else(|_| n.to_string()),
        Value::Array(a) => a.iter().map(plain).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
        other => other.to_string(),
    }
}

fn display(kind: &str, value: &Value) -> String {
    match value.as_array() {
        Some(a) if matches!(kind, "byteArray" | "intArray" | "longArray") => a.iter().map(plain).collect::<Vec<_>>().join(", "),
        Some(a) => format!("[{}, {}]", a.first().map(plain).unwrap_or_default(), a.get(1).map(plain).unwrap_or_default()),
        None => plain(value),
    }
}

fn whole(n: f64) -> Value {
    if n.abs() <= 9_007_199_254_740_991.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// What typing `text` stores, or nothing while it is not yet a value.
fn parse(kind: &str, text: &str) -> Option<Value> {
    let raw = text.trim();
    if kind == "string" {
        return Some(json!(raw));
    }
    if matches!(kind, "byteArray" | "intArray" | "longArray") {
        let parts: Vec<Value> = raw
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']'))
            .map(|s| js_sys::parse_int(s, 10))
            .filter(|n| !n.is_nan())
            .map(whole)
            .collect();
        // A long array is a list of pairs.
        if kind == "longArray" && parts.len() % 2 == 0 {
            return Some(Value::Array(parts.chunks(2).map(|p| Value::Array(p.to_vec())).collect()));
        }
        return Some(Value::Array(parts));
    }
    if kind == "long" {
        let (high, low) = raw.strip_prefix('[')?.trim_end_matches(']').split_once(',')?;
        return Some(json!([high.trim().parse::<i64>().ok()?, low.trim().parse::<i64>().ok()?]));
    }
    let n = js_sys::parse_float(raw);
    if n.is_nan() {
        return None;
    }
    match kind {
        "byte" | "short" | "int" => Some(whole((n + 0.5).floor())),
        _ => Some(json!(n)),
    }
}

const INPUT: &str = "flex-1 min-w-0 bg-background border border-border rounded px-2 py-0.5 text-text-primary focus:border-accent focus:outline-none text-sm";

fn input(root: RwSignal<Value>, path: Vec<Step>, kind: String, value: &Value, placeholder: Option<&'static str>) -> impl IntoView {
    let shown = display(&kind, value);
    let (typed_path, typed_kind) = (path.clone(), kind.clone());
    view! {
        <input type="text" value=shown.clone() prop:value=shown class=INPUT placeholder=placeholder
            on:input=move |e| {
                if let Some(new) = parse(&typed_kind, &event_target_value(&e)) {
                    root.update(|r| set_at(r, &typed_path, new));
                }
            }
            // Leaving the field shows what was actually stored.
            on:change=move |e| {
                let stored = root.with_untracked(|r| get_at(r, &path).map(|t| display(&kind, &t["value"])));
                if let (Some(stored), Some(target)) = (stored, e.target()) {
                    let _ = js_sys::Reflect::set(&target, &JsValue::from_str("value"), &JsValue::from_str(&stored));
                }
            } />
    }
}

const TOGGLE: &str = "flex items-center gap-1 py-1 text-left hover:bg-background-secondary/50 rounded w-full";
const CHILDREN: &str = "pl-4 border-l border-border ml-1 space-y-0.5";

fn node(root: RwSignal<Value>, tag: &Value, path: Vec<Step>, name: Option<String>, read_only: bool) -> AnyView {
    let kind = tag["type"].as_str().map(String::from).unwrap_or_else(|| plain(&tag["type"]));
    let value = tag["value"].clone();
    let open = RwSignal::new(true);
    let arrow = move || if open.get() { "▼" } else { "▶" };
    match kind.as_str() {
        "byte" | "short" | "int" | "long" | "float" | "double" | "string" => {
            let long_name = name.as_ref().is_some_and(|n| n.encode_utf16().count() > 20);
            view! {
                <div class="flex items-center gap-2 py-0.5 group">
                    {name.map(|n| view! { <span class="text-text-secondary shrink-0" style=long_name.then_some("min-width: 140px")>{n}":"</span> })}
                    <span class="text-text-muted text-xs shrink-0">"("{kind.clone()}")"</span>
                    {if read_only {
                        view! { <span class="text-text-primary break-all">{display(&kind, &value)}</span> }.into_any()
                    } else {
                        input(root, path, kind.clone(), &value, None).into_any()
                    }}
                </div>
            }
            .into_any()
        }
        "compound" => {
            let entries: Vec<(String, Value)> = value
                .as_object()
                .map(|m| m.iter().filter(|(_, t)| !t.is_null()).map(|(k, t)| (k.clone(), t.clone())).collect())
                .unwrap_or_default();
            let count = entries.len();
            let keys = StoredValue::new((entries.into_iter().map(|e| e.0).collect::<Vec<_>>(), path));
            let children = move || {
                let (keys, path) = keys.get_value();
                keys.into_iter()
                    .map(|key| {
                        let mut child = path.clone();
                        child.push(Step::Key(key.clone()));
                        // Read the current tree, so edits survive closing and opening.
                        let tag = root.with_untracked(|r| get_at(r, &child).cloned()).unwrap_or_default();
                        node(root, &tag, child, Some(key), read_only)
                    })
                    .collect_view()
            };
            view! {
                <div class="pl-0">
                    <button type="button" on:click=move |_| open.update(|o| *o = !*o) class=TOGGLE>
                        <span class="text-text-muted">{arrow}</span>
                        {match name {
                            Some(n) => view! { <span class="text-accent font-medium">{n}</span> }.into_any(),
                            None => view! { <span class="text-text-muted">"(root)"</span> }.into_any(),
                        }}
                        <span class="text-text-muted text-xs">"compound · "{count}" entries"</span>
                    </button>
                    {move || open.get().then(|| view! { <div class=CHILDREN>{children()}</div> })}
                </div>
            }
            .into_any()
        }
        "list" => {
            let count = value["value"].as_array().map_or(0, Vec::len);
            let item_type = value["type"].as_str().unwrap_or("unknown").to_string();
            let at = StoredValue::new(path);
            let children = move || {
                let path = at.get_value();
                let items = root
                    .with_untracked(|r| get_at(r, &path).and_then(|t| t["value"]["value"].as_array().cloned()))
                    .unwrap_or_default();
                items
                    .into_iter()
                    .enumerate()
                    .map(|(i, item)| {
                        if item.get("type").is_some() {
                            let mut child = path.clone();
                            child.push(Step::Index(i));
                            view! {
                                <div class="flex items-center gap-2">
                                    <span class="text-text-muted text-xs w-6 shrink-0">"["{i}"]"</span>
                                    {node(root, &item, child, None, read_only)}
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <div class="flex items-center gap-2 py-0.5 pl-6">
                                    <span class="text-text-muted text-xs">"["{i}"]"</span>
                                    <span class="text-text-primary">{plain(&item)}</span>
                                </div>
                            }
                            .into_any()
                        }
                    })
                    .collect_view()
            };
            view! {
                <div class="pl-0">
                    <button type="button" on:click=move |_| open.update(|o| *o = !*o) class=TOGGLE>
                        <span class="text-text-muted">{arrow}</span>
                        {name.map(|n| view! { <span class="text-accent font-medium">{n}</span> })}
                        <span class="text-text-muted text-xs">"list of "{item_type}" · "{count}" items"</span>
                    </button>
                    {move || open.get().then(|| view! { <div class=CHILDREN>{children()}</div> })}
                </div>
            }
            .into_any()
        }
        "byteArray" | "intArray" | "longArray" => {
            let text = if value.is_array() { display(&kind, &value) } else { String::new() };
            view! {
                <div class="flex items-center gap-2 py-0.5">
                    {name.map(|n| view! { <span class="text-text-secondary shrink-0">{n}":"</span> })}
                    <span class="text-text-muted text-xs">"("{kind.clone()}")"</span>
                    {if read_only {
                        view! { <span class="text-text-primary break-all">{if text.is_empty() { "—".to_string() } else { text }}</span> }.into_any()
                    } else {
                        input(root, path, kind.clone(), &value, Some("e.g. 1, 2, 3")).into_any()
                    }}
                </div>
            }
            .into_any()
        }
        _ => view! {
            <div class="py-0.5 text-text-muted">
                {name.map(|n| format!("{n}: "))}"("{kind.clone()}") "{value.to_string()}
            </div>
        }
        .into_any(),
    }
}

/// Edits `root` in place.
#[component]
pub fn NbtEditor(root: RwSignal<Value>, nbt_format: String, #[prop(optional)] read_only: bool) -> impl IntoView {
    let tree = root.get_untracked();
    view! {
        <div class="p-4 font-mono text-sm overflow-auto custom-scrollbar">
            <div class="text-xs text-text-muted mb-2 uppercase tracking-wider">"NBT (editable) · format: "{nbt_format}</div>
            {node(root, &tree, Vec::new(), None, read_only)}
        </div>
    }
}
