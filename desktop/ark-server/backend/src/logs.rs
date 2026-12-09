//! Reading the server's log file as it grows.
use serde::Serialize;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub time: String,
    pub text: String,
    /// "info", "warning", "error" or "player".
    pub kind: &'static str,
}

/// `[2026.01.02-03.04.05:123][ 12]Text` becomes ("03:04:05", "Text").
fn split_stamp(line: &str) -> (String, &str) {
    if let Some(rest) = line.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let stamp = &rest[..end];
            if stamp.len() >= 19 && stamp.as_bytes()[4] == b'.' && stamp.as_bytes()[10] == b'-' {
                let t = stamp[11..19].replace('.', ":");
                let after = &rest[end + 1..];
                let after = after.strip_prefix('[').and_then(|a| a.split_once(']')).map(|(_, r)| r).unwrap_or(after);
                return (t, after);
            }
        }
    }
    (String::new(), line)
}

pub fn classify(text: &str) -> &'static str {
    let t = text.to_ascii_lowercase();
    if t.contains("joined this ark") || t.contains("left this ark") { "player" }
    else if t.contains("error:") || t.contains("fatal") || t.contains("[error]") || t.contains("crash") { "error" }
    else if t.contains("warning:") || t.contains("[warning]") { "warning" }
    else { "info" }
}

pub fn parse(line: &str) -> Line {
    let (time, text) = split_stamp(line.trim_end());
    Line { time, text: text.trim_start().to_string(), kind: classify(text) }
}

/// New lines since `offset` (None: the last ~48 KB). Returns the lines and the next offset.
/// A log that restarted (smaller than the offset) is read from its start.
pub fn read_from(path: &Path, offset: Option<u64>) -> (Vec<Line>, u64) {
    let Ok(mut f) = File::open(path) else { return (vec![], 0) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut start = match offset { Some(o) if o <= len => o, Some(_) => 0, None => len.saturating_sub(48 * 1024) };
    // Stay on a line boundary when starting mid-file.
    if offset.is_none() && start > 0 { start = start.saturating_sub(1); }
    if f.seek(SeekFrom::Start(start)).is_err() { return (vec![], len); }
    let mut bytes = Vec::new();
    // Read at most 512 KB per call; the next call continues.
    let _ = f.take(512 * 1024).read_to_end(&mut bytes);
    // Only whole lines count; a half-written last line waits for the next read.
    let complete = bytes.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
    let mut text = String::from_utf8_lossy(&bytes[..complete]).into_owned();
    if offset.is_none() && start > 0 {
        // Drop the cut first line.
        if let Some(i) = text.find('\n') { text = text[i + 1..].to_string(); }
    }
    let lines = text.lines().filter(|l| !l.trim().is_empty()).map(parse).collect();
    (lines, start + complete as u64)
}

pub fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_and_classifies() {
        let l = parse("[2026.01.02-03.04.05:123][  7]Ann joined this ARK!");
        assert_eq!((l.time.as_str(), l.text.as_str(), l.kind), ("03:04:05", "Ann joined this ARK!", "player"));
        assert_eq!(parse("LogTemp: Warning: low memory").kind, "warning");
        assert_eq!(parse("Error: could not load").kind, "error");
        assert_eq!(parse("plain text").time, "");
    }

    #[test]
    fn reads_incrementally_and_survives_truncation() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("ShooterGame.log");
        assert_eq!(read_from(&p, None).0.len(), 0);
        std::fs::write(&p, "one\ntwo\npart").unwrap();
        let (lines, off) = read_from(&p, None);
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["one", "two"]);
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"ial\nthree\n").unwrap();
        let (lines, off2) = read_from(&p, Some(off));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["partial", "three"]);
        std::fs::write(&p, "fresh\n").unwrap();
        let (lines, _) = read_from(&p, Some(off2));
        assert_eq!(lines[0].text, "fresh");
    }
}
