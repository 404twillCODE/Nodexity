//! The launcher itself: owns the data folder, signed-in accounts, running games and background jobs.
//! The app creates one [`Launcher`] and forwards commands to [`Launcher::call`] (see `commands`).
use crate::{
    args::{self, LaunchContext},
    auth::{self, Session},
    hash::Expected,
    http,
    install::{self, fetch_all},
    instances::{self, Instance},
    layout::Dirs,
    loaders,
    manifest::{self, Env, Manifest},
    mrpack, vault,
};
use nodexity_core::{config::Store, java, javaget};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, String>;
/// `emit("launcher-event", payload)`: the app turns this into an event the screens listen to.
pub type Emit = Arc<dyn Fn(&str, Value) + Send + Sync>;

pub const EVENT: &str = "launcher-event";
const LOG_LINES: usize = 3000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccount {
    pub uuid: String,
    pub name: String,
    /// The Microsoft refresh token. Only ever written encrypted.
    pub refresh: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountFile {
    pub accounts: Vec<StoredAccount>,
    pub selected: Option<String>,
}

struct Running {
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    sessions: Mutex<HashMap<String, Session>>,
    running: Mutex<HashMap<String, Running>>,
    /// Instances being installed or launched, with the flag that cancels them.
    busy: Mutex<HashMap<String, Arc<AtomicBool>>>,
    logs: Mutex<HashMap<String, VecDeque<String>>>,
    login_stop: Mutex<Option<Arc<AtomicBool>>>,
    accounts_lock: Mutex<()>,
    manifest: Mutex<Option<(Instant, Manifest)>>,
}

pub struct Inner {
    pub dirs: Dirs,
    pub store: Arc<Store>,
    emit: Emit,
    state: State,
}

#[derive(Clone)]
pub struct Launcher {
    pub(crate) inner: Arc<Inner>,
}

impl Launcher {
    /// `data_dir` is Nodexity's data folder (the launcher uses `<data_dir>/launcher`).
    pub fn new(data_dir: impl Into<PathBuf>, emit: Emit) -> Self {
        let store = Arc::new(Store::new(data_dir));
        Self { inner: Arc::new(Inner { dirs: Dirs::new(&store.dir), store, emit, state: State::default() }) }
    }

    pub fn dirs(&self) -> &Dirs {
        &self.inner.dirs
    }

    pub fn emit(&self, payload: Value) {
        (self.inner.emit)(EVENT, payload);
    }

    fn state_event(&self, id: &str, state: &str, message: &str) {
        self.emit(json!({ "kind": "state", "id": id, "state": state, "message": message }));
    }

    // ---- settings --------------------------------------------------------------------------

    pub fn settings(&self) -> Value {
        fs::read_to_string(self.dirs().settings_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))
    }

    pub fn set_settings(&self, changes: &Value) -> Result<()> {
        let mut s = self.settings();
        if let Some(v) = changes.get("azureClientId").and_then(Value::as_str) {
            if !v.trim().is_empty() && !is_guid(v.trim()) {
                return Err("That does not look like an Application (client) id. It is 36 characters, like 00000000-0000-0000-0000-000000000000.".into());
            }
        }
        for key in ["azureClientId", "defaultRamMb", "javaPath"] {
            if let Some(v) = changes.get(key) {
                s[key] = v.clone();
            }
        }
        fs::create_dir_all(&self.dirs().root).map_err(|e| e.to_string())?;
        fs::write(self.dirs().settings_file(), serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    /// The Azure application id: the environment first, then the settings.
    pub fn client_id(&self) -> String {
        std::env::var("NODEXITY_AZURE_CLIENT_ID").ok().filter(|v| !v.trim().is_empty())
            .or_else(|| self.settings()["azureClientId"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
            .unwrap_or_default()
    }

    // ---- accounts --------------------------------------------------------------------------

    pub fn load_accounts(&self) -> Result<AccountFile> {
        match vault::load(&self.dirs().accounts_file(), &self.inner.store.dir)? {
            Some((bytes, _)) => serde_json::from_slice(&bytes).map_err(|_| "The accounts file is damaged".to_string()),
            None => Ok(AccountFile::default()),
        }
    }

    pub fn save_accounts(&self, file: &AccountFile) -> Result<vault::KeyKind> {
        let prefer = vault::load(&self.dirs().accounts_file(), &self.inner.store.dir).ok().flatten().map(|(_, k)| k);
        vault::store(&self.dirs().accounts_file(), &self.inner.store.dir, &serde_json::to_vec(file).map_err(|e| e.to_string())?, prefer)
    }

    pub fn storage_kind(&self) -> Option<vault::KeyKind> {
        std::fs::read_to_string(self.dirs().accounts_file()).ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| serde_json::from_value(v["kind"].clone()).ok())
    }

    /// A session with a fresh Minecraft token for this account, signing in again from the saved
    /// refresh token when needed. Never returns a session for an account that does not own the game.
    pub fn session_for(&self, uuid: &str) -> Result<Session> {
        if let Some(s) = self.inner.state.sessions.lock().ok().and_then(|m| m.get(uuid).cloned()).filter(Session::is_fresh) {
            return Ok(s);
        }
        let _guard = self.inner.state.accounts_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = self.load_accounts()?;
        let account = file.accounts.iter().find(|a| a.uuid == uuid).cloned().ok_or("That account is no longer signed in")?;
        let client = self.client_id();
        if client.is_empty() {
            return Err(auth::NO_CLIENT_ID.into());
        }
        let (ms_access, new_refresh) = auth::refresh(&client, &account.refresh)?;
        let session = auth::session_from_microsoft(&ms_access)?;
        if let Some(a) = file.accounts.iter_mut().find(|a| a.uuid == uuid) {
            a.refresh = new_refresh;
            a.name = session.profile.name.clone();
        }
        self.save_accounts(&file)?;
        if let Ok(mut m) = self.inner.state.sessions.lock() {
            m.insert(uuid.to_string(), session.clone());
        }
        Ok(session)
    }

    /// Starts the device-code sign-in. Returns what to show; the rest happens on a thread and is
    /// reported with `login` events.
    pub fn login_start(&self) -> Result<Value> {
        let client = self.client_id();
        let code = auth::device_code_start(&client)?;
        let stop = Arc::new(AtomicBool::new(false));
        if let Some(old) = self.inner.state.login_stop.lock().ok().and_then(|mut s| s.replace(stop.clone())) {
            old.store(true, Ordering::Relaxed);
        }
        let me = self.clone();
        let shown = json!({ "userCode": code.user_code, "uri": code.verification_uri, "expiresIn": code.expires_in });
        std::thread::spawn(move || {
            let result = auth::device_code_wait(&client, &code, &stop).and_then(|(ms_access, refresh)| {
                let session = auth::session_from_microsoft(&ms_access)?;
                let _guard = me.inner.state.accounts_lock.lock().unwrap_or_else(|e| e.into_inner());
                let mut file = me.load_accounts().unwrap_or_default();
                file.accounts.retain(|a| a.uuid != session.profile.uuid);
                file.accounts.push(StoredAccount { uuid: session.profile.uuid.clone(), name: session.profile.name.clone(), refresh });
                file.selected = Some(session.profile.uuid.clone());
                me.save_accounts(&file)?;
                let name = session.profile.name.clone();
                if let Ok(mut m) = me.inner.state.sessions.lock() {
                    m.insert(session.profile.uuid.clone(), session);
                }
                Ok(name)
            });
            match result {
                Ok(name) => me.emit(json!({ "kind": "login", "state": "done", "name": name })),
                Err(e) if e == http::STOPPED => me.emit(json!({ "kind": "login", "state": "cancelled" })),
                Err(e) => me.emit(json!({ "kind": "login", "state": "error", "message": e })),
            }
        });
        Ok(shown)
    }

    pub fn login_cancel(&self) {
        if let Some(stop) = self.inner.state.login_stop.lock().ok().and_then(|mut s| s.take()) {
            stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn accounts_json(&self) -> Result<Value> {
        let file = self.load_accounts()?;
        Ok(json!({
            "accounts": file.accounts.iter().map(|a| json!({ "uuid": a.uuid, "name": a.name, "selected": file.selected.as_deref() == Some(a.uuid.as_str()) })).collect::<Vec<_>>(),
            "clientIdSet": !self.client_id().is_empty(),
            "storage": self.storage_kind(),
        }))
    }

    pub fn select_account(&self, uuid: &str) -> Result<()> {
        let _g = self.inner.state.accounts_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = self.load_accounts()?;
        if !file.accounts.iter().any(|a| a.uuid == uuid) {
            return Err("That account is not signed in".into());
        }
        file.selected = Some(uuid.into());
        self.save_accounts(&file).map(|_| ())
    }

    pub fn logout(&self, uuid: &str) -> Result<()> {
        let _g = self.inner.state.accounts_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = self.load_accounts()?;
        file.accounts.retain(|a| a.uuid != uuid);
        if file.selected.as_deref() == Some(uuid) {
            file.selected = file.accounts.first().map(|a| a.uuid.clone());
        }
        if let Ok(mut m) = self.inner.state.sessions.lock() {
            m.remove(uuid);
        }
        self.save_accounts(&file).map(|_| ())
    }

    // ---- Mojang versions -------------------------------------------------------------------

    /// The version list, kept for an hour; an old copy on disk is used when the network is down.
    pub fn manifest(&self) -> Result<Manifest> {
        if let Some((at, m)) = self.inner.state.manifest.lock().ok().and_then(|g| g.clone()) {
            if at.elapsed() < Duration::from_secs(3600) {
                return Ok(m);
            }
        }
        let cache = self.dirs().cache().join("version_manifest.json");
        let fetched = http::get_json(manifest::MANIFEST_URL).and_then(|v| {
            let _ = fs::create_dir_all(self.dirs().cache());
            let _ = fs::write(&cache, v.to_string());
            manifest::parse_manifest(&v)
        });
        let m = match fetched {
            Ok(m) => m,
            Err(e) => fs::read_to_string(&cache).ok().and_then(|t| serde_json::from_str(&t).ok()).and_then(|v| manifest::parse_manifest(&v).ok()).ok_or(e)?,
        };
        if let Ok(mut g) = self.inner.state.manifest.lock() {
            *g = Some((Instant::now(), m.clone()));
        }
        Ok(m)
    }

    // ---- jobs ------------------------------------------------------------------------------

    fn claim(&self, id: &str) -> Result<Arc<AtomicBool>> {
        let mut busy = self.inner.state.busy.lock().map_err(|_| "Busy")?;
        if busy.contains_key(id) || self.inner.state.running.lock().is_ok_and(|r| r.contains_key(id)) {
            return Err("That instance is busy. Wait for it to finish or stop it.".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        busy.insert(id.into(), stop.clone());
        Ok(stop)
    }

    fn release(&self, id: &str) {
        if let Ok(mut b) = self.inner.state.busy.lock() {
            b.remove(id);
        }
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.inner.state.running.lock().is_ok_and(|r| r.contains_key(id))
    }

    pub fn is_busy(&self, id: &str) -> bool {
        self.inner.state.busy.lock().is_ok_and(|b| b.contains_key(id))
    }

    pub fn running_ids(&self) -> Vec<String> {
        self.inner.state.running.lock().map(|r| r.keys().cloned().collect()).unwrap_or_default()
    }

    pub fn busy_ids(&self) -> Vec<String> {
        self.inner.state.busy.lock().map(|r| r.keys().cloned().collect()).unwrap_or_default()
    }

    /// Cancels an install or stops a running game.
    pub fn stop(&self, id: &str) {
        if let Some(flag) = self.inner.state.busy.lock().ok().and_then(|b| b.get(id).cloned()) {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(flag) = self.inner.state.running.lock().ok().and_then(|r| r.get(id).map(|r| r.stop.clone())) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn log_lines(&self, id: &str) -> Vec<String> {
        self.inner.state.logs.lock().ok().and_then(|l| l.get(id).map(|d| d.iter().cloned().collect())).unwrap_or_default()
    }

    fn log(&self, id: &str, line: &str) {
        if let Ok(mut logs) = self.inner.state.logs.lock() {
            let d = logs.entry(id.to_string()).or_default();
            d.push_back(line.to_string());
            while d.len() > LOG_LINES {
                d.pop_front();
            }
        }
        self.emit(json!({ "kind": "log", "id": id, "line": line }));
    }

    fn progress(&self, id: &str, stage: &str) -> impl Fn(u64, u64) + Sync {
        let me = self.clone();
        let (id, stage) = (id.to_string(), stage.to_string());
        let last = AtomicU64::new(0);
        let start = Instant::now();
        move |done, total| {
            let now = start.elapsed().as_millis() as u64;
            // At most ten updates a second, and always the last.
            if now.saturating_sub(last.load(Ordering::Relaxed)) < 100 && done < total {
                return;
            }
            last.store(now, Ordering::Relaxed);
            me.emit(json!({ "kind": "progress", "id": id, "stage": stage, "done": done, "total": total }));
        }
    }

    // ---- Java ------------------------------------------------------------------------------

    /// The Java to run with: the instance's own choice, else the oldest installed one that is new
    /// enough, else one downloaded for Nodexity (the same way the server manager does).
    pub fn java_for(&self, instance: &Instance, major: u32, stop: &AtomicBool, id: &str) -> Result<String> {
        let store = &self.inner.store;
        let chosen = instance.java_path.clone().or_else(|| self.settings()["javaPath"].as_str().filter(|s| !s.is_empty()).map(String::from));
        if let Some(path) = chosen {
            if !std::path::Path::new(&path).is_file() {
                return Err(format!("The Java you chose ({path}) was not found"));
            }
            return Ok(path);
        }
        let find = || {
            let runtimes = java::installed(store);
            java::choose(&runtimes, major, None).map(|r| r.path.clone())
        };
        if let Some(path) = find() {
            return Ok(path);
        }
        let wanted = javaget::MAJORS.iter().copied().find(|m| *m >= major).ok_or_else(|| format!("No Java {major} is available to download"))?;
        self.state_event(id, "installing", &format!("Getting Java {wanted}"));
        let offer = javaget::offer(wanted)?;
        let progress = self.progress(id, &format!("Java {wanted}"));
        let size = offer.size.max(1);
        javaget::install(store, &offer, &|got| progress(got, size), stop)?;
        find().ok_or_else(|| "Java was downloaded but could not be started".into())
    }

    // ---- installing a game -----------------------------------------------------------------

    /// Everything needed to start: the game, its loader, libraries, assets, natives. Safe to run
    /// again: only what is missing or damaged is fetched. `quick` skips re-hashing files whose size is right.
    pub fn prepare(&self, id: &str, stop: &AtomicBool, quick: bool) -> Result<PreparedGame> {
        let dirs = self.dirs();
        let mut inst = instances::get(dirs, id)?;
        let env = Env::current();
        let step = |text: &str| self.state_event(id, "installing", text);

        // 1. The game's own version file.
        if !dirs.version_json(&inst.mc_version).is_file() {
            step("Finding the game");
            let manifest = self.manifest()?;
            let entry = manifest.versions.iter().find(|v| v.id == inst.mc_version)
                .ok_or_else(|| format!("Minecraft {} is not in Mojang's list", inst.mc_version))?;
            install::ensure_version_json(dirs, &entry.id, &entry.url, entry.sha1.as_deref(), stop)?;
        }
        let vanilla = install::load_version(dirs, &inst.mc_version)?;

        // 2. The loader.
        let version_id = match inst.loader.as_str() {
            "vanilla" => inst.mc_version.clone(),
            "fabric" | "quilt" => {
                let lv = match &inst.loader_version {
                    Some(v) => v.clone(),
                    None => loaders::versions(&inst.loader, &inst.mc_version)?.into_iter().next()
                        .ok_or_else(|| format!("{} has no version for Minecraft {}", inst.loader, inst.mc_version))?,
                };
                let expected = format!("{}-loader-{lv}-{}", inst.loader, inst.mc_version);
                step("Getting the mod loader");
                let got = if dirs.version_json(&expected).is_file() { expected } else { loaders::install_profile(dirs, &inst.loader, &inst.mc_version, &lv)? };
                inst.loader_version = Some(lv);
                got
            }
            "forge" | "neoforge" => {
                let lv = match &inst.loader_version {
                    Some(v) => v.clone(),
                    None => loaders::versions(&inst.loader, &inst.mc_version)?.into_iter().next()
                        .ok_or_else(|| format!("{} has no version for Minecraft {}", inst.loader, inst.mc_version))?,
                };
                let found = match loaders::find_installed(dirs, &inst.loader, &lv) {
                    Some(f) => f,
                    None => {
                        step("Installing the mod loader");
                        let java_path = self.java_for(&inst, manifest::java_major(&vanilla).max(17), stop, id)?;
                        let url = loaders::installer_url(&inst.loader, &lv)?;
                        let installer = dirs.cache().join(format!("{}-{}-installer.jar", inst.loader, crate::layout::safe_name(&lv)));
                        http::download(&url, &installer, None, stop, &|_| {})?;
                        // The installer needs the game's own file and libraries to be there.
                        let vanilla_plan = install::plan(&vanilla, dirs, &env, &inst.mc_version);
                        fetch_all(vanilla_plan.items, stop, quick, &self.progress(id, "Game files"))?;
                        match loaders::install_legacy(dirs, &installer)? {
                            Some(done) => {
                                let _ = fs::remove_file(&installer);
                                done
                            }
                            None => {
                                loaders::run_installer(&java_path, &installer, &dirs.mc(), stop, &|l| self.log(id, &format!("[loader] {l}")))?;
                                let _ = fs::remove_file(&installer);
                                loaders::find_installed(dirs, &inst.loader, &lv).ok_or("The loader installer finished but its version was not found")?
                            }
                        }
                    }
                };
                inst.loader_version = Some(lv);
                found
            }
            other => return Err(format!("Unknown mod loader: {other}")),
        };
        let meta = install::load_version(dirs, &version_id)?;

        // 3. Libraries, the game file and logging configuration.
        let plan = install::plan(&meta, dirs, &env, &inst.mc_version);
        step("Downloading the game");
        fetch_all(plan.items.clone(), stop, quick, &self.progress(id, "Game files"))?;

        // 4. Assets.
        let index = meta.asset_index.clone().ok_or("The game has no asset list")?;
        let index_path = dirs.assets().join("indexes").join(format!("{}.json", index.id));
        http::download(&index.url, &index_path, None, stop, &|_| {}).or_else(|e| if index_path.is_file() { Ok(index_path.clone()) } else { Err(e) })?;
        let parsed = install::parse_asset_index(&serde_json::from_str(&fs::read_to_string(&index_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?)?;
        step("Downloading sounds and textures");
        fetch_all(install::asset_items(&parsed, dirs), stop, quick, &self.progress(id, "Sounds and textures"))?;
        let game_dir = dirs.game_dir(id);
        fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;
        let legacy_assets = install::link_legacy_assets(&parsed, dirs, &game_dir)?;

        // 5. Natives.
        install::extract_natives(&plan.natives, &dirs.natives(&version_id))?;

        inst.version_id = Some(version_id.clone());
        instances::update(dirs, id, |i| {
            i.version_id = Some(version_id.clone());
            i.loader_version = inst.loader_version.clone();
        })?;
        Ok(PreparedGame { meta, classpath: plan.classpath, natives_dir: dirs.natives(&version_id), assets_index: index.id, legacy_assets, instance: inst })
    }

    /// Installs in the background. Reports with `state` events ending in `ready` or `error`.
    pub fn install_in_background(&self, id: &str, quick: bool) -> Result<()> {
        let stop = self.claim(id)?;
        let me = self.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            me.state_event(&id, "installing", "Getting ready");
            let result = me.prepare(&id, &stop, quick);
            me.release(&id);
            match result {
                Ok(_) => me.state_event(&id, "ready", ""),
                Err(e) if e == http::STOPPED => me.state_event(&id, "ready", "Cancelled"),
                Err(e) => me.state_event(&id, "error", &e),
            }
            me.emit(json!({ "kind": "instances" }));
        });
        Ok(())
    }

    // ---- playing ---------------------------------------------------------------------------

    /// Prepares and starts the game on a thread. Reports with `state` events: installing,
    /// launching, running, stopped (or error) and `log` events.
    pub fn play(&self, id: &str) -> Result<()> {
        let instance = instances::get(self.dirs(), id)?;
        let account = {
            let file = self.load_accounts()?;
            file.selected.as_ref().and_then(|s| file.accounts.iter().find(|a| &a.uuid == s)).or_else(|| file.accounts.first()).cloned()
                .ok_or("Sign in with your Microsoft account to play")?
        };
        let stop = self.claim(id)?;
        let me = self.clone();
        let id = id.to_string();
        let since = std::time::SystemTime::now();
        std::thread::spawn(move || {
            let result = me.play_inner(&id, &instance, &account.uuid, &stop);
            me.finish_run(&id, &stop, result, since);
        });
        Ok(())
    }

    /// Reports how a run ended: stopped by the user, closed fine, crashed, or failed to start.
    fn finish_run(&self, id: &str, stop: &Arc<AtomicBool>, result: Result<i32>, since: std::time::SystemTime) {
        self.release(id);
        if let Ok(mut r) = self.inner.state.running.lock() {
            r.remove(id);
        }
        match result {
            Ok(code) if code == 0 || stop.load(Ordering::Relaxed) => self.state_event(id, "stopped", ""),
            Ok(code) => {
                let why = crash_summary(&self.dirs().game_dir(id), since);
                let message = match why {
                    Some(why) => format!("Minecraft crashed: {why}. The log shows the details."),
                    None => format!("The game closed with an error (code {code}). The log shows why."),
                };
                self.state_event(id, "crashed", &message);
            }
            Err(e) if e == http::STOPPED => self.state_event(id, "stopped", ""),
            Err(e) => self.state_event(id, "error", &e),
        }
        self.emit(json!({ "kind": "instances" }));
    }

    /// Runs any prepared process the way a game run is supervised: log lines, state events, Stop, and
    /// how it ended. Used by the game launch, and by tests with a stand-in program.
    #[doc(hidden)]
    pub fn supervise_detached(&self, id: &str, cmd: Command) -> Result<()> {
        let stop = self.claim(id)?;
        let me = self.clone();
        let id = id.to_string();
        let since = std::time::SystemTime::now();
        std::thread::spawn(move || {
            let result = me.supervise(&id, cmd, "", &stop);
            me.finish_run(&id, &stop, result, since);
        });
        Ok(())
    }

    fn play_inner(&self, id: &str, instance: &Instance, uuid: &str, stop: &Arc<AtomicBool>) -> Result<i32> {
        let dirs = self.dirs();
        self.state_event(id, "installing", "Checking game files");
        let prepared = self.prepare(id, stop, true)?;
        let major = manifest::java_major(&prepared.meta);
        let java_path = self.java_for(instance, major, stop, id)?;
        self.state_event(id, "launching", "Signing in");
        let session = self.session_for(uuid)?;
        let settings = self.settings();
        let ram = instance.ram_mb.or(settings["defaultRamMb"].as_u64().map(|m| m as u32)).unwrap_or(4096);
        let game_dir = dirs.game_dir(id);
        let ctx = LaunchContext {
            player_name: session.profile.name.clone(),
            uuid: session.profile.uuid.clone(),
            access_token: session.access_token.clone(),
            game_dir: game_dir.clone(),
            assets_root: dirs.assets(),
            assets_index: prepared.assets_index.clone(),
            game_assets: prepared.legacy_assets.clone(),
            natives_dir: prepared.natives_dir.clone(),
            library_dir: dirs.libraries(),
            libraries: prepared.classpath.clone(),
            client_jar: dirs.version_jar(&instance.mc_version),
            version_name: prepared.instance.version_id.clone().unwrap_or_else(|| instance.mc_version.clone()),
            version_type: if prepared.meta.kind == "release" { "release".into() } else { "Nodexity".into() },
            memory_mb: ram,
            extra_jvm: split_args(&instance.jvm_args),
            extra_game: split_args(&instance.game_args),
            resolution: instance.width.zip(instance.height),
            log_config: prepared.meta.logging.as_ref().map(|l| (dirs.assets().join("log_configs").join(&l.id), l.argument.clone())),
            launcher_version: env!("CARGO_PKG_VERSION").into(),
        };
        let argv = args::build(&prepared.meta, &ctx, &Env::current());
        // Not the command line: it holds the access token.
        self.log(id, &format!("Starting Minecraft {} with {}", instance.mc_version, if instance.loader == "vanilla" { "no mod loader".to_string() } else { instance.loader.clone() }));
        self.log(id, &format!("Java: {java_path}, memory: {ram} MB"));
        let mut cmd = Command::new(&java_path);
        cmd.args(&argv).current_dir(&game_dir);
        let token = session.access_token.clone();
        drop(argv);
        self.supervise(id, cmd, &token, stop)
    }

    fn supervise(&self, id: &str, mut cmd: Command, token: &str, stop: &Arc<AtomicBool>) -> Result<i32> {
        let dirs = self.dirs();
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| format!("Could not start Java: {e}"))?;
        if let Ok(mut r) = self.inner.state.running.lock() {
            r.insert(id.to_string(), Running { stop: stop.clone() });
        }
        self.release(id);
        // Another start must wait: `running` now holds it.
        self.state_event(id, "running", "");
        let started = Instant::now();
        let mut readers = Vec::new();
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            let (me, id, token) = (self.clone(), id.to_string(), token.to_string());
            readers.push(std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(std::result::Result::ok) {
                    me.log(&id, &args::redact(&line, &token));
                }
            }));
        }
        let code = loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
            }
            match child.try_wait() {
                Ok(Some(status)) => break status.code().unwrap_or(-1),
                Ok(None) => std::thread::sleep(Duration::from_millis(250)),
                Err(e) => return Err(e.to_string()),
            }
        };
        // After a Stop, a child of the game may still hold the pipes open: do not wait for them.
        if !stop.load(Ordering::Relaxed) {
            for r in readers {
                let _ = r.join();
            }
        }
        let secs = started.elapsed().as_secs();
        let _ = instances::update(dirs, id, |i| {
            i.playtime_secs += secs;
            i.last_played = Some(instances::now());
        });
        Ok(code)
    }

    // ---- modpacks --------------------------------------------------------------------------

    /// Makes an instance from a `.mrpack` and fills it in on a thread.
    pub fn import_modpack(&self, archive: PathBuf, source: Option<(String, String)>) -> Result<Instance> {
        let pack = mrpack::read_pack(&archive)?;
        let dirs = self.dirs();
        let mut inst = instances::create(dirs, &pack.name, &pack.minecraft, &pack.loader, pack.loader_version.as_deref())?;
        if let Some((project, version)) = source {
            inst = instances::update(dirs, &inst.id, |i| {
                i.pack_project = Some(project);
                i.pack_version = Some(version);
                i.clone()
            })?;
        }
        let stop = self.claim(&inst.id)?;
        let me = self.clone();
        let id = inst.id.clone();
        std::thread::spawn(move || {
            let game_dir = me.dirs().game_dir(&id);
            me.state_event(&id, "installing", "Downloading the pack's files");
            let result = mrpack::download_files(&pack, &game_dir, &stop, &me.progress(&id, "Pack files"))
                .and_then(|()| mrpack::extract_overrides(&archive, &game_dir).map(|_| ()))
                .and_then(|()| {
                    // Remember the mods so they can be listed and updated (names are filled in just below).
                    instances::update(me.dirs(), &id, |i| {
                        for f in &pack.files {
                            let (kind, rest) = f.path.split_once('/').unwrap_or(("", &f.path));
                            let kind = match kind { "mods" => "mod", "resourcepacks" => "resourcepack", "shaderpacks" => "shader", _ => continue };
                            i.content.push(instances::Content { kind: kind.into(), file: rest.into(), title: rest.trim_end_matches(".jar").into(), dependency: false, sha512: f.sha512.clone(), ..Default::default() });
                        }
                    })
                })
                .and_then(|()| me.prepare(&id, &stop, true).map(|_| ()))
                .map(|()| {
                    // Best effort: give the files their real names, so they can be checked for updates.
                    me.state_event(&id, "installing", "Naming the pack's files");
                    let _ = crate::content::identify(me.dirs(), &id);
                });
            me.release(&id);
            match result {
                Ok(()) => me.state_event(&id, "ready", ""),
                Err(e) if e == http::STOPPED => me.state_event(&id, "ready", "Cancelled"),
                Err(e) => me.state_event(&id, "error", &e),
            }
            me.emit(json!({ "kind": "instances" }));
        });
        Ok(inst)
    }

    /// Downloads a modpack version from Modrinth, then imports it. Reports with `pack` events.
    pub fn install_modpack_version(&self, version_id: String) -> Result<()> {
        let me = self.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<Instance> {
                let v = crate::modrinth::version(&version_id)?;
                let file = v.primary_file().ok_or("That modpack version has no file")?;
                if !crate::modrinth::host_allowed(&file.url) {
                    return Err(format!("Refusing to download from {}", http::host_of(&file.url)));
                }
                let expected = file.sha512.clone().map(Expected::sha512).or_else(|| file.sha1.clone().map(Expected::sha1)).ok_or("Modrinth gave no checksum for the pack")?;
                let target = me.dirs().cache().join("packs").join(crate::layout::safe_name(&format!("{}.mrpack", v.id)));
                me.emit(json!({ "kind": "pack", "state": "downloading" }));
                http::download(&file.url, &target, Some(&expected), &AtomicBool::new(false), &|_| {})?;
                let imported = me.import_modpack(target.clone(), Some((v.project_id.clone(), v.id.clone())));
                imported
            })();
            match result {
                Ok(inst) => me.emit(json!({ "kind": "pack", "state": "done", "id": inst.id })),
                Err(e) => me.emit(json!({ "kind": "pack", "state": "error", "message": e })),
            }
            me.emit(json!({ "kind": "instances" }));
        });
        Ok(())
    }

    /// Writes the instance as a `.mrpack` into its `exports` folder, on a thread. Reports with `export` events.
    pub fn export_modpack(&self, id: &str, name: Option<&str>, version: Option<&str>) -> Result<()> {
        let inst = instances::get(self.dirs(), id)?;
        self.refuse_while_busy(id)?;
        let name = name.map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&inst.name).to_string();
        let version = version.map(str::trim).filter(|n| !n.is_empty()).unwrap_or("1.0.0").to_string();
        let (me, id) = (self.clone(), id.to_string());
        std::thread::spawn(move || {
            match crate::content::export_mrpack(me.dirs(), &id, &name, &version) {
                Ok(done) => me.emit(json!({ "kind": "export", "id": id, "state": "done", "path": done.path.to_string_lossy(), "listed": done.listed, "bundled": done.bundled })),
                Err(e) => me.emit(json!({ "kind": "export", "id": id, "state": "error", "message": e })),
            }
        });
        Ok(())
    }

    pub fn open_folder(&self, id: &str, what: &str) -> Result<()> {
        instances::get(self.dirs(), id)?;
        let sub = match what {
            "" | "game" => "",
            "mods" => "mods",
            "resourcepacks" => "resourcepacks",
            "shaderpacks" => "shaderpacks",
            "saves" => "saves",
            "logs" => "logs",
            "crash-reports" => "crash-reports",
            "exports" => "",
            _ => return Err("Unknown folder".into()),
        };
        let path = if what == "exports" { self.dirs().instance(id).join("exports") } else { self.dirs().game_dir(id).join(sub) };
        fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        Command::new(opener).arg(&path).spawn().map(|_| ()).map_err(|e| format!("Could not open the folder: {e}"))
    }
}

