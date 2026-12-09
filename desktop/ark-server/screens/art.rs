//! Server pictures for ARK: original dinosaur silhouettes on a coloured tile.
//! Every drawing here is made for Nodexity; none is ARK or Studio Wildcard artwork.
use leptos::prelude::*;

/// (id, name, top, bottom)
pub const COLORS: [(&str, &str, &str, &str); 6] = [
    ("ember", "Ember", "#ff9a3c", "#a8340d"),
    ("moss", "Moss", "#8ccf4a", "#24571f"),
    ("lagoon", "Lagoon", "#3fc7c1", "#12506e"),
    ("sand", "Sand", "#e8c27a", "#8a5a24"),
    ("violet", "Dusk", "#a98bff", "#40308f"),
    ("rose", "Rose", "#ff7a96", "#8f2250"),
];

pub const DINOS: [(&str, &str); 12] = [
    ("rex", "Rex"), ("raptor", "Raptor"), ("tricer", "Horned"), ("stego", "Plated"), ("bronto", "Long neck"), ("ptero", "Glider"),
    ("ankylo", "Armoured"), ("spino", "Sail"), ("dilo", "Crested"), ("para", "Duck bill"), ("carno", "Bull"), ("kentro", "Spiky"),
];

pub fn color_index(id: &str) -> usize {
    COLORS.iter().position(|c| c.0 == id).unwrap_or(0)
}

pub fn tile_background(color: &str) -> String {
    let (_, _, top, bottom) = COLORS[color_index(color)];
    format!("background: radial-gradient(120% 80% at 50% 105%, {top}55, transparent 60%), linear-gradient(165deg, {top}, {bottom})")
}

