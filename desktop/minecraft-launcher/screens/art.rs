//! The pictures of the launcher: one isometric pixel block per mod loader, drawn as inline SVG.
//!
//! Each block is made of three 8x8 pixel faces that are laid onto a cube with a matrix, so the art
//! needs no files (and nothing can 404). The same drawing is used for the loader tiles when making an
//! instance and, on a coloured tile, for the instance itself.
use leptos::prelude::*;

/// Three corners of the cube, in a 64x64 picture.
const TOP: &str = "matrix(3 -1.625 3 1.625 8 19)";
const LEFT: &str = "matrix(3 1.625 0 3.25 8 19)";
const RIGHT: &str = "matrix(3 -1.625 0 3.25 32 32)";

fn noise(seed: u32, x: u32, y: u32) -> u32 {
    let mut h = seed.wrapping_mul(0x9E37_79B1) ^ x.wrapping_mul(0x85EB_CA6B) ^ y.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// An 8x8 face of speckled pixels in the given colours.
fn speckle(seed: u32, colors: &[&str], skip: impl Fn(u32, u32) -> Option<&'static str>) -> String {
    let mut out = String::new();
    for y in 0..8 {
        for x in 0..8 {
            let fill = skip(x, y).unwrap_or(colors[(noise(seed, x, y) as usize) % colors.len()]);
            out.push_str(&format!("<rect x=\"{x}\" y=\"{y}\" width=\"1.04\" height=\"1.04\" fill=\"{fill}\"/>"));
        }
    }
    out
}

fn face(transform: &str, inner: &str, shade: &str) -> String {
    format!("<g transform=\"{transform}\">{inner}<rect width=\"8\" height=\"8\" fill=\"{shade}\"/></g>")
}

/// The three faces of the block for `loader`, ready to sit inside an svg.
fn cube(loader: &str) -> String {
    // (top pixels, side pixels)
    let (top, left, right, extra_left, extra_right) = match loader {
        "fabric" => {
            // Woven cloth: threads cross over and under one another.
            let weave = |seed: u32, a: &'static str, b: &'static str, c: &'static str| {
                move |x: u32, y: u32| Some(if (x + y) % 2 == 0 { if noise(seed, x, y) % 5 == 0 { c } else { a } } else { b })
            };
            (
                speckle(21, &["#f3e2b6", "#ead2a0", "#f7ebc9"], weave(21, "#ecd7a5", "#dcc08a", "#f7ebc9")),
                speckle(22, &["#c79a5c"], weave(22, "#cfa564", "#b88a4e", "#dcb676")),
                speckle(23, &["#a97f48"], weave(23, "#b58a50", "#9b7343", "#c49a5e")),
                "<path d=\"M0 2.5H8M0 5.5H8\" stroke=\"#ffffff55\" stroke-width=\".18\" stroke-dasharray=\".5 .4\"/>".to_string(),
                "<path d=\"M0 2.5H8M0 5.5H8\" stroke=\"#ffffff33\" stroke-width=\".18\" stroke-dasharray=\".5 .4\"/>".to_string(),
            )
        }
        "quilt" => {
            // Four patches of cloth, stitched together.
            let patch = |seed: u32, p: [(&'static str, &'static str); 4]| {
                move |x: u32, y: u32| { let (a, b) = p[((x / 4) + 2 * (y / 4)) as usize % 4]; Some(if noise(seed, x, y) % 3 == 0 { b } else { a }) }
            };
            let stitch = "<path d=\"M4 0V8M0 4H8\" stroke=\"#fff9\" stroke-width=\".2\" stroke-dasharray=\".5 .4\"/>".to_string();
            (
                speckle(31, &["#b79af0"], patch(31, [("#b79af0", "#a98ae6"), ("#e58ab6", "#d97aa8"), ("#7fa6ee", "#6f98e4"), ("#8bd3c4", "#7bc5b6")])),
                speckle(32, &["#7a5cc0"], patch(32, [("#8f6bd6", "#8260c8"), ("#d9709f", "#cb6492"), ("#5f8fe0", "#5282d2"), ("#5fc0b0", "#52b2a2")])),
                speckle(33, &["#5b4296"], patch(33, [("#6f52b3", "#6347a6"), ("#b95885", "#ab4c78"), ("#4a74c4", "#3e68b6"), ("#46a193", "#3b9385")])),
                stitch.clone(),
                stitch,
            )
        }
        "neoforge" => {
            let anvil = "<path d=\"M1 2H7V3.4H5.6V5L6.6 7H1.4L2.4 5V3.4H1Z\" fill=\"#3a1f0c\" opacity=\".78\"/>".to_string();
            (
                speckle(41, &["#ffb35c", "#ffa74d", "#ffc27a", "#ff9a3c"], |x, y| (x > 2 && x < 5 && y > 2 && y < 5).then_some("#fff0c4")),
                speckle(42, &["#d9792a", "#c96a1f", "#e48a3a"], |_, _| None),
                speckle(43, &["#a85a1b", "#9a4f14", "#b8662a"], |_, _| None),
                anvil.clone(),
                anvil,
            )
        }
        "forge" => {
            let anvil = "<path d=\"M1 2H7V3.4H5.6V5L6.6 7H1.4L2.4 5V3.4H1Z\" fill=\"#222831\" opacity=\".85\"/>".to_string();
            (
                speckle(51, &["#8e98a6", "#7f8996", "#9ba5b2"], |x, y| {
                    if (x == 3 || x == 4) && (y == 3 || y == 4) { Some("#ffcf6a") } else if (2..6).contains(&x) && (2..6).contains(&y) { Some("#ff8a2a") } else { None }
                }),
                speckle(52, &["#5f6a78", "#6b7685", "#555f6c"], |_, _| None),
                speckle(53, &["#444d59", "#4d5663", "#3c444f"], |_, _| None),
                anvil.clone(),
                anvil,
            )
        }
        _ => (
            // Vanilla: a block of grass.
            speckle(11, &["#7cc043", "#6fb239", "#8ad14e", "#659f33"], |_, _| None),
            speckle(12, &["#8a5a34", "#7b4f2d", "#95633a", "#6d4527"], |x, y| {
                if y == 0 || (y == 1 && noise(14, x, y) % 3 != 0) || (y == 2 && noise(15, x, y) % 5 == 0) { Some(if noise(16, x, y) % 2 == 0 { "#6fb239" } else { "#7cc043" }) } else { None }
            }),
            speckle(13, &["#6d4527", "#5f3b20", "#7a4d2d"], |x, y| {
                if y == 0 || (y == 1 && noise(17, x, y) % 3 != 0) || (y == 2 && noise(18, x, y) % 5 == 0) { Some(if noise(19, x, y) % 2 == 0 { "#5a9a2c" } else { "#659f33" }) } else { None }
            }),
            String::new(),
            String::new(),
        ),
    };
    format!(
        "{}{}{}\
         <path d=\"M32 6L56 19V45L32 58L8 45V19Z\" fill=\"none\" stroke=\"#0000004d\" stroke-width=\"1\" stroke-linejoin=\"round\"/>\
         <path d=\"M8 19L32 32L56 19M32 32V58\" fill=\"none\" stroke=\"#00000040\" stroke-width=\".8\"/>\
         <path d=\"M9 18.5L32 6.8L55 18.5\" fill=\"none\" stroke=\"#ffffff66\" stroke-width=\".8\" stroke-linecap=\"round\"/>",
        face(TOP, &top, "#ffffff00"),
        face(LEFT, &format!("{left}{extra_left}"), "#0000001f"),
        face(RIGHT, &format!("{right}{extra_right}"), "#00000040"),
    )
}

