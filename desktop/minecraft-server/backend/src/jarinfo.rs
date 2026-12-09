//! The version and description a plugin or mod states about itself, read from inside its jar.
use crate::yaml;
use std::{fs, io::Read, path::Path};
use yaml_rust2::Event;
use zip::ZipArchive;

/// A jar is someone else's file, so only this much of any entry is ever unpacked.
const LIMIT: u64 = 256 * 1024;

#[derive(Default, Debug, PartialEq)]
pub struct Info {
    pub version: Option<String>,
    pub description: Option<String>,
}

fn entry(jar: &mut ZipArchive<fs::File>, name: &str) -> Option<String> {
    let mut bytes = Vec::new();
    jar.by_name(name).ok()?.take(LIMIT).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
}

/// One line of reasonable length, or nothing. Unfilled build placeholders count as nothing.
fn tidy(text: Option<&str>) -> Option<String> {
    let line = text?.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty() && !line.contains("${")).then(|| line.chars().take(300).collect())
}

/// The plain `version` and `description` at the top of the file.
fn from_yaml(text: &str) -> Option<Info> {
    let mut info = Info::default();
    // At the top level scalars alternate between a key and its value.
    let mut key: Option<String> = None;
    yaml::walk(text, |event, depth| {
        if depth != 1 {
            return;
        }
        match event {
            Event::Scalar(value, ..) => match key.take() {
                None => key = Some(value.clone()),
                Some(k) if k == "version" => info.version = tidy(Some(value)),
                Some(k) if k == "description" => info.description = tidy(Some(value)),
                Some(_) => {}
            },
            // A list, map or reference as the value.
            Event::MappingStart(..) | Event::SequenceStart(..) | Event::Alias(_) => key = None,
            _ => {}
        }
    })
    .ok()?;
    Some(info)
}

fn from_fabric(text: &str) -> Option<Info> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(Info { version: tidy(json["version"].as_str()), description: tidy(json["description"].as_str()) })
}

fn from_forge(text: &str, manifest: Option<&str>) -> Option<Info> {
    let table: toml::Table = toml::from_str(text).ok()?;
    let first = table.get("mods")?.as_array()?.first()?;
    let value = |key: &str| first.get(key).and_then(|v| v.as_str());
    // Forge usually leaves the version to the jar's manifest.
    let version = tidy(value("version")).or_else(|| {
        tidy(manifest?.lines().find_map(|l| l.strip_prefix("Implementation-Version:")))
    });
    Some(Info { version, description: tidy(value("description")) })
}

/// Anything unreadable just means there is nothing to show.
pub fn read(path: &Path) -> Info {
    let Some(mut jar) = fs::File::open(path).ok().and_then(|f| ZipArchive::new(f).ok()) else {
        return Info::default();
    };
    // Proxy plugins use bungee.yml or velocity-plugin.json.
    for name in ["paper-plugin.yml", "plugin.yml", "bungee.yml"] {
        if let Some(text) = entry(&mut jar, name) {
            return from_yaml(&text).unwrap_or_default();
        }
    }
    for name in ["fabric.mod.json", "velocity-plugin.json"] {
        if let Some(text) = entry(&mut jar, name) {
            return from_fabric(&text).unwrap_or_default();
        }
    }
    for name in ["META-INF/mods.toml", "META-INF/neoforge.mods.toml"] {
        if let Some(text) = entry(&mut jar, name) {
            let manifest = entry(&mut jar, "META-INF/MANIFEST.MF");
            return from_forge(&text, manifest.as_deref()).unwrap_or_default();
        }
    }
    Info::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(dir: &Path, files: &[(&str, &str)]) -> std::path::PathBuf {
        let path = dir.join("a.jar");
        let mut writer = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, text) in files {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    fn info(version: &str, description: &str) -> Info {
        Info { version: Some(version.into()), description: Some(description.into()) }
    }

    #[test]
    fn reads_each_kind_of_jar() {
        let t = tempfile::tempdir().unwrap();
        let read_one = |files: &[(&str, &str)]| read(&jar(t.path(), files));
        assert_eq!(read_one(&[("plugin.yml", "name: A\nversion: 1.5\ndescription: |\n  Two\n  lines\n")]), info("1.5", "Two lines"));
        assert_eq!(read_one(&[("fabric.mod.json", r#"{"version":"2.0","description":"Fabric one"}"#)]), info("2.0", "Fabric one"));
        let forge = "[[mods]]\nmodId=\"x\"\nversion=\"${file.jarVersion}\"\ndescription='''\nForge one\n'''\n";
        let manifest = "Manifest-Version: 1.0\r\nImplementation-Version: 3.1\r\n";
        assert_eq!(read_one(&[("META-INF/mods.toml", forge), ("META-INF/MANIFEST.MF", manifest)]), info("3.1", "Forge one"));
    }

    #[test]
    fn shows_nothing_for_a_jar_it_cannot_read() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(read(&jar(t.path(), &[("other.txt", "x")])), Info::default());
        assert_eq!(read(&jar(t.path(), &[("plugin.yml", ": : [")])), Info::default());
        fs::write(t.path().join("broken.jar"), "not a zip").unwrap();
        assert_eq!(read(&t.path().join("broken.jar")), Info::default());
    }
}
