//! A second look at a configuration file before it is saved. It only ever warns: servers
//! accept some things a strict reader does not.
use std::collections::HashMap;
use yaml_rust2::YamlLoader;

/// What looks wrong with this file, or nothing. Unknown file types are never questioned.
pub fn problem(file_name: &str, content: &str) -> Option<String> {
    let name = file_name.to_ascii_lowercase();
    let content = content.trim_start_matches('\u{feff}');
    match name.rsplit_once('.')?.1 {
        "json" if !content.trim().is_empty() => {
            serde_json::from_str::<serde::de::IgnoredAny>(content).err().map(|e| format!("Not valid JSON: {e}"))
        }
        "yml" | "yaml" => YamlLoader::load_from_str(content).err().map(|e| format!("Not valid YAML: {e}")),
        "toml" => content.parse::<toml::Table>().err().map(|e| {
            let line = e.span().map_or(1, |s| content[..s.start.min(content.len())].matches('\n').count() + 1);
            format!("Not valid TOML at line {line}: {}", e.message())
        }),
        "properties" => repeated_key(content),
        _ => None,
    }
}

/// A key written twice silently keeps only the last value.
fn repeated_key(content: &str) -> Option<String> {
    let mut seen = HashMap::new();
    let mut continued = false;
    for (index, line) in content.lines().enumerate() {
        let carried = continued;
        continued = line.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1;
        let line = line.trim_start();
        if carried || line.is_empty() || line.starts_with(['#', '!']) {
            continue;
        }
        let Some((key, _)) = line.split_once('=') else { continue };
        if let Some(first) = seen.insert(key.trim_end(), index + 1) {
            return Some(format!("\"{}\" is set on line {first} and again on line {}. Only the last one counts.", key.trim_end(), index + 1));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::problem;

    #[test]
    fn warns_about_broken_files_only() {
        for (name, bad) in [("a.json", "{\"a\":1,}"), ("a.yml", "a: [1,\nb: 2"), ("a.toml", "a = \n"), ("server.properties", "pvp=true\npvp=false")] {
            assert!(problem(name, bad).is_some(), "{name}");
        }
        for (name, fine) in [
            ("a.JSON", "\u{feff}[1, 2]"),
            ("a.json", "  "),
            ("a.yml", "a:\n  - b\n  - 'c: d'\n"),
            ("a.toml", "[x]\ny = 1\n"),
            ("server.properties", "#pvp=1\npvp=true\nmotd=a \\\npvp=b"),
            ("latest.log", "{{{"),
            ("noextension", "{{{"),
        ] {
            assert_eq!(problem(name, fine), None, "{name}");
        }
    }
}