/// The drawing, facing right, standing on a line at y = 55 inside a 64 x 64 box.
/// Shapes use the text colour; the eye is a darker spot.
pub fn dino_svg(id: &str) -> &'static str {
    match id {
        "rex" => r##"<path d="M2 43 Q14 38 26 31 L33 40 Q24 44 14 47Z"/><ellipse cx="33" cy="35" rx="12" ry="9.5" transform="rotate(-12 33 35)"/><path d="M38 29 Q41 20 47 18 L58 19 Q61 22 59 26 L54 28 L55 31 L47 30 Q44 33 43 37Z"/><path d="M28 40 L41 39 L39 55 L29 55 L33 51 L28 50Z"/><path d="M42 37 L48 39 L47 41.5 L41 40Z"/><circle cx="53" cy="22.5" r="1.4" fill="#0a0d12" opacity=".5"/>"##,
        "raptor" => r##"<path d="M2 47 Q14 41 24 35 L30 41 Q20 46 12 50Z"/><ellipse cx="31" cy="39" rx="10" ry="6" transform="rotate(-20 31 39)"/><path d="M36 34 Q40 24 45 22 L57 23 Q60 25 57 28 L50 29 L47 31 Q44 34 42 39Z"/><path d="M27 42 L36 42 L35 49 L40 55 L31 55 L29 52 L26 55 L21 55 L27 49Z"/><path d="M42 40 L50 47 L45 45Z"/><circle cx="52" cy="25.5" r="1.3" fill="#0a0d12" opacity=".5"/>"##,
        "tricer" => r##"<path d="M12 37 L2 45 L15 45Z"/><ellipse cx="28" cy="39" rx="17" ry="11"/><ellipse cx="46" cy="31" rx="6.5" ry="10" transform="rotate(15 46 31)"/><path d="M44 34 L58 38 Q60 43 55 45 L45 45Z"/><path d="M53 36 L63 29 L57 39Z"/><path d="M49 33 L56 22 L53 35Z"/><rect x="12" y="45" width="8" height="10" rx="2"/><rect x="34" y="45" width="8" height="10" rx="2"/><circle cx="50" cy="38.5" r="1.3" fill="#0a0d12" opacity=".5"/>"##,
        "stego" => r##"<path d="M2 44 L14 38 L20 45 L8 48Z"/><path d="M2 38 L8 42 L2 43Z"/><ellipse cx="30" cy="40" rx="16" ry="9" transform="rotate(-6 30 40)"/><path d="M42 39 L56 45 Q57 48 52 48 L42 46Z"/><path d="M18 33 L21 22 L26 32Z"/><path d="M25 31 L29 17 L34 31Z"/><path d="M33 31 L37 19 L41 32Z"/><path d="M40 33 L43 24 L46 35Z"/><rect x="16" y="46" width="7" height="9" rx="2"/><rect x="36" y="46" width="7" height="9" rx="2"/><circle cx="51" cy="44.5" r="1.1" fill="#0a0d12" opacity=".5"/>"##,
        "bronto" => r##"<path d="M15 39 Q6 42 2 51 Q9 46 17 47Z"/><ellipse cx="28" cy="40" rx="15" ry="9"/><path d="M36 36 Q45 30 45 17 L48 9 Q52 6 55 9 L54 12.5 L50 13.5 Q51 31 42 43Z"/><rect x="14" y="44" width="7" height="11" rx="2"/><rect x="34" y="44" width="7" height="11" rx="2"/><circle cx="51.5" cy="9.5" r="1" fill="#0a0d12" opacity=".5"/>"##,
        "ptero" => r##"<path d="M32 27 Q18 12 2 16 Q12 21 14 30 Q22 28 32 35 Q42 28 50 30 Q52 22 62 16 Q46 12 32 27Z"/><ellipse cx="32" cy="32" rx="5" ry="3.5"/><path d="M34 30 L47 27 L61 30 L47 32.5Z"/><path d="M33 29 L28 22 L36 28Z"/><path d="M30 35 L27 44 L31 36Z"/><circle cx="38" cy="29.5" r="1" fill="#0a0d12" opacity=".5"/>"##,
        "ankylo" => r##"<path d="M13 43 L4 47 L14 48Z"/><circle cx="5" cy="48" r="5"/><ellipse cx="30" cy="42" rx="18" ry="9"/><path d="M45 42 L56 45 Q57 48 53 49 L45 48Z"/><path d="M16 34 L19 28 L22 34Z"/><path d="M26 33 L29 26 L32 33Z"/><path d="M36 34 L39 28 L42 35Z"/><rect x="15" y="48" width="8" height="7" rx="2"/><rect x="36" y="48" width="8" height="7" rx="2"/><circle cx="51" cy="45.5" r="1.1" fill="#0a0d12" opacity=".5"/>"##,
        "spino" => r##"<path d="M2 45 Q14 40 22 36 L29 42 Q18 46 8 50Z"/><ellipse cx="31" cy="38" rx="13" ry="8" transform="rotate(-8 31 38)"/><path d="M18 36 Q25 8 42 33Z"/><path d="M38 33 L59 38 L60 42 L46 43 Q43 39 38 40Z"/><path d="M28 41 L40 41 L38 55 L29 55 L33 51 L28 50Z"/><path d="M40 38 L45 41 L43 43Z"/><circle cx="50" cy="38" r="1.1" fill="#0a0d12" opacity=".5"/>"##,
        "dilo" => r##"<path d="M2 45 Q13 40 24 34 L30 41 Q21 46 11 49Z"/><ellipse cx="32" cy="38" rx="10.5" ry="7.5" transform="rotate(-14 32 38)"/><path d="M37 33 Q40 24 45 22 L57 23 Q60 26 57 29 L51 30 L49 33 Q45 35 43 40Z"/><path d="M44 21 L45 12 L49 22Z"/><path d="M50 22 L53 13 L55 24Z"/><path d="M28 41 L38 41 L36 55 L28 55 L31 51 L27 50Z"/><path d="M42 40 L47 42 L45 44Z"/><circle cx="52" cy="25.5" r="1.2" fill="#0a0d12" opacity=".5"/>"##,
        "para" => r##"<path d="M2 48 Q14 43 24 37 L30 43 Q20 48 12 51Z"/><ellipse cx="31" cy="40" rx="11" ry="8" transform="rotate(-10 31 40)"/><path d="M37 35 Q42 25 45 14 L56 12 Q60 14 58 18 L51 20 Q49 29 43 40Z"/><path d="M47 14 Q36 8 30 12 Q40 12 46 20Z"/><path d="M27 43 L37 43 L36 55 L28 55 L31 52 L26 51Z"/><circle cx="53" cy="15.5" r="1.1" fill="#0a0d12" opacity=".5"/>"##,
        "carno" => r##"<path d="M3 43 Q14 39 24 33 L32 41 Q22 45 12 47Z"/><ellipse cx="33" cy="36" rx="13" ry="10" transform="rotate(-10 33 36)"/><path d="M39 29 Q42 22 47 21 L57 24 Q60 28 57 31 L52 32 L50 35 L44 33 Q43 36 43 40Z"/><path d="M47 22 L49 17 L51 23Z"/><path d="M53 24 L56 19 L56 26Z"/><path d="M28 41 L41 40 L39 55 L29 55 L33 51 L28 50Z"/><path d="M43 38 L48 40 L47 42Z"/><circle cx="53" cy="27" r="1.3" fill="#0a0d12" opacity=".5"/>"##,
        _ => r##"<path d="M4 46 Q14 41 22 39 L26 45 Q16 48 8 51Z"/><ellipse cx="30" cy="42" rx="14" ry="9"/><path d="M12 36 L14 27 L18 35Z"/><path d="M19 33 L22 23 L26 33Z"/><path d="M27 32 L31 22 L34 33Z"/><path d="M35 34 L39 26 L40 37Z"/><path d="M41 40 L56 43 Q58 46 54 48 L42 48Z"/><rect x="16" y="48" width="6" height="7" rx="2"/><rect x="35" y="48" width="6" height="7" rx="2"/><circle cx="50" cy="44" r="1.1" fill="#0a0d12" opacity=".5"/>"##,
    }
}

/// A silhouette alone, in the text colour.
#[component]
pub fn Dino(#[prop(into)] icon: Signal<String>) -> impl IntoView {
    view! { <svg class="ark-dino" viewBox="0 0 64 64" aria-hidden="true" inner_html=move || dino_svg(&icon.get())></svg> }
}

/// The server's tile: a coloured square with its dinosaur standing on a little hill.
#[component]
pub fn Tile(#[prop(into)] icon: Signal<String>, #[prop(into)] color: Signal<String>) -> impl IntoView {
    view! {
        <span class="server-icon ark-tile" style=move || tile_background(&color.get())>
            <i class="ark-hill"></i>
            <Dino icon=icon />
        </span>
    }
}
