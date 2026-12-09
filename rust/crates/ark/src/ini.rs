//! A lossless Unreal-style ini file: comments, blank lines, unknown keys, key order, line endings
//! and repeated keys (`+Array=...`) all survive a read and write untouched. Only a line that is
//! changed through `set` or `remove` is rewritten.

#[derive(Debug, Clone, PartialEq)]
enum Line {
    /// Comment, blank or anything that is not a section or a `key=value` pair.
    Raw(String),
    Section { name: String, raw: String },
    Pair { section: String, key: String, value: String, raw: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ini {
    lines: Vec<Line>,
    eol: &'static str,
    bom: bool,
    final_newline: bool,
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let (bom, text) = match text.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let final_newline = text.ends_with('\n');
        let body = text.strip_suffix('\n').map(|t| t.strip_suffix('\r').unwrap_or(t)).unwrap_or(text);
        let mut lines = Vec::new();
        let mut section = String::new();
        if !text.is_empty() {
            for raw in body.split('\n') {
                let raw = raw.strip_suffix('\r').unwrap_or(raw);
                let t = raw.trim();
                if t.starts_with('[') && t.ends_with(']') && t.len() >= 2 {
                    section = t[1..t.len() - 1].to_string();
                    lines.push(Line::Section { name: section.clone(), raw: raw.to_string() });
                } else if t.is_empty() || t.starts_with(';') || t.starts_with('#') || !t.contains('=') {
                    lines.push(Line::Raw(raw.to_string()));
                } else {
                    let (k, v) = t.split_once('=').unwrap();
                    lines.push(Line::Pair { section: section.clone(), key: k.trim().to_string(), value: v.trim().to_string(), raw: raw.to_string() });
                }
            }
        }
        Ini { lines, eol, bom, final_newline }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        if self.bom {
            out.push('\u{feff}');
        }
        let n = self.lines.len();
        for (i, line) in self.lines.iter().enumerate() {
            out.push_str(match line {
                Line::Raw(r) | Line::Section { raw: r, .. } | Line::Pair { raw: r, .. } => r,
            });
            if i + 1 < n || self.final_newline {
                out.push_str(self.eol);
            }
        }
        out
    }

    /// The last value of a key, which is the one the game uses.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.get_all(section, key).into_iter().last()
    }

    /// Every value of a key, in file order (for `+Key=` style lists).
    pub fn get_all(&self, section: &str, key: &str) -> Vec<&str> {
        self.lines.iter().filter_map(|l| match l {
            Line::Pair { section: s, key: k, value, .. } if same(s, section) && same(k, key) => Some(value.as_str()),
            _ => None,
        }).collect()
    }

    pub fn sections(&self) -> Vec<&str> {
        self.lines.iter().filter_map(|l| match l { Line::Section { name, .. } => Some(name.as_str()), _ => None }).collect()
    }

    /// Changes the last occurrence of the key, or adds it at the end of its section (creating the
    /// section when needed). Every other line stays exactly as it was.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let last_pair = self.lines.iter().rposition(|l| matches!(l, Line::Pair { section: s, .. } if same(s, section)));
        let found = self.lines.iter().rposition(|l| matches!(l, Line::Pair { section: s, key: k, .. } if same(s, section) && same(k, key)));
        if let Some(i) = found {
            if let Line::Pair { key: k, value: v, raw, .. } = &mut self.lines[i] {
                let indent: String = raw.chars().take_while(|c| c.is_whitespace()).collect();
                *v = value.to_string();
                *raw = format!("{indent}{k}={value}");
            }
            return;
        }
        let new = |s: &str| Line::Pair { section: s.to_string(), key: key.to_string(), value: value.to_string(), raw: format!("{key}={value}") };
        if let Some(i) = last_pair {
            self.lines.insert(i + 1, new(section));
            return;
        }
        if let Some(i) = self.lines.iter().position(|l| matches!(l, Line::Section { name, .. } if same(name, section))) {
            self.lines.insert(i + 1, new(section));
            return;
        }
        // A new section goes at the end, after one blank line when the file has content.
        if !self.lines.is_empty() && !matches!(self.lines.last(), Some(Line::Raw(r)) if r.trim().is_empty()) {
            self.lines.push(Line::Raw(String::new()));
        }
        self.lines.push(Line::Section { name: section.to_string(), raw: format!("[{section}]") });
        self.lines.push(new(section));
        self.final_newline = true;
    }

    /// Removes every line with this key. Returns whether anything was removed.
    pub fn remove(&mut self, section: &str, key: &str) -> bool {
        let before = self.lines.len();
        self.lines.retain(|l| !matches!(l, Line::Pair { section: s, key: k, .. } if same(s, section) && same(k, key)));
        before != self.lines.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "; made up file\r\n[ServerSettings]\r\nXPMultiplier=2.0\r\n# keep me\r\nMyUnknownKey = hello world\r\n+ConfigOverrideItemMaxQuantity=(A=1)\r\n+ConfigOverrideItemMaxQuantity=(B=2)\r\n\r\n[SessionSettings]\r\nSessionName=Test Ark\r\n";

    #[test]
    fn round_trip_is_byte_exact() {
        for text in [SAMPLE, "", "[A]\nx=1", "\u{feff}[A]\nx=1\n\n\n", "no equals\n[B]\n"] {
            assert_eq!(Ini::parse(text).render(), text);
        }
    }

    #[test]
    fn reads_values_case_insensitively_and_lists() {
        let ini = Ini::parse(SAMPLE);
        assert_eq!(ini.get("serversettings", "xpmultiplier"), Some("2.0"));
        assert_eq!(ini.get("ServerSettings", "MyUnknownKey"), Some("hello world"));
        assert_eq!(ini.get_all("ServerSettings", "+ConfigOverrideItemMaxQuantity").len(), 2);
        assert_eq!(ini.get("ServerSettings", "Nope"), None);
        assert_eq!(ini.sections(), vec!["ServerSettings", "SessionSettings"]);
    }

    #[test]
    fn set_keeps_comments_unknown_keys_and_line_endings() {
        let mut ini = Ini::parse(SAMPLE);
        ini.set("ServerSettings", "XPMultiplier", "3.5");
        ini.set("ServerSettings", "TamingSpeedMultiplier", "5");
        ini.set("MessageOfTheDay", "Message", "Hi");
        let out = ini.render();
        assert!(out.contains("; made up file\r\n"));
        assert!(out.contains("# keep me\r\n"));
        assert!(out.contains("MyUnknownKey = hello world\r\n"));
        assert!(out.contains("XPMultiplier=3.5\r\n"));
        assert!(!out.contains("XPMultiplier=2.0"));
        // New key lands inside its own section, after the last pair, before the blank line.
        let after = out.split("+ConfigOverrideItemMaxQuantity=(B=2)\r\n").nth(1).unwrap();
        assert!(after.starts_with("TamingSpeedMultiplier=5\r\n\r\n[SessionSettings]"));
        assert!(out.ends_with("[MessageOfTheDay]\r\nMessage=Hi\r\n"));
        assert_eq!(Ini::parse(&out).get("MessageOfTheDay", "Message"), Some("Hi"));
    }

    #[test]
    fn set_into_empty_section_and_remove() {
        let mut ini = Ini::parse("[A]\n[B]\nx=1\n");
        ini.set("A", "y", "2");
        assert_eq!(ini.render(), "[A]\ny=2\n[B]\nx=1\n");
        assert!(ini.remove("B", "x"));
        assert!(!ini.remove("B", "x"));
        assert_eq!(ini.render(), "[A]\ny=2\n[B]\n");
    }
}
