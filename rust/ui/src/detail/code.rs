//! The text editor: coloured text drawn behind a see-through text box, with find and replace.
use super::typing::{self, History};
use leptos::{html, prelude::*};
use wasm_bindgen::JsCast;

/// Bigger files are shown plain: colouring them would make typing slow.
const COLOUR_LIMIT: usize = 150_000;
/// Must match the line height of `.code-editor` in the style sheet.
const LINE: i32 = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Language {
    Plain,
    /// YAML, TOML and `.properties`: `#` comments and `key: value` or `key=value`.
    Config,
    Json,
}

impl Language {
    pub fn of(path: &str) -> Self {
        match path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref() {
            Some("yml" | "yaml" | "toml" | "properties" | "conf" | "cfg") => Self::Config,
            Some("json" | "json5" | "mcmeta") => Self::Json,
            _ => Self::Plain,
        }
    }
}

type Span = (&'static str, usize, usize);

fn value_class(word: &str) -> &'static str {
    let word = word.trim().trim_end_matches(',').trim_end();
    if matches!(word, "true" | "false" | "null" | "~") {
        "hl-word"
    } else if !word.is_empty() && word.parse::<f64>().is_ok_and(f64::is_finite) {
        "hl-number"
    } else {
        ""
    }
}

/// The end of a quoted string starting at `start`, past its closing quote.
fn string_end(line: &str, start: usize) -> usize {
    let bytes = line.as_bytes();
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

fn json_spans(line: &str) -> Vec<Span> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let end = string_end(line, i);
            let key = line[end..].trim_start().starts_with(':');
            spans.push((if key { "hl-key" } else { "hl-string" }, i, end));
            i = end;
        } else if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' {
            let end = i + bytes[i..].iter().take_while(|b| b.is_ascii_alphanumeric() || b"+-.".contains(b)).count();
            spans.push((value_class(&line[i..end]), i, end));
            i = end;
        } else {
            i += 1;
        }
    }
    spans
}

fn config_spans(line: &str) -> Vec<Span> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    if rest.starts_with(['#', '!']) {
        return vec![("hl-comment", indent, line.len())];
    }
    if rest.starts_with('[') {
        return vec![("hl-key", indent, line.len())];
    }
    let mut spans = Vec::new();
    // A list item's dash is not part of its key.
    let start = indent + if rest.starts_with("- ") { 2 } else { 0 };
    let body = &line[start..];
    let separator = if body.starts_with(['"', '\'']) {
        None
    } else {
        body.char_indices()
            .find(|&(i, c)| c == '=' || (c == ':' && matches!(body.as_bytes().get(i + 1), None | Some(b' '))))
            .map(|(i, _)| start + i)
    };
    let mut value = start;
    if let Some(at) = separator {
        spans.push(("hl-key", start, at));
        value = at + 1;
    }
    value += line[value..].len() - line[value..].trim_start().len();
    if value >= line.len() {
        return spans;
    }
    if line[value..].starts_with(['"', '\'']) {
        spans.push(("hl-string", value, string_end(line, value)));
    } else {
        // In `.properties` a `#` inside a value is part of it; after a space it is a YAML comment.
        let comment = line[value..].find(" #").map(|i| value + i + 1);
        let end = comment.unwrap_or(line.len());
        spans.push((value_class(&line[value..end]), value, end));
        if let Some(comment) = comment {
            spans.push(("hl-comment", comment, line.len()));
        }
    }
    spans
}

/// Where `query` appears, ignoring ASCII case: byte ranges that do not overlap.
pub fn find(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    // ASCII lower-casing keeps every byte where it was.
    let (text, query) = (text.to_ascii_lowercase(), query.to_ascii_lowercase());
    text.match_indices(&query).map(|(i, m)| (i, i + m.len())).collect()
}

pub fn replace_all(text: &str, query: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end) in find(text, query) {
        out.push_str(&text[last..start]);
        out.push_str(with);
        last = end;
    }
    out.push_str(&text[last..]);
    out
}

