//! Text handling for console lines.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Error,
    Warn,
    Info,
}

fn has_word(text: &str, word: &str) -> bool {
    let part = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let bytes = text.as_bytes();
    text.match_indices(word)
        .any(|(at, _)| !(at > 0 && part(bytes.get(at - 1))) && !part(bytes.get(at + word.len())))
}

/// Log level from line content, for color coding.
pub fn log_level(text: &str) -> Option<Level> {
    let t = text.to_ascii_lowercase();
    if has_word(&t, "error") || ["error:", "exception", "fatal"].iter().any(|w| t.contains(w)) {
        Some(Level::Error)
    } else if has_word(&t, "warn") || t.contains("warning") {
        Some(Level::Warn)
    } else if has_word(&t, "info") {
        Some(Level::Info)
    } else {
        None
    }
}

/// The line already starts with a time such as `[14:14:46]` or `[14:14:46 INFO]`.
pub fn has_server_timestamp(text: &str) -> bool {
    fn digits(s: &str, min: usize, max: usize) -> Option<&str> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        (min..=max).contains(&n).then(|| &s[n..])
    }
    let check = || {
        let rest = text.trim_start().strip_prefix('[')?;
        let rest = digits(rest, 1, 2)?.strip_prefix(':')?;
        let mut rest = digits(rest, 2, 2)?;
        if let Some(seconds) = rest.strip_prefix(':') {
            rest = digits(seconds, 2, 2)?;
        }
        let word = rest.trim_start();
        if word.len() < rest.len() {
            let after = word.trim_start_matches(|c: char| c.is_ascii_uppercase());
            if after.len() < word.len() {
                rest = after;
            }
        }
        rest.starts_with(']').then_some(())
    };
    check().is_some()
}

/// Removes terminal color and cursor codes.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: ends at the first character in `@`..`~`.
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            // OSC: ends at BEL or ESC \.
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' {
                        break;
                    }
                    if c == '\u{1b}' {
                        chars.next();
                        break;
                    }
                }
            }
            // Character set selection has one more character.
            Some('(' | ')') => {
                chars.next();
            }
            _ => {}
        }
    }
    out
}

/// Splits `text` into pieces, marking those that match `query` regardless of case.
pub fn highlight(text: &str, query: &str) -> Vec<(String, bool)> {
    let (hay, needle) = (text.to_ascii_lowercase(), query.to_ascii_lowercase());
    let mut parts = Vec::new();
    let mut done = 0;
    if !needle.is_empty() {
        for (at, found) in hay.match_indices(&needle) {
            if at > done {
                parts.push((text[done..at].to_string(), false));
            }
            done = at + found.len();
            parts.push((text[at..done].to_string(), true));
        }
    }
    if done < text.len() {
        parts.push((text[done..].to_string(), false));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_error_level() {
        for line in ["[14:30:00 ERROR]: Something broke", "java.lang.Exception: failure", "FATAL error occurred", "Error: connection refused"] {
            assert_eq!(log_level(line), Some(Level::Error), "{line}");
        }
    }

    #[test]
    fn detects_warn_level() {
        for line in ["[14:30:00 WARN]: Deprecated API", "WARNING: low memory", "*** Warning: something"] {
            assert_eq!(log_level(line), Some(Level::Warn), "{line}");
        }
    }

    #[test]
    fn detects_info_level() {
        for line in ["[14:30:00 INFO]: Server started", "[INFO] Done!"] {
            assert_eq!(log_level(line), Some(Level::Info), "{line}");
        }
    }

    #[test]
    fn no_level_for_other_lines() {
        for line in ["Just some plain text", "", "Loading plugins..."] {
            assert_eq!(log_level(line), None, "{line}");
        }
    }

    #[test]
    fn error_wins_over_warn_and_info() {
        assert_eq!(log_level("[INFO] ERROR occurred"), Some(Level::Error));
        assert_eq!(log_level("[WARN] Exception thrown"), Some(Level::Error));
    }

    #[test]
    fn detects_timestamps() {
        for line in ["[14:30:00] Server started", "[9:05:12] Done", "[14:30:00 INFO]: Ready", "[14:30:00 WARN]: Deprecated", "[14:30] Some message", "  [14:30:00] Indented"] {
            assert!(has_server_timestamp(line), "{line}");
        }
    }

    #[test]
    fn rejects_lines_without_timestamps() {
        for line in ["No timestamp here", "", "Starting server..."] {
            assert!(!has_server_timestamp(line), "{line}");
        }
    }

    #[test]
    fn strips_color_codes() {
        assert_eq!(strip_ansi("\u{1b}[0;32;1mDone\u{1b}[m (1s)\u{1b}[K"), "Done (1s)");
        assert_eq!(strip_ansi("\u{1b}]0;title\u{7}ok"), "ok");
    }
}
