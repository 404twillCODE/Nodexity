//! The Modrinth API (https://docs.modrinth.com/api/): search, versions, dependencies and installing
//! files into an instance. Requests carry a descriptive User-Agent (see `http`); nothing is scraped.
use crate::{
    hash::Expected,
    http,
    instances::{Content, Instance},
    layout::{safe_relative, Dirs},
};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, sync::atomic::AtomicBool};

type Result<T> = std::result::Result<T, String>;

pub const API: &str = "https://api.modrinth.com/v2";
/// Where a pack or a project file may be downloaded from, as the modpack format allows.
pub const HOSTS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

pub fn host_allowed(url: &str) -> bool {
    url.starts_with("https://") && HOSTS.contains(&http::host_of(url))
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub url: String,
    pub filename: String,
    pub size: u64,
    pub sha1: Option<String>,
    pub sha512: Option<String>,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dep {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    /// `required`, `optional`, `incompatible` or `embedded`.
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionInfo {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<FileInfo>,
    pub dependencies: Vec<Dep>,
    pub published: String,
}

impl VersionInfo {
    pub fn primary_file(&self) -> Option<&FileInfo> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id, "projectId": self.project_id, "name": self.name, "versionNumber": self.version_number,
            "versionType": self.version_type, "gameVersions": self.game_versions, "loaders": self.loaders,
            "published": self.published, "size": self.primary_file().map_or(0, |f| f.size),
            "required": self.dependencies.iter().filter(|d| d.kind == "required").count(),
        })
    }
}

pub fn parse_version(v: &Value) -> Option<VersionInfo> {
    let strings = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect::<Vec<_>>();
    Some(VersionInfo {
        id: v["id"].as_str()?.into(),
        project_id: v["project_id"].as_str()?.into(),
        name: v["name"].as_str().unwrap_or("").into(),
        version_number: v["version_number"].as_str().unwrap_or("").into(),
        version_type: v["version_type"].as_str().unwrap_or("release").into(),
        game_versions: strings("game_versions"),
        loaders: strings("loaders"),
        published: v["date_published"].as_str().unwrap_or("").into(),
        files: v["files"].as_array().into_iter().flatten().filter_map(|f| Some(FileInfo {
            url: f["url"].as_str()?.into(),
            filename: f["filename"].as_str()?.into(),
            size: f["size"].as_u64().unwrap_or(0),
            sha1: f["hashes"]["sha1"].as_str().map(String::from),
            sha512: f["hashes"]["sha512"].as_str().map(String::from),
            primary: f["primary"].as_bool().unwrap_or(false),
        })).collect(),
        dependencies: v["dependencies"].as_array().into_iter().flatten().map(|d| Dep {
            project_id: d["project_id"].as_str().map(String::from),
            version_id: d["version_id"].as_str().map(String::from),
            kind: d["dependency_type"].as_str().unwrap_or("optional").into(),
        }).collect(),
    })
}

/// Loaders whose mods run on this instance (Quilt runs Fabric mods).
pub fn loaders_for(loader: &str) -> Vec<&'static str> {
    match loader {
        "fabric" => vec!["fabric"],
        "quilt" => vec!["quilt", "fabric"],
        "forge" => vec!["forge"],
        "neoforge" => vec!["neoforge"],
        _ => vec![],
    }
}

pub fn folder_for(kind: &str) -> Result<&'static str> {
    match kind {
        "mod" => Ok("mods"),
        "resourcepack" => Ok("resourcepacks"),
        "shader" => Ok("shaderpacks"),
        _ => Err(format!("Cannot install a {kind} into an instance")),
    }
}

