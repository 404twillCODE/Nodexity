# Launcher: what to wire

The launcher is built as new files only. Nothing shared was edited. This lists every hook the lead has to add.

## Files added

- `desktop/minecraft-launcher/backend/` : the backend crate `nodexity-launcher`. No Tauri inside. `Launcher::new(data_dir, emit)` and `Launcher::call(command, args) -> Value`.
- `desktop/minecraft-launcher/screens/` : `mod.rs` (`LauncherView`), `library.rs`, `instance.rs`, `browse.rs`, `create.rs`, `accounts.rs`.
- `desktop/minecraft-launcher/screens/Launcher.css` : all styles, prefixed `lc-`.

## 1. Workspace

`desktop/Cargo.toml` members must include the crate:

```toml
members = ["crates/core", "crates/ark", "crates/launcher", "app", "ui"]
```

This line was edited by the ARK session too, so it is left uncommitted by this session. `Cargo.lock` changes with it.

## 2. App crate (`desktop/shell`)

`desktop/shell/Cargo.toml`:

```toml
nodexity-launcher = { path = "../crates/launcher" }
```

In `main.rs` setup (where `store.dir` and the app handle exist):

```rust
let handle = app.handle().clone();
let launcher = nodexity_launcher::Launcher::new(
    store.dir.clone(),
    std::sync::Arc::new(move |event: &str, payload: serde_json::Value| {
        let _ = handle.emit(event, payload);
    }),
);
app.manage(launcher);
```

Commands:

```rust
#[tauri::command(async)]
fn launcher_call(
    l: tauri::State<nodexity_launcher::Launcher>,
    command: String,
    args: Option<serde_json::Value>,
) -> serde_json::Value {
    l.call(&command, args.unwrap_or_default())
}
```

The .mrpack file picker, next to the other pickers in `desktop.rs`:

```rust
#[tauri::command(async)]
fn launcher_pick_pack(window: tauri::WebviewWindow) -> serde_json::Value {
    picked(
        window.dialog().file().set_parent(&window)
            .set_title("Choose a modpack")
            .add_filter("Modrinth modpack", &["mrpack"])
            .blocking_pick_file(),
    )
}
```

Register `launcher_call` and `launcher_pick_pack` in `invoke_handler`. Everything lives under `<data dir>/launcher/`.

Events: one event, `launcher-event`, with a `kind` of `state`, `progress`, `log`, `instances`, `login` or `pack`.

Running games are not stopped when the app exits. Decide if you want that.

## 3. UI crate (`desktop/shared/interface`)

- `main.rs`: `mod launcher;`
- `app.rs`: add a `Launcher` variant to `Page` and the arm
  `Page::Launcher => view! { <crate::launcher::LauncherView /> }.into_any(),`
- `scene.rs`: add `Page::Launcher => 150,` to `camera()` (any number, it is the camera angle).
- `sidebar.rs`: `{item(Page::Launcher, "Play")}` and the icon arm `Page::Launcher => "M8 5v14l11-7z",`
- `index.html`: `<link data-trunk rel="css" href="styles/Launcher.css" />`
- Tailwind already scans `./src/**/*.rs`.

The wiring above was applied to a scratch copy: the UI compiles for wasm and `trunk build --release` works.

Optional separate window: render `LauncherView` on its own, for example from a `?part=launcher` query, with no sidebar.

## 4. Microsoft sign-in: the Azure app (needed before anyone can sign in)

No client id is shipped. The user of the app, or you for a release, must register one:

