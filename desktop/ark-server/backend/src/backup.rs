//! Backups of a server's saves and settings, as zip files that name themselves.
use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use std::fs;

use std::path::{Path, PathBuf};

/// `<server>_20260102-030405[_label].zip`. The label is made safe for a file name.
pub fn backup_name(server_id: &str, when: DateTime<Local>, label: Option<&str>) -> String {
    let stamp = when.format("%Y%m%d-%H%M%S");
    match label.map(clean_label).filter(|l| !l.is_empty()) {
        Some(l) => format!("{server_id}_{stamp}_{l}.zip"),
        None => format!("{server_id}_{stamp}.zip"),
    }
}

fn clean_label(label: &str) -> String {
    let s: String = label.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else if c.is_whitespace() || c == '_' { '-' } else { '\0' }).filter(|c| *c != '\0').collect();
    s.trim_matches('-').chars().take(30).collect()
}

/// (time, label) from a file name made by `backup_name`.
pub fn parse_backup_name(server_id: &str, file: &str) -> Option<(DateTime<Local>, String)> {
    let rest = file.strip_prefix(server_id)?.strip_prefix('_')?.strip_suffix(".zip")?;
    let (stamp, label) = match rest.split_once('_') { Some((a, b)) => (a, b), None => (rest, "") };
    let naive = NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S").ok()?;
    Some((Local.from_local_datetime(&naive).earliest()?, label.to_string()))
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BackupInfo {
    pub file: String,
    pub when: String,
    pub label: String,
    pub size: u64,
}

pub fn list(dir: &Path, server_id: &str) -> Vec<BackupInfo> {
    let mut v: Vec<(DateTime<Local>, BackupInfo)> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let file = e.file_name().to_string_lossy().into_owned();
        let (when, label) = parse_backup_name(server_id, &file)?;
        Some((when, BackupInfo { file, when: when.format("%Y-%m-%d %H:%M").to_string(), label, size: e.metadata().map(|m| m.len()).unwrap_or(0) }))
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|x| x.1).collect()
}