/// Each chosen category narrows the results (every one must match).
fn facets_with(project_type: &str, mc: Option<&str>, loader: Option<&str>, categories: &[String]) -> Value {
    let mut f = vec![json!([format!("project_type:{project_type}")])];
    if let Some(mc) = mc.filter(|m| !m.is_empty()) {
        f.push(json!([format!("versions:{mc}")]));
    }
    // Loaders only apply to mods and modpacks.
    if let Some(l) = loader.filter(|l| !l.is_empty() && *l != "vanilla" && matches!(project_type, "mod" | "modpack")) {
        f.push(Value::Array(loaders_for(l).iter().map(|n| json!(format!("categories:{n}"))).collect()));
    }
    for c in categories.iter().filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')) {
        f.push(json!([format!("categories:{c}")]));
    }
    Value::Array(f)
}

pub fn search_url(query: &str, project_type: &str, mc: Option<&str>, loader: Option<&str>, index: &str, offset: u32, limit: u32) -> String {
    search_url_with(query, project_type, mc, loader, &[], index, offset, limit)
}

#[allow(clippy::too_many_arguments)]
pub fn search_url_with(query: &str, project_type: &str, mc: Option<&str>, loader: Option<&str>, categories: &[String], index: &str, offset: u32, limit: u32) -> String {
    let index = if ["relevance", "downloads", "follows", "newest", "updated"].contains(&index) { index } else { "relevance" };
    format!(
        "{API}/search?query={}&facets={}&index={index}&offset={offset}&limit={}",
        http::encode(query), http::encode(&facets_with(project_type, mc, loader, categories).to_string()), limit.clamp(1, 50)
    )
}

/// What the screens show for one search result.
pub fn simplify_hit(h: &Value) -> Value {
    json!({
        "id": h["project_id"], "slug": h["slug"], "title": h["title"], "author": h["author"],
        "description": h["description"], "icon": h["icon_url"], "downloads": h["downloads"],
        "follows": h["follows"], "categories": h["display_categories"], "type": h["project_type"],
        "updated": h["date_modified"],
    })
}

pub fn search(query: &str, project_type: &str, mc: Option<&str>, loader: Option<&str>, index: &str, offset: u32) -> Result<Value> {
    search_with(query, project_type, mc, loader, &[], index, offset)
}

pub fn search_with(query: &str, project_type: &str, mc: Option<&str>, loader: Option<&str>, categories: &[String], index: &str, offset: u32) -> Result<Value> {
    let reply = http::get_json(&search_url_with(query, project_type, mc, loader, categories, index, offset, 24))?;
    Ok(json!({
        "hits": reply["hits"].as_array().into_iter().flatten().map(simplify_hit).collect::<Vec<_>>(),
        "total": reply["total_hits"], "offset": offset,
    }))
}

/// The categories Modrinth offers for one kind of project, for the filter chips.
pub fn categories(project_type: &str) -> Result<Vec<Value>> {
    let all = http::get_json(&format!("{API}/tag/category"))?;
    Ok(all.as_array().into_iter().flatten()
        .filter(|c| c["project_type"] == project_type)
        .map(|c| json!({ "name": c["name"], "group": c["header"] }))
        .collect())
}

/// Asks Modrinth which versions the given file hashes belong to (hash -> version).
pub fn identify(hashes: &[String], algorithm: &str) -> Result<std::collections::HashMap<String, Value>> {
    if hashes.is_empty() {
        return Ok(Default::default());
    }
    let (status, reply) = http::post_json(&format!("{API}/version_files"), &json!({ "hashes": hashes, "algorithm": algorithm }))?;
    if status != 200 {
        return Err(format!("Modrinth could not look the files up (status {status})"));
    }
    Ok(reply.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default())
}

/// Project titles for a list of project ids.
pub fn project_titles(ids: &[String]) -> Result<std::collections::HashMap<String, String>> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let list = http::get_json(&format!("{API}/projects?ids={}", http::encode(&json!(ids).to_string())))?;
    Ok(list.as_array().into_iter().flatten()
        .filter_map(|p| Some((p["id"].as_str()?.to_string(), p["title"].as_str()?.to_string())))
        .collect())
}