1. Azure portal, App registrations, New registration.
2. Supported account types: "Personal Microsoft accounts only" (or the "any directory and personal" option).
3. Authentication: turn on "Allow public client flows". No client secret.
4. Mojang must approve the app id before it can log into Minecraft services (https://aka.ms/AppRegInfo). Until then `login_with_xbox` answers INVALID_REGISTRATION. The launcher turns that into a plain message. This was written from memory of how it works, not checked with Mojang.
5. Put the id in the Account screen (it asks when none is set), or set `NODEXITY_AZURE_CLIENT_ID`.

Flow: device code, Xbox Live, XSTS, Minecraft services, then a profile check. No profile means no play. There is no offline mode.

## 5. Token storage

Refresh tokens live in `launcher/accounts.enc`, AES-256-GCM. The 32-byte key is held in the OS credential store (Windows Credential Manager, macOS Keychain, Linux Secret Service). If there is no credential store, the key is derived from the machine and the file is only obfuscated (this is said in the code, not hidden). Tokens are never logged. Game logs are redacted and the launch command line is never logged.

## 6. Commands (all through `launcher_call`)

status, settings_get, settings_set, accounts, login_start, login_cancel, select_account, logout, game_versions, loader_versions, loader_games, instances, instance, create_instance, update_instance, duplicate_instance, delete_instance, install_instance, play, stop, get_log, open_folder, search, project, project_versions, content, add_content, remove_content, set_content_enabled, check_updates, update_content, import_modpack, install_modpack, categories, identify_content, worlds, delete_world, export_modpack, check_pack_update. `content` now also lists files dropped into the folders by hand (`untracked`). Events gain `export`.

## 7. Tested and not tested

Tested:
- 52 unit tests with made-up data: manifest parsing and rules, `inheritsFrom` merge, both native eras, argument building and placeholders, hash checks, mrpack parsing and zip-slip safety, dependency resolution, vault round trip, safe paths.
- 3 live tests (`cargo test -p nodexity-launcher --test network -- --ignored`): Mojang manifest, a real 1.21.1 plan, download with hash check, natives and a full argument list; loader lists and a Fabric profile; Modrinth search, versions and project.
- The UI compiles for wasm, and renders in a browser against a mock backend (every screen, busy, running and log states).

Not tested:
- Anything needing a real Microsoft account: device code, Xbox, XSTS, Minecraft login, ownership, refresh.
- A real game launch: Java install, full asset download, an actual run.
- Forge and NeoForge installer runs (their version lists were read, the installers were not run).
- The real OS credential store (the test for it is `#[ignore]`d so it does not write to the user's Credential Manager).
- Wiring into the real Tauri app, the screens inside Tauri, `launcher_pick_pack`, the separate window.
- Linux and macOS: not compiled. The keyring features for those are set in the crate `Cargo.toml` but unchecked.
- Modrinth install and update flows end to end.

## 8. Shared items the launcher uses (for the folder move)

Backend crate, from `nodexity_core` only (this is its single dependency on other code):
- `nodexity_core::config::Store` (`Store::new(data_dir)`, used as the base for the Java download folder)
- `nodexity_core::java::installed(store)` and `nodexity_core::java::choose(&runtimes, major, None)`
- `nodexity_core::javaget::{MAJORS, offer, install}`

No other paths to other crates. Everything else is inside `crates/launcher`.

UI, from the shared UI crate (these must stay available to the launcher screens):
- `crate::state::{use_app, App, Tone}` (toasts and app context)
- `crate::api` (`listen`, `reply`, and the Tauri call helper)
- `crate::look` (shared look helpers, used in `launcher/mod.rs`)
- `crate::parts::ToggleSwitch`
- Global CSS classes from the shared styles: `home`, `home-head`, `pill`, `chip`, `system-card`, `.burst`, and keyframes `rise`, `pop`, `beat`, `title-in`, `open-up`. `Launcher.css` relies on them.

Launcher-owned (moves as one): `crates/launcher/`, `ui/src/launcher/`, `ui/styles/Launcher.css`.

## 9. End-to-end check against the real backend (no account)

`cargo test -p nodexity-launcher --test flow -- --ignored --nocapture` (throwaway folder, real Mojang/Fabric/Modrinth): creates a Fabric 1.20.1 instance, installs all game files (hash-checked), Play without an account is refused with "Sign in with your Microsoft account to play", searches Modrinth, installs Lithium, disables and re-enables it, checks updates, removes it, builds and imports a small `.mrpack` (mod plus overrides), and lists both instances. Passed.

`cargo run -p nodexity-launcher --example bridge -- <folder> 4178` is a test tool that serves `Launcher::call` over local HTTP, so the built UI can be opened in a browser against the real backend. Seen working that way: version lists, create with live progress, install done, Play without account (toast, then the Account screen with the setup step), Browse with real results and icons, filtering by instance, installing a mod, the switch, check for updates, and importing a .mrpack.

## 10. Loaders, crash handling, export (later pass)

- Install, then build the launch profile and check it fills in completely (no `${` left, every classpath file present), run for real: Quilt 1.20.1, NeoForge 1.21.1, Forge 1.20.1, 1.16.5, 1.12.2 and 1.8.9 (`tests/loaders_install.rs`, ignored by default, needs Java and about 3 GB of downloads). Forge before 1.13 cannot run its installer without a window, so the launcher unpacks it itself (`loaders::install_legacy`).
- Play, Stop and crash: `tests/supervise.rs` runs a stand-in program the same way the game is supervised (clean exit, failing exit with a crash report, no report, Stop). The real game was never started, because that needs a signed-in account.
- Export goes to `<instance>/exports/<name>-<version>.mrpack` (the screen has an "Open exports folder" button), so no save dialog or new Tauri command is needed. Mods Modrinth knows by hash are listed by address, everything else is bundled; saves, logs and crash reports are left out.
- The 500-row mod list is drawn as a window of about 28 rows. Game output is batched (150 ms) and only the newest 300 lines are drawn; Copy takes up to the last 4000. Checked in the browser with 5000 lines: no long tasks.
- `cargo run -p nodexity-launcher --example bridge -- <folder> 4178` also has `/spam?id=` and `/crash?id=` stand-ins for looking at the log and crash screens.
- Old game versions: `look::tile` asks for `/server-icons/<id>.png`; until that art exists the browser reports a 404 for it. That is the shared look code, not the launcher.