/// What `prepare` found out, for starting the game.
pub struct PreparedGame {
    pub meta: manifest::VersionMeta,
    pub classpath: Vec<PathBuf>,
    pub natives_dir: PathBuf,
    pub assets_index: String,
    pub legacy_assets: Option<PathBuf>,
    pub instance: Instance,
}

/// Splits user-typed Java options on spaces, keeping "quoted parts" together.
pub fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher(dir: &std::path::Path) -> Launcher {
        Launcher::new(dir, Arc::new(|_, _| {}))
    }

    #[test]
    fn splits_java_options() {
        assert_eq!(split_args("-XX:+UseG1GC  -Dname=\"a b\" -Xss1M"), ["-XX:+UseG1GC", "-Dname=a b", "-Xss1M"]);
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn settings_and_client_id() {
        let t = tempfile::tempdir().unwrap();
        let l = launcher(t.path());
        std::env::remove_var("NODEXITY_AZURE_CLIENT_ID");
        assert_eq!(l.client_id(), "");
        l.set_settings(&json!({ "azureClientId": " 11111111-2222-3333-4444-555555555555 ", "bogus": 1 })).unwrap();
        assert_eq!(l.client_id(), "11111111-2222-3333-4444-555555555555");
        assert!(l.settings().get("bogus").is_none());
    }

    #[test]
    fn busy_instances_cannot_be_claimed_twice_and_can_be_stopped() {
        let t = tempfile::tempdir().unwrap();
        let l = launcher(t.path());
        let flag = l.claim("a").unwrap();
        assert!(l.claim("a").is_err());
        assert!(l.is_busy("a"));
        l.stop("a");
        assert!(flag.load(Ordering::Relaxed));
        l.release("a");
        assert!(l.claim("a").is_ok());
    }

    #[test]
    fn play_without_an_account_is_refused_and_logs_are_kept_in_order() {
        let t = tempfile::tempdir().unwrap();
        let l = launcher(t.path());
        let inst = instances::create(l.dirs(), "Test", "1.20.1", "vanilla", None).unwrap();
        let err = l.play(&inst.id).unwrap_err();
        assert!(err.contains("Sign in"), "{err}");
        l.log("x", "one");
        l.log("x", "two");
        assert_eq!(l.log_lines("x"), ["one", "two"]);
        // Nothing is signed in and no secret file was written by a failed attempt.
        assert!(!l.dirs().accounts_file().exists());
    }

    #[test]
    fn accounts_survive_a_round_trip_encrypted() {
        let t = tempfile::tempdir().unwrap();
        let l = launcher(t.path());
        // Written with the machine key so the test needs no credential store.
        let file = AccountFile { accounts: vec![StoredAccount { uuid: "u1".into(), name: "Steve".into(), refresh: "made-up-refresh-token".into() }], selected: Some("u1".into()) };
        vault::store(&l.dirs().accounts_file(), &l.inner.store.dir, &serde_json::to_vec(&file).unwrap(), Some(vault::KeyKind::Machine)).unwrap();
        let loaded = l.load_accounts().unwrap();
        assert_eq!(loaded.accounts[0].name, "Steve");
        assert!(!fs::read_to_string(l.dirs().accounts_file()).unwrap().contains("made-up-refresh-token"));
        let listed = l.accounts_json().unwrap();
        assert_eq!(listed["accounts"][0]["selected"], true);
        assert!(listed.to_string().find("made-up-refresh-token").is_none(), "tokens never leave the backend");
        l.logout("u1").unwrap();
        assert!(l.load_accounts().unwrap().accounts.is_empty());
    }
}