pub fn project(id: &str) -> Result<Value> {
    let p = http::get_json(&format!("{API}/project/{}", http::encode(id)))?;
    Ok(json!({
        "id": p["id"], "slug": p["slug"], "title": p["title"], "description": p["description"],
        "body": p["body"], "icon": p["icon_url"], "downloads": p["downloads"], "followers": p["followers"],
        "type": p["project_type"], "categories": p["categories"], "gameVersions": p["game_versions"],
        "loaders": p["loaders"], "license": p["license"]["name"], "source": p["source_url"],
        "page": format!("https://modrinth.com/{}/{}", p["project_type"].as_str().unwrap_or("mod"), p["slug"].as_str().unwrap_or("")),
    }))
}

pub fn versions_url(project: &str, loaders: &[&str], mc: Option<&str>) -> String {
    let mut url = format!("{API}/project/{}/version", http::encode(project));
    let mut query = Vec::new();
    if !loaders.is_empty() {
        query.push(format!("loaders={}", http::encode(&json!(loaders).to_string())));
    }
    if let Some(mc) = mc.filter(|m| !m.is_empty()) {
        query.push(format!("game_versions={}", http::encode(&json!([mc]).to_string())));
    }
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    url
}

pub fn project_versions(project: &str, loaders: &[&str], mc: Option<&str>) -> Result<Vec<VersionInfo>> {
    let list = http::get_json(&versions_url(project, loaders, mc))?;
    Ok(list.as_array().into_iter().flatten().filter_map(parse_version).collect())
}

pub fn version(id: &str) -> Result<VersionInfo> {
    let v = http::get_json(&format!("{API}/version/{}", http::encode(id)))?;
    parse_version(&v).ok_or_else(|| "Modrinth sent a version in a shape that was not understood".into())
}

/// What installing one version would add.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The chosen version first, then what it needs.
    pub install: Vec<VersionInfo>,
    pub already_have: Vec<String>,
}

/// Works out the required dependencies, once each, skipping projects already installed.
/// `fetch` finds the version for a dependency: the exact one when it names a version, else the newest
/// that fits the instance. A required dependency that cannot be found, or an incompatible project
/// that is present, is an error, never skipped silently.
pub fn resolve(root: VersionInfo, installed_projects: &HashSet<String>, fetch: &mut dyn FnMut(&Dep) -> Result<Option<VersionInfo>>) -> Result<Plan> {
    let mut seen: HashSet<String> = installed_projects.clone();
    seen.insert(root.project_id.clone());
    let mut plan = Plan { install: vec![], already_have: vec![] };
    let mut incompatible: Vec<(String, String)> = Vec::new();
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(current) = queue.pop_front() {
        for dep in &current.dependencies {
            match dep.kind.as_str() {
                "required" => {
                    let pid = dep.project_id.clone();
                    if let Some(pid) = &pid {
                        if installed_projects.contains(pid) {
                            if !plan.already_have.contains(pid) {
                                plan.already_have.push(pid.clone());
                            }
                            continue;
                        }
                        if seen.contains(pid) {
                            continue;
                        }
                    }
                    let found = fetch(dep)?.ok_or_else(|| format!(
                        "{} needs {}, which has no version for this game and loader",
                        current.name, pid.clone().or(dep.version_id.clone()).unwrap_or_else(|| "another project".into())
                    ))?;
                    if !seen.insert(found.project_id.clone()) {
                        continue;
                    }
                    queue.push_back(found);
                }
                "incompatible" => {
                    if let Some(pid) = &dep.project_id {
                        incompatible.push((current.project_id.clone(), pid.clone()));
                    }
                }
                _ => {}
            }
        }
        plan.install.push(current);
    }
    for (by, other) in incompatible {
        if seen.contains(&other) {
            let name = |id: &str| plan.install.iter().find(|v| v.project_id == id).map_or(id.to_string(), |v| v.name.clone());
            return Err(format!("{} does not work together with {}, which is already there", name(&by), name(&other)));
        }
    }
    Ok(plan)
}