/// One line cut into pieces, each with its classes. `marks` are search hits within the line.
pub fn pieces(line: &str, language: Language, marks: &[(usize, usize, bool)]) -> Vec<(String, String)> {
    let spans = match language {
        Language::Plain => Vec::new(),
        Language::Config => config_spans(line),
        Language::Json => json_spans(line),
    };
    let mut cuts = vec![0, line.len()];
    cuts.extend(spans.iter().flat_map(|s| [s.1, s.2]));
    cuts.extend(marks.iter().flat_map(|m| [m.0, m.1]));
    cuts.retain(|&c| c <= line.len() && line.is_char_boundary(c));
    cuts.sort_unstable();
    cuts.dedup();
    // Spans and marks are in order and never overlap, so each list is walked only once.
    let (mut span, mut mark) = (0, 0);
    cuts.windows(2)
        .map(|w| {
            while span < spans.len() && spans[span].2 <= w[0] {
                span += 1;
            }
            while mark < marks.len() && marks[mark].1 <= w[0] {
                mark += 1;
            }
            let mut class = spans.get(span).filter(|s| s.1 <= w[0] && w[1] <= s.2).map_or("", |s| s.0).to_string();
            if let Some(m) = marks.get(mark).filter(|m| m.0 <= w[0] && w[1] <= m.1) {
                class.push_str(if m.2 { " hl-found hl-current" } else { " hl-found" });
            }
            (class, line[w[0]..w[1]].to_string())
        })
        .collect()
}

/// Each line with the search hits that fall on it.
fn lines(text: &str, hits: &[(usize, usize)], current: usize) -> Vec<(String, Vec<(usize, usize, bool)>)> {
    let mut start = 0;
    let mut next = 0;
    text.split('\n')
        .map(|line| {
            let end = start + line.len();
            // A Windows line ending is not part of what is shown.
            let shown = line.strip_suffix('\r').unwrap_or(line);
            while next < hits.len() && hits[next].1 <= start {
                next += 1;
            }
            let marks = hits.iter().enumerate().skip(next)
                .take_while(|(_, h)| h.0 < end)
                .map(|(i, h)| (h.0.saturating_sub(start), h.1.min(end) - start, i == current))
                .collect();
            start = end + 1;
            (shown.to_string(), marks)
        })
        .collect()
}

