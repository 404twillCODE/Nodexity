//! The overview's panels (which, in what order, how big) and what the console lines tell us.
//! Plain logic, so it can be tested without a screen.
use serde_json::{json, Value};

/// Columns of the panel grid.
pub const COLUMNS: u32 = 12;
/// Space between panels in pixels; the stylesheet uses the same. Rows grow with the window.
pub const GAP: f64 = 16.0;
const MIN_W: u32 = 3;
const MIN_H: u32 = 4;
const MAX_H: u32 = 30;

/// Every panel: id, title, width and height when first added.
pub const PANELS: [(&str, &str, u32, u32); 7] = [
    ("cpu", "Processor", 4, 4),
    ("memory", "Memory", 4, 4),
    ("players", "Players", 4, 4),
    ("console", "Console", 8, 7),
    ("activity", "Today", 4, 7),
    ("join", "How to join", 8, 7),
    ("server", "Server", 4, 7),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub id: &'static str,
    pub w: u32,
    pub h: u32,
}

fn known(id: &str) -> Option<(&'static str, &'static str, u32, u32)> {
    PANELS.iter().find(|p| p.0 == id).copied()
}

pub fn title(id: &str) -> &'static str {
    known(id).map_or("", |p| p.1)
}

fn sized(id: &'static str, w: u32, h: u32) -> Panel {
    Panel { id, w: w.clamp(MIN_W, COLUMNS), h: h.clamp(MIN_H, MAX_H) }
}

pub fn defaults() -> Vec<Panel> {
    PANELS.iter().take(5).map(|&(id, _, w, h)| sized(id, w, h)).collect()
}

/// The saved layout, ignoring anything unknown or repeated. Nothing saved means the usual one;
/// an empty list means every panel was closed.
pub fn load(saved: &Value) -> Vec<Panel> {
    let Some(list) = saved.as_array() else { return defaults() };
    let mut out: Vec<Panel> = Vec::new();
    for entry in list {
        let Some((id, _, w, h)) = entry["id"].as_str().and_then(known) else { continue };
        if out.iter().any(|p| p.id == id) {
            continue;
        }
        let number = |key: &str, fallback: u32| entry[key].as_u64().map_or(fallback, |n| n.min(1000) as u32);
        out.push(sized(id, number("w", w), number("h", h)));
    }
    out
}

pub fn save(panels: &[Panel]) -> Value {
    Value::Array(panels.iter().map(|p| json!({ "id": p.id, "w": p.w, "h": p.h })).collect())
}

/// The two panels trade places and keep their own sizes.
pub fn swap(panels: &mut [Panel], a: &str, b: &str) {
    let at = |id: &str| panels.iter().position(|p| p.id == id);
    if let (Some(a), Some(b)) = (at(a), at(b)) {
        panels.swap(a, b);
    }
}

pub fn resize(panels: &mut [Panel], id: &str, w: u32, h: u32) {
    if let Some(panel) = panels.iter_mut().find(|p| p.id == id) {
        *panel = sized(panel.id, w, h);
    }
}

pub fn add(panels: &mut Vec<Panel>, id: &str) {
    if let Some((id, _, w, h)) = known(id) {
        if panels.iter().all(|p| p.id != id) {
            panels.push(sized(id, w, h));
        }
    }
}

/// How many columns and rows a panel dragged to this many pixels should cover.
pub fn cells(width: f64, height: f64, grid_width: f64, row: f64) -> (u32, u32) {
    let column = (grid_width - GAP * f64::from(COLUMNS - 1)) / f64::from(COLUMNS);
    let count = |pixels: f64, one: f64| ((pixels + GAP) / (one + GAP)).round().max(1.0) as u32;
    (count(width, column.max(1.0)), count(height, row.max(1.0)))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Story {
    pub online: Vec<String>,
    /// (time, what happened), newest first.
    pub events: Vec<(String, String)>,
}

/// The part of a log line after its `[time] [thread]:` prefix.
fn message(line: &str) -> &str {
    line.split_once("]: ").map_or(line, |(_, rest)| rest)
}

fn who<'a>(message: &'a str, ending: &str) -> Option<&'a str> {
    // A single word only, so chat such as "<Sam> Kit joined the game" is not believed.
    message.strip_suffix(ending).filter(|n| !n.is_empty() && !n.contains([' ', '<', '[']))
}