/// The one-line reason from the newest crash report in the game folder, if the game left one.
/// Reports older than `since` belong to an earlier run and are ignored (file times are a little coarse,
/// so half a second of slack).
/// Eight-four-four-four-twelve hex digits, which is what Azure shows as the Application (client) id.
pub fn is_guid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5 && [8, 4, 4, 4, 12].iter().zip(&parts).all(|(n, p)| p.len() == *n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

pub fn crash_summary(game_dir: &std::path::Path, since: std::time::SystemTime) -> Option<String> {
    let since = since.checked_sub(Duration::from_millis(500)).unwrap_or(since);
    let newest = fs::read_dir(game_dir.join("crash-reports")).ok()?.flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("txt"))
        .filter(|e| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())?;
    let text = fs::read_to_string(newest.path()).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("Description:"))?.trim().to_string();
    if line.is_empty() { None } else { Some(line) }
}

#[cfg(test)]
mod guid_tests {
    use super::is_guid;

    #[test]
    fn client_ids_are_checked() {
        assert!(is_guid("0a1b2c3d-4e5f-6789-abcd-ef0123456789"));
        assert!(!is_guid("abc"));
        assert!(!is_guid("0a1b2c3d-4e5f-6789-abcd-ef012345678"));
        assert!(!is_guid("zzzzzzzz-4e5f-6789-abcd-ef0123456789"));
    }
}