/// Fetches the plan's pieces for an instance, using the network.
pub fn plan_for_instance(root: VersionInfo, instance: &Instance) -> Result<Plan> {
    let installed: HashSet<String> = instance.content.iter().filter_map(|c| c.project_id.clone()).collect();
    let loaders = loaders_for(&instance.loader);
    let mc = instance.mc_version.clone();
    resolve(root, &installed, &mut |dep| {
        if let Some(vid) = &dep.version_id {
            return version(vid).map(Some);
        }
        let Some(pid) = &dep.project_id else { return Ok(None) };
        Ok(project_versions(pid, &loaders, Some(&mc))?.into_iter().next())
    })
}

/// A file name from the web that is safe as one name in a folder.
pub fn safe_filename(name: &str) -> Result<String> {
    if name.contains(['/', '\\', ':', '\0']) || name.starts_with('.') || name.is_empty() || name.len() > 200 {
        return Err(format!("Refusing an unusual file name: {name}"));
    }
    Ok(name.to_string())
}

/// Downloads one version's file into the instance and returns the record to remember it by.
pub fn install_file(dirs: &Dirs, instance: &Instance, v: &VersionInfo, kind: &str, title: &str, dependency: bool, stop: &AtomicBool) -> Result<Content> {
    let file = v.primary_file().ok_or("That version has no file")?;
    if !host_allowed(&file.url) {
        return Err(format!("Refusing to download from {}", http::host_of(&file.url)));
    }
    let name = safe_filename(&file.filename)?;
    let folder = dirs.game_dir(&instance.id).join(folder_for(kind)?);
    let expected = file.sha512.clone().map(Expected::sha512).or_else(|| file.sha1.clone().map(Expected::sha1))
        .ok_or("Modrinth gave no checksum for that file, so it was not installed")?;
    http::download(&file.url, &folder.join(&name), Some(&expected), stop, &|_| {})?;
    Ok(Content {
        kind: kind.into(),
        project_id: Some(v.project_id.clone()),
        version_id: Some(v.id.clone()),
        version_number: v.version_number.clone(),
        file: name,
        title: title.into(),
        sha512: file.sha512.clone(),
        dependency,
    })
}

/// Removes one remembered file (and the file itself).
pub fn remove_file(dirs: &Dirs, instance: &Instance, c: &Content) -> Result<()> {
    let folder = dirs.game_dir(&instance.id).join(folder_for(&c.kind)?);
    let relative = safe_relative(&c.file).ok_or("Unusual file name")?;
    match fs::remove_file(folder.join(relative)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Could not remove {}: {e}", c.file)),
    }
}

/// Switches a file off or on by adding or taking away `.disabled`. Returns the new name.
pub fn set_enabled(dirs: &Dirs, instance: &Instance, c: &Content, on: bool) -> Result<String> {
    let folder = dirs.game_dir(&instance.id).join(folder_for(&c.kind)?);
    let is_off = c.file.ends_with(".disabled");
    if is_off == !on {
        return Ok(c.file.clone());
    }
    let new = if on { c.file.trim_end_matches(".disabled").to_string() } else { format!("{}.disabled", c.file) };
    let from = folder.join(safe_relative(&c.file).ok_or("Unusual file name")?);
    let to = folder.join(safe_relative(&new).ok_or("Unusual file name")?);
    if to.exists() {
        return Err(format!("There is already a file called {new}. Remove one of them first."));
    }
    fs::rename(from, to).map_err(|e| format!("Could not switch {}: {e}", c.file))?;
    Ok(new)
}

/// Asks Modrinth, by file hash, whether newer versions exist for what an instance has.
/// Returns `(content file, newer version)` for each that can be updated.
pub fn check_updates(instance: &Instance) -> Result<Vec<(String, VersionInfo)>> {
    let live = |c: &&Content| c.sha512.is_some() && c.version_id.is_some() && !c.file.ends_with(".disabled");
    let mut out = Vec::new();
    // Mods are matched to the instance's loader; resource packs and shaders have their own loader names.
    for mods in [true, false] {
        let tracked: Vec<&Content> = instance.content.iter().filter(live).filter(|c| (c.kind == "mod") == mods).collect();
        if tracked.is_empty() {
            continue;
        }
        let hashes: Vec<&str> = tracked.iter().filter_map(|c| c.sha512.as_deref()).collect();
        let mut body = json!({ "hashes": hashes, "algorithm": "sha512", "game_versions": [instance.mc_version] });
        if mods {
            body["loaders"] = json!(loaders_for(&instance.loader));
        }
        let (status, reply) = http::post_json(&format!("{API}/version_files/update"), &body)?;
        if status != 200 {
            return Err(format!("Modrinth could not check for updates (status {status})"));
        }
        out.extend(updates_from_reply(&tracked, &reply));
    }
    Ok(out)
}