/// The block as a complete svg.
pub fn svg(loader: &str) -> String {
    format!(
        "<svg viewBox=\"0 0 64 64\" width=\"100%\" height=\"100%\" aria-hidden=\"true\" focusable=\"false\">\
         <ellipse class=\"lc-art-shadow\" cx=\"32\" cy=\"60.5\" rx=\"16\" ry=\"2.6\" fill=\"#000\" opacity=\".38\"/>\
         <g class=\"lc-art-body\">{}</g></svg>",
        cube(loader)
    )
}

/// A loader's block, floating gently. `index` staggers the bobbing of neighbours.
pub fn loader_block(loader: &'static str, index: usize) -> impl IntoView {
    view! { <span class=format!("lc-art lc-art-{loader}") style=format!("--i: {index}") inner_html=svg(loader)></span> }
}

/// An instance's picture: its loader's block on a tile in the instance's colour.
pub fn instance_tile(loader: &str, top: &str, bottom: &str) -> impl IntoView {
    let kind = match loader {
        "fabric" => "fabric",
        "quilt" => "quilt",
        "neoforge" => "neoforge",
        "forge" => "forge",
        _ => "vanilla",
    };
    view! {
        <span class=format!("lc-tile lc-art lc-art-{kind}") style=format!("background: linear-gradient(165deg, {top}, {bottom})") inner_html=svg(kind)></span>
    }
}
