//! A server's picture (symbol on a coloured tile) and the address friends use.
//!
//! The art goes in `rust/ui/server-icons/<id>.png`. Until a file is there, a plain block in the
//! symbol's colours is drawn instead.
use crate::{api, detail::copy_text, state::{use_app, App, Server, Tone}};
use leptos::{prelude::*, task::spawn_local};
use serde_json::json;
use wasm_bindgen::prelude::*;

/// (id, name, top, left, right)
pub const SYMBOLS: [(&str, &str, &str, &str, &str); 24] = [
    ("grass", "Grass block", "#7cc043", "#8a5a34", "#6d4527"),
    ("crafting-table", "Crafting table", "#c8965a", "#8f6537", "#74502c"),
    ("furnace", "Furnace", "#a9adb3", "#7c8087", "#63676e"),
    ("chest", "Chest", "#d39a3c", "#a8742a", "#87591d"),
    ("bookshelf", "Bookshelf", "#c8965a", "#8c3f3a", "#6d302c"),
    ("tnt", "TNT", "#d9d2c5", "#d24632", "#a93324"),
    ("diamond-sword", "Diamond sword", "#7ff0e6", "#34bdb4", "#23918a"),
    ("diamond-pickaxe", "Diamond pickaxe", "#a5f4ee", "#44c8c0", "#8a5a34"),
    ("redstone", "Redstone", "#ff5b4a", "#c02318", "#8f150d"),
    ("piston", "Piston", "#d2ad74", "#8b8f96", "#6e7279"),
    ("slime", "Slime", "#a8e68a", "#6cbf52", "#52993c"),
    ("cake", "Cake", "#fbf3ee", "#c9874e", "#a86c39"),
    ("campfire", "Campfire", "#ffc14d", "#e8742a", "#6d4527"),
    ("creeper", "Creeper", "#77c957", "#4f9e3a", "#3b7a2b"),
    ("zombie", "Zombie", "#6f9a55", "#4d7a45", "#3a5e35"),
    ("skeleton", "Skeleton", "#e2e4e7", "#b9bcc1", "#979aa0"),
    ("dragon", "Ender dragon", "#4a3a5e", "#2b2238", "#1d1727"),
    ("ender-chest", "Ender chest", "#35606b", "#1f3d47", "#152b33"),
    ("beacon", "Beacon", "#c7fbff", "#63d6e0", "#4aa8b0"),
    ("enchanting-table", "Enchanting table", "#d94a55", "#3b2a52", "#291d3b"),
    ("lantern", "Lantern", "#ffd98a", "#5a6270", "#404754"),
    ("command-block", "Command block", "#e0a875", "#b57948", "#8f5c33"),
    ("sculk", "Sculk", "#1f8f99", "#123a48", "#0b2630"),
    ("compass", "Compass", "#e8e8ea", "#8b8f96", "#c0392b"),
];

/// (id, top, bottom)
pub const COLORS: [(&str, &str, &str); 8] = [
    ("red", "#e0486a", "#a82745"),
    ("orange", "#ff9a3c", "#c9651a"),
    ("yellow", "#ffd23c", "#c99612"),
    ("lime", "#9be03a", "#5f9e17"),
    ("green", "#2fbf5a", "#157a36"),
    ("blue", "#5a63ff", "#2f31b8"),
    ("sky", "#46b4ea", "#1d6f9e"),
    ("purple", "#a95ae8", "#6a2ca0"),
];