/// The server's own "[19:24:21]" stamp, without the seconds.
pub fn stamp(line: &str) -> Option<&str> {
    let clock = line.strip_prefix('[')?.get(..8)?;
    let b = clock.as_bytes();
    (b[2] == b':' && b[5] == b':' && b[0].is_ascii_digit()).then(|| &clock[..5])
}

pub fn story<'a>(lines: impl Iterator<Item = (&'a str, &'a str)>) -> Story {
    let mut story = Story::default();
    for (time, line) in lines {
        let text = message(line);
        // The answer to the app's own `list` polls: the surest account of who is on.
        if let Some((_, names)) = text.strip_prefix("There are ").and_then(|rest| rest.split_once("players online:")) {
            story.online = names.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect();
            continue;
        }
        let event = if let Some(name) = who(text, " joined the game") {
            story.online.retain(|n| n != name);
            story.online.push(name.to_string());
            format!("{name} joined")
        } else if let Some(name) = who(text, " left the game") {
            story.online.retain(|n| n != name);
            format!("{name} left")
        } else if text.starts_with("Starting minecraft server version") {
            story.online.clear();
            "Server starting".to_string()
        } else if text.starts_with("Done (") {
            "Ready to join".to_string()
        } else if text == "Saved the game" {
            "World saved".to_string()
        } else if text == "Stopping server" {
            story.online.clear();
            "Server stopping".to_string()
        } else if text.starts_with("Can't keep up!") {
            "Server is running behind".to_string()
        } else {
            continue;
        };
        story.events.push((stamp(line).unwrap_or(time).to_string(), event));
    }
    story.events.reverse();
    story.events.truncate(30);
    story
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_layouts_survive_junk() {
        assert_eq!(load(&Value::Null), defaults());
        assert!(load(&json!([])).is_empty());
        let loaded = load(&json!([{ "id": "console", "w": 99, "h": 1 }, { "id": "nope" }, { "id": "console" }, { "id": "cpu" }]));
        assert_eq!(loaded, vec![Panel { id: "console", w: 12, h: 4 }, Panel { id: "cpu", w: 4, h: 4 }]);
        assert_eq!(load(&save(&loaded)), loaded);
    }

    #[test]
    fn panels_swap_resize_and_come_back() {
        let mut panels = defaults();
        swap(&mut panels, "cpu", "console");
        assert_eq!((panels[0].id, panels[0].w, panels[3].id), ("console", 8, "cpu"));
        resize(&mut panels, "cpu", 6, 8);
        assert_eq!((panels[3].w, panels[3].h), (6, 8));
        add(&mut panels, "cpu");
        add(&mut panels, "join");
        assert_eq!(panels.len(), 6);
    }

    #[test]
    fn dragged_pixels_become_cells() {
        // Twelve 80px columns and 28px rows with 16px between them.
        let grid = 12.0 * 80.0 + 11.0 * 16.0;
        assert_eq!(cells(4.0 * 80.0 + 3.0 * 16.0, 4.0 * 28.0 + 3.0 * 16.0, grid, 28.0), (4, 4));
        assert_eq!(cells(10.0, -50.0, grid, 28.0), (1, 1));
    }

    #[test]
    fn the_log_tells_who_is_on() {
        let lines = [
            "[10:00:00] [Server thread/INFO]: Starting minecraft server version 1.21.11",
            "[10:00:09] [Server thread/INFO]: Done (8.1s)! For help, type \"help\"",
            "[10:01:00] [Server thread/INFO]: Alex joined the game",
            "[10:02:00] [Server thread/INFO]: Sam joined the game",
            "[10:03:00] [Server thread/INFO]: <Sam> Kit joined the game",
            "[10:04:00] [Server thread/INFO]: Alex left the game",
        ];
        let story = story(lines.iter().map(|l| ("t", *l)));
        assert_eq!(story.online, ["Sam"]);
        assert_eq!(story.events.first().map(|e| e.1.as_str()), Some("Alex left"));
        assert_eq!(story.events.len(), 5);
        assert_eq!(story.events.first().map(|e| e.0.as_str()), Some("10:04"));
    }

    #[test]
    fn the_player_list_wins_over_missing_join_lines() {
        let lines = ["[10:00:00] [Server thread/INFO]: There are 2 of a max of 20 players online: Alex, Sam"];
        assert_eq!(story(lines.iter().map(|l| ("t", *l))).online, ["Alex", "Sam"]);
    }
}