pub fn updates_from_reply(tracked: &[&Content], reply: &Value) -> Vec<(String, VersionInfo)> {
    tracked.iter().filter_map(|c| {
        let newest = parse_version(&reply[c.sha512.as_deref()?])?;
        (Some(&newest.id) != c.version_id.as_ref() && newest.version_type != "alpha").then(|| (c.file.clone(), newest))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn v(id: &str, project: &str, deps: Vec<(&str, &str)>) -> VersionInfo {
        VersionInfo {
            id: id.into(), project_id: project.into(), name: project.to_uppercase(), version_number: "1".into(),
            version_type: "release".into(), game_versions: vec!["1.20.1".into()], loaders: vec!["fabric".into()],
            files: vec![FileInfo { url: format!("https://cdn.modrinth.com/data/{project}/{id}.jar"), filename: format!("{project}.jar"), size: 1, sha1: None, sha512: Some("ab".into()), primary: true }],
            dependencies: deps.into_iter().map(|(p, k)| Dep { project_id: Some(p.into()), version_id: None, kind: k.into() }).collect(),
            published: String::new(),
        }
    }

    fn world() -> HashMap<String, VersionInfo> {
        [v("b1", "B", vec![("C", "required")]), v("c1", "C", vec![("A", "required")]), v("d1", "D", vec![])]
            .into_iter().map(|x| (x.project_id.clone(), x)).collect()
    }

    fn fetcher(w: &HashMap<String, VersionInfo>) -> impl FnMut(&Dep) -> Result<Option<VersionInfo>> + '_ {
        move |d| Ok(d.project_id.as_ref().and_then(|p| w.get(p).cloned()))
    }

    #[test]
    fn resolves_required_dependencies_once_and_skips_cycles_and_what_is_installed() {
        // A needs B and (optionally) D; B needs C; C needs A again (a cycle).
        let a = v("a1", "A", vec![("B", "required"), ("D", "optional"), ("E", "embedded")]);
        let w = world();
        let plan = resolve(a.clone(), &HashSet::new(), &mut fetcher(&w)).unwrap();
        let order: Vec<&str> = plan.install.iter().map(|x| x.project_id.as_str()).collect();
        assert_eq!(order, ["A", "B", "C"]);
        let have: HashSet<String> = ["C".to_string()].into();
        let plan = resolve(a, &have, &mut fetcher(&w)).unwrap();
        assert_eq!(plan.install.iter().map(|x| x.project_id.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(plan.already_have, ["C"]);
    }

    #[test]
    fn a_missing_requirement_is_an_error_not_a_silent_skip() {
        let a = v("a1", "A", vec![("MISSING", "required")]);
        let err = resolve(a, &HashSet::new(), &mut fetcher(&world())).unwrap_err();
        assert!(err.contains("MISSING") && err.contains("A needs"), "{err}");
    }

    #[test]
    fn incompatible_projects_are_caught() {
        let a = v("a1", "A", vec![("B", "required"), ("D", "incompatible")]);
        let mut w = world();
        w.get_mut("B").unwrap().dependencies = vec![];
        assert!(resolve(a.clone(), &HashSet::new(), &mut fetcher(&w)).is_ok());
        let have: HashSet<String> = ["D".to_string()].into();
        let err = resolve(a, &have, &mut fetcher(&w)).unwrap_err();
        assert!(err.contains("does not work together"), "{err}");
    }

    #[test]
    fn reads_a_version_reply() {
        let parsed = parse_version(&json!({
            "id": "v1", "project_id": "p1", "name": "Cool 1.0", "version_number": "1.0", "version_type": "beta",
            "game_versions": ["1.20.1"], "loaders": ["fabric", "quilt"], "date_published": "2024-01-01",
            "files": [{ "url": "https://cdn.modrinth.com/a.jar", "filename": "a.jar", "size": 3, "primary": false, "hashes": { "sha1": "x", "sha512": "y" } },
                      { "url": "https://cdn.modrinth.com/b.jar", "filename": "b.jar", "size": 4, "primary": true, "hashes": { "sha512": "z" } }],
            "dependencies": [{ "project_id": "p2", "version_id": null, "dependency_type": "required" }]
        })).unwrap();
        assert_eq!(parsed.primary_file().unwrap().filename, "b.jar");
        assert_eq!(parsed.dependencies[0].kind, "required");
        assert!(parse_version(&json!({ "name": "no id" })).is_none());
    }

    #[test]
    fn urls_and_facets() {
        let url = search_url("sodium", "mod", Some("1.20.1"), Some("quilt"), "downloads", 24, 100);
        assert!(url.starts_with("https://api.modrinth.com/v2/search?query=sodium&facets="));
        assert!(url.contains("limit=50") && url.contains("index=downloads") && url.contains("offset=24"));
        let decoded = url.replace("%22", "\"").replace("%3A", ":").replace("%5B", "[").replace("%5D", "]").replace("%2C", ",");
        assert!(decoded.contains("categories:quilt\",\"categories:fabric"), "{decoded}");
        assert!(decoded.contains("versions:1.20.1") && decoded.contains("project_type:mod"));
        let shader = search_url("x", "shader", None, Some("fabric"), "bogus", 0, 5);
        assert!(!shader.contains("categories") && shader.contains("index=relevance"));
        assert!(versions_url("AANobbMI", &["fabric"], Some("1.20.1")).contains("loaders=%5B%22fabric%22%5D&game_versions=%5B%221.20.1%22%5D"));
    }

    #[test]
    fn only_allowed_hosts_and_names() {
        assert!(host_allowed("https://cdn.modrinth.com/data/a/b.jar"));
        assert!(host_allowed("https://github.com/x/y/releases/a.jar"));
        assert!(!host_allowed("https://cdn.modrinth.com.evil.test/a.jar"));
        assert!(!host_allowed("http://cdn.modrinth.com/a.jar"));
        assert!(!host_allowed("https://evil.test/cdn.modrinth.com"));
        assert!(safe_filename("sodium-0.5.jar").is_ok());
        for bad in ["../a.jar", "a/b.jar", ".hidden", "C:x.jar", ""] {
            assert!(safe_filename(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn update_replies_name_only_what_changed() {
        let mine = Content { project_id: Some("p".into()), version_id: Some("old".into()), sha512: Some("h1".into()), file: "a.jar".into(), kind: "mod".into(), ..Default::default() };
        let same = Content { project_id: Some("q".into()), version_id: Some("same".into()), sha512: Some("h2".into()), file: "b.jar".into(), kind: "mod".into(), ..Default::default() };
        let reply = json!({
            "h1": { "id": "new", "project_id": "p", "version_type": "release", "files": [] },
            "h2": { "id": "same", "project_id": "q", "version_type": "release", "files": [] }
        });
        let found = updates_from_reply(&[&mine, &same], &reply);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0.as_str(), found[0].1.id.as_str()), ("a.jar", "new"));
    }

    #[test]
    fn chosen_categories_narrow_the_search_and_bad_ones_are_dropped() {
        let url = search_url_with("x", "mod", None, None, &["optimization".to_string(), "bad\"],[".to_string(), "".to_string()], "relevance", 0, 10);
        let decoded = url.replace("%22", "\"").replace("%5B", "[").replace("%5D", "]").replace("%3A", ":").replace("%2C", ",");
        assert!(decoded.contains("categories:optimization"), "{decoded}");
        assert!(!decoded.contains("bad"), "{decoded}");
    }
}