fn add_dir(zip: &mut zip::ZipWriter<fs::File>, base: &Path, dir: &Path, prefix: &str) -> Result<u64, String> {
    let mut count = 0;
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        let rel = path.strip_prefix(base).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        let name = format!("{prefix}/{rel}");
        if path.is_dir() {
            count += add_dir(zip, base, &path, prefix)?;
        } else if let Ok(mut f) = fs::File::open(&path) {
            // A save being written right now can fail to open; skipping beats failing the backup.
            // Streamed, so a multi-GB world never has to fit in memory.
            zip.start_file(name, opts).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, zip).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

/// Zips `saves` and `config` (either may be missing) into `dest_dir`. Returns the new file name.
pub fn create(server_id: &str, saves: &Path, config: &Path, dest_dir: &Path, label: Option<&str>, now: DateTime<Local>) -> Result<String, String> {
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let name = backup_name(server_id, now, label);
    let target = dest_dir.join(&name);
    let tmp = dest_dir.join(format!("{name}.part"));
    let file = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let built = (|| -> Result<u64, String> {
        let mut zip = zip::ZipWriter::new(file);
        let mut count = 0;
        if saves.is_dir() { count += add_dir(&mut zip, saves, saves, "saves")?; }
        if config.is_dir() { count += add_dir(&mut zip, config, config, "config")?; }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(count)
    })();
    let count = match built {
        Ok(c) => c,
        Err(e) => { let _ = fs::remove_file(&tmp); return Err(e); }
    };
    if count == 0 {
        let _ = fs::remove_file(&tmp);
        return Err("There is nothing to back up yet: the server has not saved a world.".into());
    }
    fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    Ok(name)
}

/// Puts a backup's files back. The caller has already backed up the current state.
/// Everything is unpacked beside the target first and swapped in afterwards, so a damaged zip
/// or a full disk leaves the current files alone.
pub fn restore(zip_path: &Path, saves: &Path, config: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "That backup file is damaged.".to_string())?;
    let stage = |t: &Path| -> PathBuf { let mut n = t.file_name().unwrap_or_default().to_os_string(); n.push(".restoring"); t.with_file_name(n) };
    let (stage_saves, stage_config) = (stage(saves), stage(config));
    let _ = fs::remove_dir_all(&stage_saves);
    let _ = fs::remove_dir_all(&stage_config);
    let mut got = (false, false);
    let result = (|| -> Result<(), String> {
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|_| "That backup file is damaged.".to_string())?;
            if f.is_dir() { continue; }
            let Some(rel) = f.enclosed_name() else { continue };
            let mut parts = rel.components();
            let Some(root) = parts.next().map(|c| c.as_os_str().to_string_lossy().into_owned()) else { continue };
            let base = match root.as_str() {
                "saves" => { got.0 = true; &stage_saves }
                "config" => { got.1 = true; &stage_config }
                _ => continue,
            };
            let out = base.join(parts.as_path());
            if let Some(p) = out.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
            let mut o = fs::File::create(&out).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut o).map_err(|_| "That backup file is damaged.".to_string())?;
        }
        if !got.0 && !got.1 { return Err("That backup has no files in it.".into()); }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&stage_saves);
        let _ = fs::remove_dir_all(&stage_config);
        return Err(e);
    }
    let jobs: Vec<(&Path, &PathBuf, PathBuf)> = [(got.0, saves, &stage_saves), (got.1, config, &stage_config)]
        .into_iter().filter(|j| j.0).map(|(_, t, s)| {
            let mut n = t.file_name().unwrap_or_default().to_os_string();
            n.push(".old");
            (t, s, t.with_file_name(n))
        }).collect();
    let cleanup = || { for j in &jobs { let _ = fs::remove_dir_all(j.1); } };
    // Phase 1: move what is there aside. A leftover `.old` is a world only when its target is gone.
    let mut moved: Vec<usize> = Vec::new();
    for (i, (target, _, old)) in jobs.iter().enumerate() {
        if old.exists() {
            if target.exists() { let _ = fs::remove_dir_all(old); } else { let _ = fs::rename(old, target); }
        }
        if target.exists() {
            if let Err(e) = fs::rename(target, old) {
                for &m in &moved { let _ = fs::rename(&jobs[m].2, jobs[m].0); }
                cleanup();
                return Err(format!("Could not move the current files aside: {e}. Nothing was changed."));
            }
            moved.push(i);
        }
    }
    // Phase 2: put the restored files in place; on any failure put everything back.
    let mut placed: Vec<usize> = Vec::new();
    for (i, (target, staged, _)) in jobs.iter().enumerate() {
        let r = match target.parent() { Some(p) => fs::create_dir_all(p), None => Ok(()) }.and_then(|_| fs::rename(staged, target));
        if let Err(e) = r {
            for &p in &placed { let _ = fs::rename(jobs[p].0, jobs[p].1); }
            for &m in &moved { let _ = fs::rename(&jobs[m].2, jobs[m].0); }
            cleanup();
            return Err(format!("Could not put the backup in place: {e}. The old files were put back."));
        }
        placed.push(i);
    }
    for (_, _, old) in &jobs { let _ = fs::remove_dir_all(old); }
    Ok(())
}