#[component]
pub fn CodeEditor(
    path: String,
    content: RwSignal<String>,
    editing: RwSignal<bool>,
) -> impl IntoView {
    let language = Language::of(&path);
    let query = RwSignal::new(String::new());
    let replacement = RwSignal::new(String::new());
    let current = RwSignal::new(0usize);
    let scroller = NodeRef::<html::Div>::new();
    let colour = Memo::new(move |_| content.with(|c| c.len() <= COLOUR_LIMIT));
    let hits = Memo::new(move |_| query.with(|q| content.with(|c| find(c, q))));
    let at = move || current.get().min(hits.with(Vec::len).saturating_sub(1));

    let text_box = NodeRef::<html::Textarea>::new();
    // Where the text box has scrolled itself, so the colours can follow it exactly.
    let shift = RwSignal::new((0, 0));
    // The line and column of the chosen hit.
    let hit = RwSignal::new(None::<(i32, i32)>);
    // How wide the text really is, where that is more than was worked out from its characters.
    let wide = RwSignal::new(0);
    // Brings the chosen hit into view.
    let show = move |index: usize| {
        let Some(start) = hits.with_untracked(|h| h.get(index).map(|h| h.0)) else {
            hit.set(None);
            return;
        };
        let Some(area) = scroller.get_untracked() else { return };
        let (line, column) = content.with_untracked(|c| {
            let before = &c[..start];
            let line = before.matches('\n').count() as i32;
            let column = before.rsplit('\n').next().map_or(0, |l| l.chars().map(|ch| if ch == '\t' { 4 } else { 1 }).sum::<i32>());
            (line, column)
        });
        hit.set(Some((line, column)));
        area.set_scroll_top((line * LINE - area.client_height() / 2).max(0));
        // Once drawn, the real position is known: of the mark, or in a file too big to colour,
        // of a point that many characters along.
        request_animation_frame(move || {
            let drawn = area.query_selector(".hl-current, .code-hit-at").ok().flatten()
                .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            if let Some(drawn) = drawn {
                area.set_scroll_left((drawn.offset_left() - area.client_width() / 2).max(0));
            }
        });
    };
    // After typing, the sheet has to be as big as the text and the cursor has to be in view.
    // `forward` says which end of a selection is the moving one.
    let follow = move |text: web_sys::HtmlTextAreaElement, forward: bool| {
        request_animation_frame(move || {
            if text.scroll_width() > text.client_width() {
                wide.set(text.scroll_width() + 8);
            }
            let Some(area) = scroller.get_untracked() else { return };
            let end = if forward { text.selection_end() } else { text.selection_start() };
            let at = end.ok().flatten().unwrap_or(0) as usize;
            let units: Vec<u16> = text.value().encode_utf16().collect();
            let at = at.min(units.len());
            let line = units[..at].iter().filter(|&&u| u == 10).count() as i32;
            // At the end of the longest line, the very end of the sheet has to show.
            let wide_units = |line: &[u16]| line.iter().map(|&u| if u < 128 { 1 } else { 2 }).sum::<usize>();
            let column = at - units[..at].iter().rposition(|&u| u == 10).map_or(0, |i| i + 1);
            let width = wide_units(&units[at - column..at]);
            let longest = units.split(|&u| u == 10).map(wide_units).max().unwrap_or(0);
            if width >= longest && units.get(at).is_none_or(|&u| u == 10) && longest > 40 {
                let sheet = area.clone();
                request_animation_frame(move || sheet.set_scroll_left(sheet.scroll_width()));
            }
            let (top, bottom) = (line * LINE + 16, line * LINE + 16 + LINE);
            if bottom > area.scroll_top() + area.client_height() {
                area.set_scroll_top(bottom - area.client_height());
            } else if top < area.scroll_top() {
                area.set_scroll_top(top);
            }
        });
    };

    // Undo of its own: not every system's text box has one, and none keeps Replace.
    let history = StoredValue::new(History::default());
    let last = StoredValue::new(content.get_untracked());
    Effect::new(move |_| {
        let now = content.get();
        let editing = editing.get();
        let before = last.get_value();
        if !editing {
            history.update_value(History::clear);
        } else if before != now {
            history.update_value(|h| h.changed(before, js_sys::Date::now()));
        }
        last.set_value(now);
    });
    let step_back = move |text: web_sys::HtmlTextAreaElement, redo: bool| {
        let current = content.get_untracked();
        let mut found = None;
        history.update_value(|h| found = if redo { h.redo(&current) } else { h.undo(&current) });
        let Some(found) = found else { return };
        let cursor = typing::changed_end(&current, &found);
        // Set first, so the effect above does not take this for typing.
        last.set_value(found.clone());
        text.set_value(&found);
        content.set(found);
        let _ = text.set_selection_range(cursor, cursor);
        follow(text, true);
    };
    let keys = move |e: web_sys::KeyboardEvent| {
        let text = event_target::<web_sys::HtmlTextAreaElement>(&e);
        let key = e.key();
        let command = (e.ctrl_key() || e.meta_key()) && !e.alt_key();
        // The letter on the key, or on a keyboard without Latin letters, where the key is.
        let letter = match key.as_str() {
            k if k.is_ascii() => k.to_ascii_lowercase(),
            _ => e.code().trim_start_matches("Key").to_ascii_lowercase(),
        };
        if command && editing.get_untracked() && (letter == "z" || letter == "y") {
            e.prevent_default();
            step_back(text, letter == "y" || e.shift_key());
        } else if (key == "PageUp" || key == "PageDown") && !command && !e.alt_key() {
            let Some(area) = scroller.get_untracked() else { return };
            e.prevent_default();
            let page = (area.client_height() / LINE - 1).max(1);
            let down = key == "PageDown";
            let start = text.selection_start().ok().flatten().unwrap_or(0);
            let end = text.selection_end().ok().flatten().unwrap_or(start);
            let backwards = text.selection_direction().ok().flatten().as_deref() == Some("backward");
            let (anchor, moving) = if start == end {
                (start, start)
            } else if backwards {
                (end, start)
            } else {
                (start, end)
            };
            let to = typing::page_move(&text.value(), moving, if down { page } else { -page });
            let anchor = if e.shift_key() { anchor } else { to };
            let direction = if to < anchor { "backward" } else { "forward" };
            let _ = text.set_selection_range_with_direction(anchor.min(to), anchor.max(to), direction);
            area.set_scroll_top((area.scroll_top() + if down { page * LINE } else { -page * LINE }).max(0));
            follow(text, to >= anchor);
        }
    };
    // A file may arrive already wider than expected.
    Effect::new(move |_| {
        content.track();
        request_animation_frame(move || {
            if let Some(text) = text_box.try_get_untracked().flatten() {
                if text.scroll_width() > text.client_width() {
                    wide.try_set(text.scroll_width() + 8);
                }
            }
        });
    });
    let step = move |forward: bool| {
        let count = hits.with_untracked(Vec::len);
        if count == 0 {
            return;
        }
        let now = current.get_untracked().min(count - 1);
        let next = if forward { (now + 1) % count } else { (now + count - 1) % count };
        current.set(next);
        show(next);
    };
    let replace_one = move |_| {
        if !editing.get_untracked() {
            return;
        }
        let index = current.get_untracked().min(hits.with_untracked(Vec::len).saturating_sub(1));
        let Some((start, end)) = hits.with_untracked(|h| h.get(index).copied()) else { return };
        content.update(|c| c.replace_range(start..end, &replacement.get_untracked()));
        // Move on past what was just written, so replacing "a" with "aa" does not stick.
        let after = start + replacement.with_untracked(String::len);
        let next = hits.with_untracked(|h| h.iter().position(|h| h.0 >= after).unwrap_or(0));
        current.set(next);
        show(next);
        if let Some(text) = text_box.get_untracked() {
            let _ = text.focus();
        }
    };
    let replace_every = move |_| {
        if editing.get_untracked() {
            let changed = content.with_untracked(|c| replace_all(c, &query.get_untracked(), &replacement.get_untracked()));
            content.set(changed);
            if let Some(text) = text_box.get_untracked() {
                let _ = text.focus();
            }
        }
    };

    // Each line is told apart by its text, not its number, so adding a line near the top does
    // not draw everything below it again.
    let drawn = move || {
        let index = at();
        let all = content.with(|c| hits.with(|h| lines(c, h, index)));
        let mut seen = std::collections::HashMap::new();
        all.into_iter()
            .map(|line| {
                let nth = seen.entry(line.clone()).or_insert(0u32);
                *nth += 1;
                (*nth, line)
            })
            .collect::<Vec<_>>()
    };
    let layer = move || colour.get().then(|| view! {
        <pre class="code-colours" aria-hidden="true"
            style=move || { let (x, y) = shift.get(); format!("transform: translate({}px, {}px)", -x, -y) }>
            <For each=drawn key=|line| line.clone() children=move |(_, (line, marks))| view! {
                <div class="code-line">
                    {pieces(&line, language, &marks).into_iter().map(|(class, text)| view! { <span class=class>{text}</span> }).collect_view()}
                </div>
            } />
        </pre>
    });
    let bar = move || hit.get().filter(|_| !colour.get() && !query.with(String::is_empty)).map(|(line, column)| view! {
        <div class="code-hit-line" style=format!("top: {}px", line * LINE + 16)>
            <i class="code-hit-at" style=format!("left: calc({column}ch + 16px)")></i>
        </div>
    });
    let size = move || content.with(|c| {
        let rows = c.split('\n').count();
        let columns = c.split('\n').map(|l| l.chars().map(|ch| if ch == '\t' { 4 } else if ch.is_ascii() { 1 } else { 2 }).sum::<usize>()).max().unwrap_or(0);
        format!("height: {}px; width: {}ch; min-width: max(100%, {}px)", rows as i32 * LINE + 32, columns + 6, wide.get())
    });

    view! {
        <div class="code-editor">
            <div class="code-find">
                <input type="search" aria-label="Find in file" placeholder="Find…"
                    prop:value=move || query.get()
                    on:input=move |e| {
                        query.set(event_target_value(&e));
                        current.set(0);
                        show(0);
                    }
                    on:keydown=move |e| if e.key() == "Enter" { step(!e.shift_key()) } />
                <span class="code-count">
                    {move || match (query.with(String::is_empty), hits.with(Vec::len)) {
                        (true, _) => String::new(),
                        (false, 0) => "No matches".to_string(),
                        (false, n) => format!("{} of {n}", at() + 1),
                    }}
                </span>
                <button class="btn-secondary text-xs px-2 py-1" aria-label="Previous match" on:click=move |_| step(false)>"↑"</button>
                <button class="btn-secondary text-xs px-2 py-1" aria-label="Next match" on:click=move |_| step(true)>"↓"</button>
                {move || editing.get().then(|| view! {
                    <input type="text" aria-label="Replace with" placeholder="Replace with…"
                        prop:value=move || replacement.get() on:input=move |e| replacement.set(event_target_value(&e)) />
                    <button class="btn-secondary text-xs px-2 py-1" on:click=replace_one>"Replace"</button>
                    <button class="btn-secondary text-xs px-2 py-1" on:click=replace_every>"Replace all"</button>
                })}
            </div>
            <div class="code-scroll custom-scrollbar" node_ref=scroller>
                <div class="code-sheet" style=size>
                    {layer}
                    {bar}
                    <textarea node_ref=text_box aria-label="File contents" wrap="off" spellcheck="false" autocapitalize="off" autocomplete="off"
                        prop:value=move || content.get()
                        on:input=move |e| {
                            content.set(event_target_value(&e));
                            follow(event_target::<web_sys::HtmlTextAreaElement>(&e), true);
                        }
                        on:keydown=keys
                        on:scroll=move |e| {
                            let area = event_target::<web_sys::Element>(&e);
                            shift.set((area.scroll_left(), area.scroll_top()));
                        }
                        readonly=move || !editing.get()
                        class:code-plain=move || !colour.get()
                        class:code-locked=move || !editing.get()></textarea>
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coloured(line: &str, language: Language) -> Vec<(String, String)> {
        pieces(line, language, &[]).into_iter().filter(|p| !p.0.is_empty()).collect()
    }

    #[test]
    fn colours_configuration_and_json() {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(coloured("  - port: 25565 # game", Language::Config), [pair("hl-key", "port"), pair("hl-number", "25565 "), pair("hl-comment", "# game")]);
        assert_eq!(coloured("motd=A: server", Language::Config), [pair("hl-key", "motd")]);
        assert_eq!(coloured("# a=b", Language::Config), [pair("hl-comment", "# a=b")]);
        assert_eq!(coloured(r#"{"a": "b\"c", "d": true}"#, Language::Json), [pair("hl-key", "\"a\""), pair("hl-string", r#""b\"c""#), pair("hl-key", "\"d\""), pair("hl-word", "true")]);
    }

    #[test]
    fn never_loses_or_splits_text() {
        for line in ["", "é: ü # ñ", "\"unfinished", "a = 'x\\", "\"é\\é\": 1", "- ", "key:", "🙂=🙂"] {
            for language in [Language::Plain, Language::Config, Language::Json] {
                let joined: String = pieces(line, language, &[]).into_iter().map(|p| p.1).collect();
                assert_eq!(joined, line, "{language:?}");
            }
        }
    }

    #[test]
    fn finds_and_replaces_without_caring_about_case() {
        assert_eq!(find("PvP pvp é pvp", "pvp"), [(0, 3), (4, 7), (11, 14)]);
        assert_eq!(find("abc", ""), []);
        assert_eq!(replace_all("a A b", "a", "aa"), "aa aa b");
        let split = lines("one\ntwo one", &find("one\ntwo one", "one"), 1);
        assert_eq!(split[0].1, [(0, 3, false)]);
        assert_eq!(split[1].1, [(4, 7, true)]);
    }
}
