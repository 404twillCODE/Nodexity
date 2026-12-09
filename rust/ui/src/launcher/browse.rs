//! Browse Modrinth: mods, modpacks, resource packs and shaders. Cards are dealt onto the table one by
//! one; picking one opens its versions, and installing puts it straight into an instance.
use super::{call, count, failed, kind_of, use_lc, Inst};
use crate::state::{use_app, Tone};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Hit {
    id: String,
    slug: String,
    title: String,
    author: String,
    description: String,
    icon: Option<String>,
    downloads: u64,
    categories: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct Ver {
    id: String,
    name: String,
    version_number: String,
    version_type: String,
    game_versions: Vec<String>,
    loaders: Vec<String>,
    required: u64,
}

const KINDS: [(&str, &str); 4] = [("mod", "Mods"), ("modpack", "Modpacks"), ("resourcepack", "Resource packs"), ("shader", "Shaders")];

fn page_name(kind: &str) -> &'static str {
    match kind {
        "modpack" => "modpack",
        "resourcepack" => "resourcepack",
        "shader" => "shader",
        _ => "mod",
    }
}

#[component]
fn Details(hit: Hit, kind: &'static str, target: RwSignal<Option<String>>, on_close: Callback<()>) -> impl IntoView {
    let lc = use_lc();
    let app = use_app();
    let versions = RwSignal::new(None::<Result<Vec<Ver>, String>>);
    let installing = RwSignal::new(None::<String>);
    let id = StoredValue::new(hit.id.clone());
    let title = StoredValue::new(hit.title.clone());
    let inst: Memo<Option<Inst>> = Memo::new(move |_| target.get().and_then(|t| lc.inst(&t)));
    // Loaded for what the chosen instance can run; for a modpack, everything.
    Effect::new(move |_| {
        let chosen = inst.get();
        versions.set(None);
        spawn_local(async move {
            let mut args = json!({ "id": id.get_value(), "projectType": kind });
            if kind != "modpack" {
                if let Some(i) = &chosen {
                    args["loader"] = json!(i.loader);
                    args["mcVersion"] = json!(i.mc_version);
                }
            }
            let reply = call("project_versions", args).await;
            let result = match failed(&reply) {
                Some(e) => Err(e),
                None => Ok(serde_json::from_value::<Vec<Ver>>(reply["versions"].clone()).unwrap_or_default()),
            };
            versions.try_set(Some(result));
        });
    });
    let install = move |version: String| {
        installing.set(Some(version.clone()));
        spawn_local(async move {
            let reply = if kind == "modpack" {
                call("install_modpack", json!({ "versionId": version })).await
            } else {
                let Some(instance) = target.get_untracked() else {
                    app.notify(Tone::Info, "Choose an instance", "Pick where to put it first.");
                    installing.try_set(None);
                    return;
                };
                call("add_content", json!({ "id": instance, "versionId": version, "kind": kind, "title": title.get_value() })).await
            };
            installing.try_set(None);
            match failed(&reply) {
                Some(e) => app.notify(Tone::Error, "Could not install", e),
                None if kind == "modpack" => on_close.run(()),
                None => {
                    let added = reply["added"].as_array().map_or(0, Vec::len);
                    let extra = if added > 1 { format!("and {} it needs", added - 1) } else { String::new() };
                    app.notify(Tone::Success, format!("Added {}", title.get_value()), extra);
                    lc.refresh();
                }
            }
        });
    };
    let url = format!("https://modrinth.com/{}/{}", page_name(kind), hit.slug);
    // Escape closes it, and the window gets focus so the keyboard works at once.
    let panel = NodeRef::<leptos::html::Div>::new();
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            on_close.run(());
        }
    });
    on_cleanup(move || keys.remove());
    Effect::new(move |_| {
        if let Some(el) = panel.get() {
            let _ = el.focus();
        }
    });
    view! {
        <div class="nodexity-app app-modal-layer lc-layer" on:click=move |_| on_close.run(())>
            <div class="lc-details" role="dialog" aria-modal="true" tabindex="-1" node_ref=panel aria-label=hit.title.clone() on:click=|e| e.stop_propagation()>
                <header>
                    {hit.icon.clone().map(|src| view! { <img class="lc-icon" alt="" src=src /> })}
                    <div>
                        <h2>{hit.title.clone()}</h2>
                        <p>{format!("by {} · {} downloads", hit.author, count(hit.downloads))}</p>
                    </div>
                    <button type="button" class="lc-x" aria-label="Close" on:click=move |_| on_close.run(())>"✕"</button>
                </header>
                <p class="lc-desc">{hit.description.clone()}</p>
                <a class="link" href=url>"Open on Modrinth ↗"</a>
                {(kind != "modpack").then(|| view! {
                    <label class="lc-for">
                        <span>"Put it in"</span>
                        <select on:change=move |e| { let v = event_target_value(&e); target.set((!v.is_empty()).then_some(v)); }>
                            <option value="" selected=move || target.with(Option::is_none)>"Choose an instance"</option>
                            {move || lc.instances.get().into_iter().map(|i| {
                                let (value, mine) = (i.id.clone(), i.id.clone());
                                view! { <option value=value selected=move || target.with(|t| t.as_deref() == Some(mine.as_str()))>{format!("{} · {}", i.name, kind_of(&i))}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                })}
                <div class="lc-versions custom-scrollbar">
                    {move || match versions.get() {
                        None => view! { <p class="lc-note">"Looking for versions…"</p> }.into_any(),
                        Some(Err(e)) => view! { <p class="lc-note is-error">{e}</p> }.into_any(),
                        Some(Ok(list)) if list.is_empty() => view! {
                            <p class="lc-note">{if inst.get().is_some() { "No version fits this instance's game version and loader." } else { "No versions found." }}</p>
                        }.into_any(),
                        Some(Ok(list)) => list.into_iter().take(30).map(|v| {
                            let vid = v.id.clone();
                            let waiting = { let vid = vid.clone(); move || installing.with(|i| i.as_deref() == Some(vid.as_str())) };
                            let games = v.game_versions.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                            let loaders = v.loaders.join(", ");
                            view! {
                                <div class="lc-version">
                                    <div>
                                        <strong>{if v.name.is_empty() { v.version_number.clone() } else { v.name.clone() }}</strong>
                                        <small>{format!("{} · {games} · {loaders}{}", v.version_number, if v.required > 0 { format!(" · needs {} more", v.required) } else { String::new() })}</small>
                                    </div>
                                    {(v.version_type != "release").then(|| view! { <em class="lc-tag">{v.version_type.clone()}</em> })}
                                    <button type="button" class="pill is-go" disabled=move || installing.with(Option::is_some) on:click=move |_| install(vid.clone())>
                                        {move || if waiting() { "Installing…" } else if kind == "modpack" { "Install as instance" } else { "Install" }}
                                    </button>
                                </div>
                            }
                        }).collect_view().into_any(),
                    }}
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn Browse(target: Option<String>) -> impl IntoView {
    let lc = use_lc();
    let kind = RwSignal::new("mod");
    let chosen = RwSignal::new(target.clone());
    let draft = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let index = RwSignal::new("relevance".to_string());
    let hits = RwSignal::new(Vec::<Hit>::new());
    let total = RwSignal::new(0u64);
    let loading = RwSignal::new(true);
    let problem = RwSignal::new(None::<String>);
    let open = RwSignal::new(None::<Hit>);
    let generation = StoredValue::new(0u64);
    let token = StoredValue::new(0u64);
    let inst: Memo<Option<Inst>> = Memo::new(move |_| chosen.get().and_then(|t| lc.inst(&t)));
    // Filters: a game version and a loader (empty = the instance's, or any), and categories.
    let version = RwSignal::new(String::new());
    let loader = RwSignal::new(String::new());
    let cats = RwSignal::new(Vec::<String>::new());
    let all_cats = RwSignal::new(Vec::<(String, String)>::new());
    let cats_open = RwSignal::new(false);
    let games = RwSignal::new(Vec::<String>::new());
    spawn_local(async move {
        let reply = call("game_versions", json!({})).await;
        let list: Vec<String> = reply["versions"].as_array().into_iter().flatten().filter_map(|v| v["id"].as_str().map(String::from)).collect();
        games.try_set(list);
    });
    Effect::new(move |_| {
        let kind = kind.get();
        cats.set(Vec::new());
        spawn_local(async move {
            let reply = call("categories", json!({ "projectType": kind })).await;
            let list = reply["categories"].as_array().into_iter().flatten()
                .filter_map(|c| Some((c["name"].as_str()?.to_string(), c["group"].as_str().unwrap_or("").to_string()))).collect();
            all_cats.try_set(list);
        });
    });

    let fetch = move |offset: usize| {
        generation.update_value(|g| *g += 1);
        let mine = generation.get_value();
        if offset == 0 {
            loading.set(true);
        }
        let kind = kind.get_untracked();
        let mut args = json!({ "projectType": kind, "query": query.get_untracked(), "index": index.get_untracked(), "offset": offset });
        // What the instance runs. Packs bring their own loader, so they are not narrowed.
        if let (Some(i), true) = (inst.get_untracked(), kind != "modpack") {
            args["mcVersion"] = json!(i.mc_version);
            args["loader"] = json!(i.loader);
        }
        if !version.get_untracked().is_empty() {
            args["mcVersion"] = json!(version.get_untracked());
        }
        if !loader.get_untracked().is_empty() && matches!(kind, "mod" | "modpack") {
            args["loader"] = json!(loader.get_untracked());
        }
        args["categories"] = json!(cats.get_untracked());
        spawn_local(async move {
            let reply = call("search", args).await;
            // An older answer arriving late must not replace a newer one.
            if generation.try_get_value() != Some(mine) {
                return;
            }
            loading.try_set(false);
            if let Some(e) = failed(&reply) {
                problem.try_set(Some(e));
                return;
            }
            problem.try_set(None);
            let found: Vec<Hit> = serde_json::from_value(reply["hits"].clone()).unwrap_or_default();
            total.try_set(reply["total"].as_u64().unwrap_or(0));
            if offset == 0 { hits.try_set(found); } else { hits.try_update(|h| h.extend(found)); }
        });
    };
    Effect::new(move |_| {
        kind.track();
        query.track();
        index.track();
        chosen.track();
        version.track();
        loader.track();
        cats.track();
        fetch(0);
    });
    let typing = move |text: String| {
        draft.set(text.clone());
        token.update_value(|t| *t += 1);
        let mine = token.get_value();
        set_timeout(move || {
            if token.try_get_value() == Some(mine) {
                query.try_set(text);
            }
        }, Duration::from_millis(320));
    };
    let rows = move || hits.get().into_iter().enumerate().collect::<Vec<(usize, Hit)>>();
    let can_more = Memo::new(move |_| hits.with(Vec::len) as u64 > 0 && (hits.with(Vec::len) as u64) < total.get());
    view! {
        <div class="home lc-browse custom-scrollbar">
            <div class="home-head">
                <div>
                    <h1>"Browse"</h1>
                    <p class="home-count"><i></i>{move || match inst.get() {
                        Some(i) if kind.get() != "modpack" => format!("For {} · {}", i.name, kind_of(&i)),
                        _ => "From Modrinth".to_string(),
                    }}</p>
                </div>
                <div class="home-tools">
                    <label class="app-search">
                        <input type="search" aria-label="Search" placeholder="Search…" prop:value=move || draft.get() on:input=move |e| typing(event_target_value(&e)) />
                    </label>
                    <select class="lc-select" aria-label="Sort" on:change=move |e| index.set(event_target_value(&e))>
                        <option value="relevance">"Best match"</option>
                        <option value="downloads">"Most downloaded"</option>
                        <option value="follows">"Most followed"</option>
                        <option value="updated">"Recently updated"</option>
                        <option value="newest">"Newest"</option>
                    </select>
                </div>
            </div>
            <nav class="lc-kinds" aria-label="What to look for">
                {KINDS.map(|(k, label)| view! {
                    <button type="button" aria-pressed=move || (kind.get() == k).to_string() on:click=move |_| kind.set(k)>{label}</button>
                })}
                <Show when=move || chosen.with(Option::is_some)>
                    <button type="button" class="lc-clear" on:click=move |_| chosen.set(None)>"Any game ✕"</button>
                </Show>
            </nav>
            <div class="lc-filters">
                <label>
                    <span>"Game version"</span>
                    <select class="lc-select" aria-label="Game version" on:change=move |e| version.set(event_target_value(&e))>
                        <option value="" selected=move || version.with(String::is_empty)>{move || inst.get().filter(|_| kind.get() != "modpack").map_or("Any".to_string(), |i| format!("This instance ({})", i.mc_version))}</option>
                        {move || games.get().into_iter().map(|g| { let (v, mine) = (g.clone(), g.clone()); view! { <option value=v selected=move || version.with(|x| *x == mine)>{g}</option> } }).collect_view()}
                    </select>
                </label>
                <Show when=move || matches!(kind.get(), "mod" | "modpack")>
                    <label>
                        <span>"Mod loader"</span>
                        <select class="lc-select" aria-label="Mod loader" on:change=move |e| loader.set(event_target_value(&e))>
                            <option value="" selected=move || loader.with(String::is_empty)>{move || inst.get().filter(|_| kind.get() != "modpack").map_or("Any".to_string(), |i| format!("This instance ({})", super::loader_label(&i.loader)))}</option>
                            {["fabric", "quilt", "forge", "neoforge"].map(|l| view! { <option value=l selected=move || loader.with(|x| x == l)>{super::loader_label(l)}</option> })}
                        </select>
                    </label>
                </Show>
                <button type="button" class="pill" aria-expanded=move || cats_open.get().to_string() on:click=move |_| cats_open.update(|o| *o = !*o)>
                    {move || match cats.with(Vec::len) { 0 => "Categories".to_string(), n => format!("Categories · {n}") }}
                </button>
                <Show when=move || { !cats.with(Vec::is_empty) || !version.with(String::is_empty) || !loader.with(String::is_empty) }>
                    <button type="button" class="lc-clear" on:click=move |_| { cats.set(Vec::new()); version.set(String::new()); loader.set(String::new()); }>"Clear filters ✕"</button>
                </Show>
            </div>
            <Show when=move || cats_open.get()>
                <div class="lc-cats" role="group" aria-label="Categories">
                    <For each=move || all_cats.get() key=|(n, _)| n.clone() children=move |(name, _group): (String, String)| {
                        let (a, b) = (name.clone(), name.clone());
                        view! {
                            <button type="button" class="chip" aria-pressed=move || cats.with(|c| c.contains(&a)).to_string()
                                on:click=move |_| cats.update(|c| { if let Some(p) = c.iter().position(|x| *x == b) { c.remove(p); } else { c.push(b.clone()); } })>
                                {name.replace('-', " ")}
                            </button>
                        }
                    } />
                </div>
            </Show>
            {move || problem.get().map(|e| view! { <p class="lc-note is-error">{e}</p> })}
            <div class="lc-grid" class:is-loading=move || loading.get()>
                <For each=rows key=|(_, h)| h.id.clone() children=move |(n, hit): (usize, Hit)| {
                    let shown = hit.clone();
                    view! {
                        <button type="button" class="lc-hit" style=format!("--i: {}", n % 24) on:click=move |_| open.set(Some(shown.clone()))>
                            {match hit.icon.clone() {
                                Some(src) => view! { <img class="lc-icon" alt="" loading="lazy" src=src /> }.into_any(),
                                None => view! { <span class="lc-icon is-blank"></span> }.into_any(),
                            }}
                            <span class="lc-hit-text">
                                <strong>{hit.title.clone()}</strong>
                                <small>{format!("{} · {}", hit.author, count(hit.downloads))}</small>
                                <span>{hit.description.clone()}</span>
                            </span>
                        </button>
                    }
                } />
            </div>
            <Show when=move || !loading.get() && hits.with(Vec::is_empty) && problem.with(Option::is_none)>
                <p class="lc-note">"Nothing found. Try another word."</p>
            </Show>
            <Show when=move || can_more.get()>
                <div class="lc-more"><button type="button" class="pill" on:click=move |_| fetch(hits.with_untracked(Vec::len))>"Show more"</button></div>
            </Show>
            {move || open.get().map(|hit| {
                let k = kind.get_untracked();
                view! { <Details hit=hit kind=k target=chosen on_close=Callback::new(move |()| open.set(None)) /> }
            })}
        </div>
    }
}
