//! What the editor's text box does not do alike on every system: undo, page keys and line endings.

/// Typing closer together than this is undone in one step.
const SAME_STEP_MS: f64 = 500.0;
/// But one step never covers more than this much steady typing.
const LONGEST_STEP_MS: f64 = 4000.0;
const MOST_STEPS: usize = 200;
const MOST_BYTES: usize = 8_000_000;

/// Earlier and undone versions of the text being edited.
#[derive(Default)]
pub struct History {
    back: Vec<String>,
    forward: Vec<String>,
    changed_at: f64,
    step_began: f64,
}

impl History {
    /// `before` has just been changed at `now`, in milliseconds.
    pub fn changed(&mut self, before: String, now: f64) {
        self.forward.clear();
        if self.back.is_empty() || now - self.changed_at > SAME_STEP_MS || now - self.step_began > LONGEST_STEP_MS {
            self.step_began = now;
            self.back.push(before);
            let mut bytes: usize = self.back.iter().map(String::len).sum();
            while self.back.len() > 1 && (self.back.len() > MOST_STEPS || bytes > MOST_BYTES) {
                bytes -= self.back.remove(0).len();
            }
        }
        self.changed_at = now;
    }

    pub fn undo(&mut self, current: &str) -> Option<String> {
        let text = self.back.pop()?;
        self.forward.push(current.to_string());
        self.changed_at = 0.0;
        Some(text)
    }

    pub fn redo(&mut self, current: &str) -> Option<String> {
        let text = self.forward.pop()?;
        self.back.push(current.to_string());
        self.changed_at = 0.0;
        Some(text)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Where the cursor ends up after undoing: just past the last thing that differs. In UTF-16
/// units, as the text box counts.
pub fn changed_end(from: &str, to: &str) -> u32 {
    let (from, to): (Vec<u16>, Vec<u16>) = (from.encode_utf16().collect(), to.encode_utf16().collect());
    let same_start = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let most = from.len().min(to.len()) - same_start;
    let same_end = from.iter().rev().zip(to.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    (to.len() - same_end) as u32
}

/// The position `lines` lines up (negative) or down, in the same column or the end of a shorter
/// line. Positions are in UTF-16 units.
pub fn page_move(text: &str, at: u32, lines: i32) -> u32 {
    let units: Vec<u16> = text.encode_utf16().collect();
    let at = (at as usize).min(units.len());
    let starts: Vec<usize> = std::iter::once(0)
        .chain(units.iter().enumerate().filter(|(_, &u)| u == 10).map(|(i, _)| i + 1))
        .collect();
    let line = starts.partition_point(|&s| s <= at) - 1;
    let target = (line as i64 + i64::from(lines)).clamp(0, starts.len() as i64 - 1) as usize;
    let end = starts.get(target + 1).map_or(units.len(), |next| next - 1);
    let mut to = (starts[target] + (at - starts[line])).min(end);
    // Not between the two halves of one character.
    if units.get(to).is_some_and(|u| (0xDC00..0xE000).contains(u)) {
        to -= 1;
    }
    to as u32
}

/// A text box only keeps `\n`, so Windows line endings are taken out for it and put back on save.
/// A file mixing both is left to become `\n`.
pub fn from_file(text: &str) -> (String, bool) {
    let windows = text.matches("\r\n").count();
    let crlf = windows > 0 && windows == text.matches('\n').count();
    (text.replace("\r\n", "\n"), crlf)
}

pub fn to_file(text: &str, crlf: bool) -> String {
    if crlf {
        text.replace('\n', "\r\n")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoes_and_redoes_in_steps() {
        let mut history = History::default();
        history.changed("".into(), 1000.0);
        history.changed("a".into(), 1100.0);
        history.changed("ab".into(), 2000.0);
        assert_eq!(history.undo("abc").as_deref(), Some("ab"));
        assert_eq!(history.undo("ab").as_deref(), Some(""));
        assert_eq!(history.undo(""), None);
        assert_eq!(history.redo("").as_deref(), Some("ab"));
        history.changed("ab".into(), 2001.0);
        assert_eq!(history.redo("abX"), None);
    }

    #[test]
    fn finds_where_a_change_ends() {
        assert_eq!(changed_end("hello world", "hello there world"), 12);
        assert_eq!(changed_end("aaa", "aa"), 2);
        assert_eq!(changed_end("", "é🙂"), 3);
    }

    #[test]
    fn moves_by_pages() {
        let text = "abcd\nef\n\nghijk";
        assert_eq!(page_move(text, 3, 1), 7);
        assert_eq!(page_move(text, 3, 3), 12);
        assert_eq!(page_move(text, 12, -10), 3);
        assert_eq!(page_move(text, 1, 99), 10);
        assert_eq!(page_move("ab\n🙂", 1, 1), 3);
    }

    #[test]
    fn keeps_windows_line_endings() {
        assert_eq!(from_file("a\r\nb\r\n"), ("a\nb\n".into(), true));
        assert_eq!(to_file("a\nb\n", true), "a\r\nb\r\n");
        assert!(!from_file("a\nb\r\n").1);
        assert!(!from_file("one line").1);
    }
}
