//! Mod ids: Steam Workshop for ARK: Survival Evolved, CurseForge for Survival Ascended.

/// Finds mod ids in whatever was pasted: plain numbers, lists, or page links such as
/// `...steamcommunity.com/sharedfiles/filedetails/?id=731604991`. Order is kept, repeats dropped.
pub fn parse_ids(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // A link's own `id=` number wins over other digits in the same word.
    for word in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        if word.is_empty() { continue; }
        let digits = if let Some(i) = word.find("id=") {
            take_digits(&word[i + 3..])
        } else if word.contains("://") || word.contains('/') {
            // Other links: the last all-number path piece (CurseForge pages end with a name, so none).
            word.split(['/', '?', '&']).filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())).next_back().map(str::to_string).unwrap_or_default()
        } else if word.chars().all(|c| c.is_ascii_digit()) {
            word.to_string()
        } else {
            String::new()
        };
        let digits = digits.trim_start_matches('0').to_string();
        if (4..=12).contains(&digits.len()) && !out.contains(&digits) { out.push(digits); }
    }
    out
}

fn take_digits(s: &str) -> String {
    s.chars().take_while(char::is_ascii_digit).collect()
}

/// ASE keeps its mod list in GameUserSettings.ini as `ActiveMods=1,2,3`.
pub fn active_mods_value(ids: &[String]) -> String {
    ids.join(",")
}

pub fn read_active_mods(value: &str) -> Vec<String> {
    parse_ids(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_ids_in_text_and_links() {
        assert_eq!(parse_ids("731604991, 889745138\n731604991"), vec!["731604991", "889745138"]);
        assert_eq!(parse_ids("https://steamcommunity.com/sharedfiles/filedetails/?id=731604991&searchtext=x"), vec!["731604991"]);
        assert_eq!(parse_ids("Structures Plus 731604991 and nonsense 12"), vec!["731604991"]);
        assert_eq!(parse_ids("https://www.curseforge.com/ark-survival-ascended/mods/foo"), Vec::<String>::new());
        assert_eq!(parse_ids("0931874"), vec!["931874"]);
        assert_eq!(read_active_mods(&active_mods_value(&["1234".into(), "5678".into()])), vec!["1234", "5678"]);
    }
}