/// Deletes the oldest backups beyond `keep`. Returns how many were removed.
pub fn prune(dir: &Path, server_id: &str, keep: usize) -> usize {
    let all = list(dir, server_id);
    all.iter().skip(keep).filter(|b| fs::remove_file(dir.join(&b.file)).is_ok()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: u32, m: u32, s: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 1, 2, h, m, s).unwrap()
    }

    #[test]
    fn names_round_trip() {
        assert_eq!(backup_name("island", at(3, 4, 5), None), "island_20260102-030405.zip");
        assert_eq!(backup_name("island", at(3, 4, 5), Some(" Before update! ")), "island_20260102-030405_Before-update.zip");
        assert_eq!(backup_name("island", at(3, 4, 5), Some("???")), "island_20260102-030405.zip");
        let (when, label) = parse_backup_name("island", "island_20260102-030405_Before-update.zip").unwrap();
        assert_eq!((when, label.as_str()), (at(3, 4, 5), "Before-update"));
        assert!(parse_backup_name("island", "other_20260102-030405.zip").is_none());
        assert!(parse_backup_name("island", "island_notadate.zip").is_none());
    }

    #[test]
    fn create_list_restore_prune() {
        let tmp = tempfile::tempdir().unwrap();
        let (saves, config, dest) = (tmp.path().join("saves"), tmp.path().join("cfg"), tmp.path().join("backups"));
        fs::create_dir_all(saves.join("TheIsland")).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::write(saves.join("TheIsland/world.ark"), b"world one").unwrap();
        fs::write(config.join("Game.ini"), b"[x]\n").unwrap();
        assert!(create("s", &tmp.path().join("none"), &tmp.path().join("none2"), &dest, None, at(1, 0, 0)).is_err());
        let a = create("s", &saves, &config, &dest, None, at(1, 0, 0)).unwrap();
        let b = create("s", &saves, &config, &dest, Some("later"), at(2, 0, 0)).unwrap();
        let listed = list(&dest, "s");
        assert_eq!(listed.iter().map(|x| x.file.as_str()).collect::<Vec<_>>(), vec![b.as_str(), a.as_str()]);
        assert_eq!(listed[0].label, "later");
        fs::write(saves.join("TheIsland/world.ark"), b"ruined").unwrap();
        fs::write(saves.join("stray.txt"), b"x").unwrap();
        restore(&dest.join(&a), &saves, &config).unwrap();
        assert_eq!(fs::read(saves.join("TheIsland/world.ark")).unwrap(), b"world one");
        assert!(!saves.join("stray.txt").exists());
        assert_eq!(prune(&dest, "s", 1), 1);
        assert_eq!(list(&dest, "s").len(), 1);
        fs::write(dest.join("s_20260102-050000.zip"), b"not a zip").unwrap();
        assert!(restore(&dest.join("s_20260102-050000.zip"), &saves, &config).unwrap_err().contains("damaged"));
        assert!(saves.join("TheIsland/world.ark").exists());
    }

    #[test]
    fn restore_recovers_leftovers_and_cleans_up() {
        let tmp = tempfile::tempdir().unwrap();
        let (saves, config, dest) = (tmp.path().join("saves"), tmp.path().join("cfg"), tmp.path().join("backups"));
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("w.ark"), b"good").unwrap();
        let z = create("s", &saves, &config, &dest, None, at(1, 0, 0)).unwrap();
        // A crash left the real world in `.old` and nothing at the target.
        fs::remove_dir_all(&saves).unwrap();
        fs::create_dir_all(tmp.path().join("saves.old")).unwrap();
        fs::write(tmp.path().join("saves.old/w.ark"), b"precious").unwrap();
        fs::write(dest.join("bad.zip"), b"junk").unwrap();
        assert!(restore(&dest.join("bad.zip"), &saves, &config).is_err());
        assert!(!tmp.path().join("saves.restoring").exists());
        restore(&dest.join(&z), &saves, &config).unwrap();
        assert_eq!(fs::read(saves.join("w.ark")).unwrap(), b"good");
        for n in ["saves.old", "saves.restoring", "cfg.old", "cfg.restoring"] { assert!(!tmp.path().join(n).exists(), "{n}"); }
    }

    /// Windows refuses to rename a folder while a program holds a file inside it open, which is
    /// exactly how a real swap fails (an editor, an antivirus scan).
    #[cfg(windows)]
    #[test]
    fn a_failed_swap_puts_everything_back() {
        let tmp = tempfile::tempdir().unwrap();
        let (saves, config, dest) = (tmp.path().join("saves"), tmp.path().join("cfg"), tmp.path().join("backups"));
        fs::create_dir_all(&saves).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::write(saves.join("w.ark"), b"backed up").unwrap();
        fs::write(config.join("Game.ini"), b"[x]\n").unwrap();
        let z = create("s", &saves, &config, &dest, None, at(1, 0, 0)).unwrap();
        fs::write(saves.join("w.ark"), b"live world").unwrap();
        // Held open, the config folder cannot be moved aside, after the saves already were.
        use std::os::windows::fs::OpenOptionsExt;
        let _held = fs::OpenOptions::new().read(true).share_mode(1).open(config.join("Game.ini")).unwrap();
        let err = restore(&dest.join(&z), &saves, &config).unwrap_err();
        assert!(err.contains("Nothing was changed"), "{err}");
        assert_eq!(fs::read(saves.join("w.ark")).unwrap(), b"live world");
        assert!(config.join("Game.ini").exists());
        for n in ["saves.old", "saves.restoring", "cfg.restoring"] { assert!(!tmp.path().join(n).exists(), "{n}"); }
    }

    #[test]
    fn an_empty_backup_leaves_no_partial_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("backups");
        assert!(create("s", &tmp.path().join("a"), &tmp.path().join("b"), &dest, None, at(1, 0, 0)).is_err());
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
    }
}