/// The same for a name every time, and different between names, so it needs no saving.
fn pick(name: &str, salt: u64, count: usize) -> usize {
    let mixed = name.bytes().fold(0xcbf2_9ce4_8422_2325 ^ salt, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    ((mixed >> 17) % count as u64) as usize
}

pub fn symbol_of(server: &Server) -> usize {
    server.icon.as_deref()
        .and_then(|wanted| SYMBOLS.iter().position(|s| s.0 == wanted))
        .unwrap_or_else(|| pick(&server.id, 1, SYMBOLS.len()))
}

pub fn color_of(server: &Server) -> usize {
    server.color.as_deref()
        .and_then(|wanted| COLORS.iter().position(|c| c.0 == wanted))
        .unwrap_or_else(|| pick(&server.id, 2, COLORS.len()))
}

pub fn background(color: usize) -> String {
    format!("background: linear-gradient(165deg, {}, {})", COLORS[color].1, COLORS[color].2)
}

/// Face-to-picture mappings: a drawing in a 0..1 square lands on one face of the block.
const TOP: &str = "matrix(8.2 4.4 8.2 -4.4 3.8 7.6)";
const LEFT: &str = "matrix(8.2 4.4 0 8.8 3.8 7.6)";
const RIGHT: &str = "matrix(8.2 -4.4 0 8.8 12 12)";

/// Little squares of light and shade, the same for a symbol every time: the grain of a texture.
fn grain(seed: usize) -> AnyView {
    let mut dots = Vec::new();
    let mut state = (seed as u32 + 7).wrapping_mul(2_654_435_761);
    for _ in 0..9 {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let (x, y) = ((state >> 8) % 8, (state >> 16) % 8);
        let light = state & 1 == 0;
        dots.push(view! { <rect x=x as f64 / 8.0 y=y as f64 / 8.0 width="0.125" height="0.125" fill=if light { "#fff" } else { "#000" } opacity=if light { ".16" } else { ".14" } /> });
    }
    dots.into_any()
}

/// What makes a symbol itself: drawn on the faces, over the grain.
fn motif(id: &str) -> AnyView {
    match id {
        "grass" => view! {
            <g transform=LEFT><path d="M0 0H1V.3L.9.26.8.34.68.27.56.36.44.28.32.35.2.27.1.34 0 .28Z" fill="#7cc043" /></g>
            <g transform=RIGHT><path d="M0 0H1V.3L.9.26.8.34.68.27.56.36.44.28.32.35.2.27.1.34 0 .28Z" fill="#6aa838" /></g>
        }.into_any(),
        "crafting-table" => view! {
            <g transform=TOP fill="none" stroke="#4a3020" stroke-width=".05" opacity=".7"><path d="M.33 0V1M.66 0V1M0 .33H1M0 .66H1" /></g>
            <g transform=LEFT fill="#4a3020" opacity=".55"><rect x=".12" y=".2" width=".3" height=".5" /><rect x=".55" y=".25" width=".3" height=".08" /><rect x=".55" y=".5" width=".3" height=".08" /></g>
        }.into_any(),
        "furnace" => view! {
            <g transform=LEFT><rect x=".18" y=".42" width=".64" height=".4" rx=".05" fill="#24262b" /><rect x=".26" y=".6" width=".48" height=".16" fill="#ff8a2a" opacity=".85" /></g>
            <g transform=TOP><rect x=".25" y=".25" width=".5" height=".5" fill="#3a3d43" opacity=".6" /></g>
        }.into_any(),
        "chest" => view! {
            <g transform=LEFT><rect x="0" y=".36" width="1" height=".07" fill="#4d3010" opacity=".8" /><rect x=".42" y=".3" width=".16" height=".2" fill="#e8d27a" /></g>
            <g transform=RIGHT><rect x="0" y=".36" width="1" height=".07" fill="#4d3010" opacity=".8" /></g>
        }.into_any(),
        "bookshelf" => view! {
            <g transform=LEFT><rect x=".06" y=".1" width=".88" height=".36" fill="#5b2f2b" /><rect x=".06" y=".54" width=".88" height=".36" fill="#5b2f2b" />
                <rect x=".12" y=".14" width=".1" height=".28" fill="#3e8a5c" /><rect x=".3" y=".14" width=".1" height=".28" fill="#c9a24a" /><rect x=".5" y=".14" width=".1" height=".28" fill="#4a6fc0" />
                <rect x=".16" y=".58" width=".1" height=".28" fill="#b84a4a" /><rect x=".4" y=".58" width=".1" height=".28" fill="#8a5ac0" /><rect x=".66" y=".58" width=".1" height=".28" fill="#3e8a5c" /></g>
        }.into_any(),
        "tnt" => view! {
            <g transform=LEFT><rect x="0" y=".34" width="1" height=".32" fill="#f1ece2" /><rect x=".12" y=".44" width=".76" height=".12" fill="#3b3b3b" opacity=".8" /></g>
            <g transform=RIGHT><rect x="0" y=".34" width="1" height=".32" fill="#f1ece2" /><rect x=".12" y=".44" width=".76" height=".12" fill="#3b3b3b" opacity=".8" /></g>
        }.into_any(),
        "redstone" => view! {
            <g transform=LEFT fill="#ffd2cc"><rect x=".2" y=".25" width=".14" height=".14" /><rect x=".62" y=".5" width=".14" height=".14" /><rect x=".3" y=".68" width=".14" height=".14" /></g>
        }.into_any(),
        "beacon" | "lantern" => view! {
            <g transform=TOP><rect x=".3" y=".3" width=".4" height=".4" fill="#fff" opacity=".55" /></g>
        }.into_any(),
        "creeper" | "zombie" | "skeleton" => view! {
            <g transform=LEFT fill="#10161a" opacity=".78"><rect x=".16" y=".24" width=".24" height=".24" /><rect x=".6" y=".24" width=".24" height=".24" /><rect x=".38" y=".52" width=".24" height=".3" /></g>
        }.into_any(),
        _ => ().into_any(),
    }
}

pub fn symbol_art(index: usize) -> impl IntoView {
    let (id, _, top, left, right) = SYMBOLS[index];
    // The drawing is replaced by the picture only once the picture has really loaded.
    let has_picture = RwSignal::new(false);
    view! {
        <svg viewBox="0 0 24 24" aria-hidden="true" class:is-hidden=move || has_picture.get()>
            <defs>
                <linearGradient id="blk-sheen" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".42" /><stop offset="1" stop-color="#fff" stop-opacity="0" /></linearGradient>
                <linearGradient id="blk-shade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity="0" /><stop offset="1" stop-color="#000" stop-opacity=".3" /></linearGradient>
            </defs>
            <ellipse cx="12" cy="21.6" rx="7.4" ry="1.4" fill="#000" opacity=".28" />
            <path d="M12 3.2 20.2 7.6 12 12 3.8 7.6Z" fill=top />
            <path d="M3.8 7.6 12 12v8.8l-8.2-4.4Z" fill=left />
            <path d="M20.2 7.6 12 12v8.8l8.2-4.4Z" fill=right />
            <g transform=TOP>{grain(index)}</g>
            <g transform=LEFT>{grain(index + 31)}</g>
            <g transform=RIGHT>{grain(index + 67)}</g>
            {motif(id)}
            <path d="M12 3.2 20.2 7.6 12 12 3.8 7.6Z" fill="url(#blk-sheen)" />
            <path d="M3.8 7.6 12 12v8.8l-8.2-4.4Z" fill="url(#blk-shade)" />
            <path d="M20.2 7.6 12 12v8.8l8.2-4.4Z" fill="url(#blk-shade)" />
            <path d="M3.8 7.6 12 3.2l8.2 4.4" fill="none" stroke="#fff" stroke-opacity=".55" stroke-width=".35" stroke-linejoin="round" />
            <path d="M12 12v8.8" stroke="#000" stroke-opacity=".35" stroke-width=".3" />
            <path d="M12 3.2 20.2 7.6v8.8L12 20.8 3.8 16.4V7.6Z" fill="none" stroke="#000" stroke-opacity=".3" stroke-width=".3" stroke-linejoin="round" />
        </svg>
        <img alt="" draggable="false" src=format!("/server-icons/{id}.png")
            class:is-hidden=move || !has_picture.get() on:load=move |_| has_picture.set(true) />
    }
}

#[wasm_bindgen(inline_js = r#"
export function choose_picture() {
  return new Promise((done) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/*';
    // Some web views only report a choice from an input that is on the page.
    input.style.display = 'none';
    document.body.append(input);
    input.oncancel = () => { input.remove(); done(''); };
    input.onchange = async () => {
      input.remove();
      if (!input.files[0]) return done('');
      try {
        const picture = await createImageBitmap(input.files[0]);
        const side = Math.min(picture.width, picture.height);
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = 128;
        canvas.getContext('2d').drawImage(picture, (picture.width - side) / 2, (picture.height - side) / 2, side, side, 0, 0, 128, 128);
        let url = canvas.toDataURL('image/png');
        // Photographs can be large as PNG; a smaller one still looks right on a tile.
        if (url.length > 120000) {
          const small = document.createElement('canvas');
          small.width = small.height = 80;
          small.getContext('2d').drawImage(canvas, 0, 0, 80, 80);
          url = small.toDataURL('image/png');
        }
        done(url);
      } catch (e) {
        done('error');
      }
    };
    input.click();
  });
}
"#)]
extern "C" {
    fn choose_picture() -> js_sys::Promise;
}

pub fn tile(symbol: usize, color: usize, image: Option<String>) -> impl IntoView {
    let own = image.is_some();
    view! {
        <span class="server-icon" class:has-image=own style=background(color)>
            {match image {
                Some(url) => view! { <img alt="" draggable="false" src=url /> }.into_any(),
                None => symbol_art(symbol).into_any(),
            }}
        </span>
    }
}

/// The tile for a server, following any change to it.
#[component]
pub fn ServerIcon(#[prop(into)] server: Signal<Option<Server>>) -> impl IntoView {
    let looks = Memo::new(move |_| server.with(|s| s.as_ref().map(|s| (symbol_of(s), color_of(s), s.icon_image.clone()))));
    move || looks.get().map(|(symbol, color, image)| tile(symbol, color, image))
}

fn save(app: App, id: String, changes: serde_json::Value, done: impl FnOnce(bool) + 'static) {
    spawn_local(async move {
        let result = api::reply("update_server_details", json!({ "serverName": id, "changes": changes })).await;
        let ok = result["success"] == true;
        if ok {
            app.refresh_servers().await;
        } else {
            app.notify(Tone::Error, "Could not save", result["error"].as_str().unwrap_or("Try again.").to_string());
        }
        done(ok);
    });
}

/// (symbol, colour, own picture)
pub type Looks = (usize, usize, Option<String>);

/// One thing the user changed. Only that is saved, so a quick second click cannot undo the first.
pub enum Change {
    Color(usize),
    Symbol(usize),
    Image(Option<String>),
}

/// The window for choosing a picture: a colour, then a symbol or the user's own image.
pub fn chooser(open: RwSignal<bool>, looks: Signal<Looks>, name: Signal<String>, change: Callback<Change>) -> impl IntoView {
    let app = use_app();
    let upload = move |_| spawn_local(async move {
        let Ok(url) = wasm_bindgen_futures::JsFuture::from(choose_picture()).await else { return };
        let url = url.as_string().unwrap_or_default();
        if url == "error" {
            app.notify(Tone::Error, "Could not use that picture", "Try a PNG or JPG file.".to_string());
        } else if !url.is_empty() {
            change.try_run(Change::Image(Some(url)));
        }
    });
    let own = move || looks.with(|l| l.2.is_some());
    view! {
        <div class="nodexity-app app-modal-layer icon-layer" on:click=move |_| open.set(false)>
            <div class="icon-picker" role="dialog" aria-label="Server icon" on:click=|e| e.stop_propagation()>
                <header>
                    <span class="icon-preview">{move || { let (s, c, i) = looks.get(); tile(s, c, i) }}</span>
                    <div>
                        <h2>"Server icon"</h2>
                        <p>{move || name.get()}</p>
                    </div>
                    <button type="button" class="btn-primary" on:click=move |_| open.set(false)>"Done"</button>
                </header>
                <div class="icon-own">
                    <button type="button" class="chip" on:click=upload>"Use my own picture…"</button>
                    {move || own().then(|| view! {
                        <button type="button" class="chip" on:click=move |_| change.run(Change::Image(None))>"Remove picture"</button>
                    })}
                </div>
                <h3>"Background"</h3>
                <div class="icon-colors">
                    {COLORS.iter().enumerate().map(|(index, &(id, _, _))| view! {
                        <button type="button" aria-label=id title=id style=background(index)
                            aria-pressed=move || (looks.with(|l| l.1) == index).to_string()
                            on:click=move |_| change.run(Change::Color(index))></button>
                    }).collect_view()}
                </div>
                <h3>"Symbol"</h3>
                <div class="icon-symbols custom-scrollbar">
                    {SYMBOLS.iter().enumerate().map(|(index, &(_, name, ..))| view! {
                        <button type="button" aria-label=name title=name
                            aria-pressed=move || (!own() && looks.with(|l| l.0) == index).to_string()
                            on:click=move |_| change.run(Change::Symbol(index))>
                            <span class="server-icon">{symbol_art(index)}</span>
                        </button>
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
}

/// Choosing a server's picture. Every click is saved at once.
#[component]
pub fn IconPicker(#[prop(into)] server: Signal<Option<Server>>, open: RwSignal<bool>) -> impl IntoView {
    let app = use_app();
    let looks = Signal::derive(move || server.with(|s| s.as_ref()
        .map_or((0, 0, None), |s| (symbol_of(s), color_of(s), s.icon_image.clone()))));
    let name = Signal::derive(move || server.with(|s| s.as_ref().map(|s| s.name.clone()).unwrap_or_default()));
    let change = Callback::new(move |change: Change| {
        let Some(id) = server.with_untracked(|s| s.as_ref().map(|s| s.id.clone())) else { return };
        let changes = match change {
            Change::Color(color) => json!({ "color": COLORS[color].0 }),
            // Choosing a symbol puts the picture away.
            Change::Symbol(symbol) => json!({ "icon": SYMBOLS[symbol].0, "iconImage": "" }),
            Change::Image(image) => json!({ "iconImage": image.unwrap_or_default() }),
        };
        save(app, id, changes, |_| {});
    });
    view! { {move || open.get().then(|| chooser(open, looks, name, change))} }
}

/// The address on this network, always. Pointing at it shows the one for friends elsewhere,
/// where it can be added, copied or changed.
#[component]
pub fn Address(#[prop(into)] server: Signal<Option<Server>>, local: RwSignal<Option<String>>) -> impl IntoView {
    let app = use_app();
    let editing = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let public = Memo::new(move |_| server.with(|s| s.as_ref().and_then(|s| s.public_address.clone()).filter(|a| !a.is_empty())));
    let local_full = Memo::new(move |_| {
        let port = server.with(|s| s.as_ref().map_or(25565, |s| s.port));
        format!("{}:{port}", local.get().unwrap_or_else(|| "localhost".into()))
    });
    let copy = move |address: String| spawn_local(async move {
        if copy_text(&address).await {
            app.notify(Tone::Success, "Address copied", address);
        } else {
            app.notify(Tone::Error, "Could not copy", address);
        }
    });
    let edit = move || {
        draft.set(public.get_untracked().unwrap_or_default());
        editing.set(true);
    };
    let store = move || {
        let Some(id) = server.with_untracked(|s| s.as_ref().map(|s| s.id.clone())) else { return };
        save(app, id, json!({ "publicAddress": draft.get_untracked() }), move |ok| {
            if ok {
                editing.try_set(false);
            }
        });
    };
    view! {
        <div class="address" class:is-editing=move || editing.get()>
            <div class="address-box">
            <button type="button" class="address-local" title="Copy the address for this network" on:click=move |_| copy(local_full.get_untracked())>
                <small>"Local"</small><code>{move || local_full.get()}</code><span aria-hidden="true">"⧉"</span>
            </button>
            <div class="address-public">
                <small>"Join address"</small>
                {move || if editing.get() {
                    view! {
                        <form on:submit=move |e| { e.prevent_default(); store(); }>
                            <input type="text" aria-label="Join address" placeholder="name.playit.gg:12345" autofocus=true
                                prop:value=move || draft.get() on:input=move |e| draft.set(event_target_value(&e))
                                on:keydown=move |e| if e.key() == "Escape" { editing.set(false) } />
                            <button type="submit">"Save"</button>
                            <button type="button" on:click=move |_| editing.set(false)>"Cancel"</button>
                        </form>
                    }.into_any()
                } else if let Some(address) = public.get() {
                    let copied = address.clone();
                    view! {
                        <div>
                            <code>{address}</code>
                            <button type="button" on:click=move |_| copy(copied.clone())>"Copy"</button>
                            <button type="button" aria-label="Edit join address" title="Edit" on:click=move |_| edit()>"✎"</button>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <button type="button" class="address-add" on:click=move |_| edit()>"＋ Add public address"</button>
                        <p>"The address from playit.gg or another tunnel, for friends outside your network."</p>
                    }.into_any()
                }}
            </div>
            </div>
        </div>
    }
}
