# ARK part: what the lead session wires in

The ARK server manager is two new folders and nothing else:

- `desktop/ark-server/backend` (crate `nodexity-ark`): the backend. No UI toolkit, no Tauri. One entry point, `nodexity_ark::api::call(&ark, name, &args)`.
- `desktop/ark-server/screens/` plus `desktop/ark-server/screens/Ark.css` plus `desktop/shared/interface/art/ark-*.svg`: the screens. Nothing in the folder uses another file of the UI crate, so it can be shown, hidden or removed whole.

No shared file was edited. Everything below is for you to add.

## 1. Workspace and app crate

`desktop/Cargo.toml`: `crates/ark` must be in `members` (the launcher session's edit already lists it; it was uncommitted when this was written).

`desktop/shell/Cargo.toml`:

```toml
nodexity-ark = { path = "../crates/ark" }
```

## 2. Tauri: one command, one state (`desktop/shell/src/main.rs`, `commands.rs`)

```rust
// commands.rs (or main.rs)
#[tauri::command]
pub async fn ark_call(ark: tauri::State<'_, nodexity_ark::Ark>, name: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    let ark = ark.inner().clone(); // Ark is a cheap Arc handle
    // RCON, backups and the address lookup block, so never run them on the UI thread.
    tauri::async_runtime::spawn_blocking(move || nodexity_ark::api::call(&ark, &name, &args))
        .await
        .map_err(|e| e.to_string())?
}
```

- Add `commands::ark_call` to `generate_handler![ ... ]`.
- In `.setup(|app| ...)`: `app.manage(nodexity_ark::Ark::new(<Nodexity data folder>.join("ark")));`. That folder holds `servers.json`, `steamcmd/`, `servers/<id>/` (game files, tens of GB), `backups/<id>/`, `clusters/`. A server can also be created in a folder the user picks.
- No capability change is needed: app commands are allowed by default (`capabilities/default.json` only lists `core:` permissions and `build.rs` has no command manifest).
- On quit: call `ark.stop_all()` from the place that confirms the close (it saves the worlds and stops the servers, and waits up to about two minutes). Run it on a thread, not in the close handler itself. If you skip this the servers keep running after Nodexity closes; on the next start `Ark::new` finds them again by their program path and shows them as running.
- Calls the UI makes (all JSON in, JSON out, errors are plain-words strings): `overview, server, preflight, create, update, delete, install, install_state, cancel_install, start, stop, restart, kill, stats, logs, command, players, settings, settings_set, ini_get, ini_put, mods_parse, backups, backup_create, backup_restore, backup_delete, net, public_address`. The UI polls (1.5 s to 6 s); there are no Tauri events to register.

## 3. UI crate (`desktop/shared/interface`)

`src/main.rs`: add `mod ark;`.

`index.html`: add after `Redesign.css`:

```html
<link data-trunk rel="css" href="styles/Ark.css" />
```

(`art/` is already copied with `copy-dir`, so `ark-*.svg` come with it.)

`src/app.rs` / `sidebar.rs`: the ARK part brings its own landscape, rail, pages, dialogs and notices as one component:

```rust
<crate::ark::ArkRoot back=Callback::new(move |_| page.set(Page::Servers)) back_label="Minecraft" />
```

Props: `bare` (leave out ARK's own rail, so you can show `crate::ark::ArkRail` inside your sidebar instead), `back` and `back_label` (adds a button at the bottom of the rail that returns to the other screens).

- Page enum entry: `Page::Ark`. When `page == Page::Ark`, render `ArkRoot` in place of the Minecraft `Scene` + `Sidebar` + page (it draws its own, same glass rail), and hide the Minecraft ones.
- Sidebar entry: one rail item that sets `Page::Ark` (label "ARK"; use the dinosaur tile or the icon path of your choice). Hide it when ARK is not installed.
- Separate window: open a second Tauri window on `index.html#ark` (add its label to `capabilities/default.json` `windows`) and, in `main()`, mount `<div class="nodexity-app app-workspace" style="height:100vh;display:flex"><ark::ArkRoot /></div>` when `location.hash == "#ark"`. `ArkRoot` fills its parent, so no other change is needed.
- Installed separately: put the crate behind an optional cargo feature (`ark`) in `app/Cargo.toml` and the UI behind `#[cfg(feature = "ark")]` around `mod ark;` and the sidebar entry. The ARK code has no dependency on the rest of Nodexity, so cutting it out is mechanical.

Styles: everything is scoped under `.ark-root` and uses the same classes as the Minecraft screens (`.rail`, `.world`, `.panel`, `.pill`, `.chip`, `.create-*`, `.banner`, `.server-tabs`). Redesign.css must load before Ark.css. Only the accent colour (ember orange instead of green) and the scenery differ.

## 4. What is covered

| | ARK: Survival Evolved (Steam app 376030) | ARK: Survival Ascended (2430930) |
|---|---|---|
| Dedicated server | Windows and Linux | Windows only (Mac: neither exists) |
| Mods | Steam Workshop ids, written to `ActiveMods` and `-automanagedmods` | CurseForge project ids, `-mods=` |
| Install | SteamCMD, anonymous login, about 20 GB (30 GB free required) | same, about 30 GB (50 GB free required) |

Server pages: Overview (players, CPU and memory graphs, live console over RCON, shortcuts, kick and ban), Settings (server, about 50 typed game settings with defaults, limits and validation, both ini files as text, remove), Mods, Backups (zip, restore, prune, an automatic backup before every update and restore), Network (ports to forward, join address, optional public-address lookup, Windows firewall command, cluster name). Settings, mods and ports are locked while a server runs, because ARK rewrites its ini files at shutdown.

Disk and memory are checked before any install (free disk on the chosen drive, total and free RAM), and the install button refuses when the drive is too small.

SteamCMD and the server come from Valve at install time and are never bundled. The create dialog says so and links nothing else; the user confirms by pressing Create and install.

## 5. Not tested (be plain about it)

- No real SteamCMD run and no real ARK server: install, start, RCON against the real game, the `advertising for join` ready marker, log format and the graceful `SaveWorld` then `DoExit` stop are written from memory of how the game behaves, not checked against Valve's or Wildcard's documentation, and tested against made-up data and a fake `steamcmd` script only.
- Linux and macOS: the crate builds the Linux paths and launch line (`args()` rather than Windows `raw_arg`), but only Windows was compiled and run. The Linux fake-steamcmd test script is not run here. macOS has no ARK dedicated server; the UI shows why instead of offering it.
- Survival Ascended's command line (`-mods=`, `-ClusterDirOverride`) and its log marker are from memory, unchecked, and may need adjusting after a first real run.
- The screens were run in a browser against a mock backend (made-up data) on Windows. They were not run inside Tauri with the real backend, and not on Linux or macOS webviews.
- Unit tests live in the crate (`cargo test -p nodexity-ark`, 35 tests): ini round trip keeping comments and unknown keys, launch line, RCON packets and a fake RCON server, SteamCMD output parsing and a fake SteamCMD run, backup names, create, restore and prune, settings validation.

## 6. Uncommitted shared files

`desktop/Cargo.toml` (workspace members already list `crates/ark`) and `desktop/Cargo.lock` are shared with the launcher work and were left uncommitted by this part. A clean checkout of HEAD has no `nodexity-ark` member until those are committed.

## 7. Shared items used from other crates

None. `crates/ark` has no dependency on `nodexity_core`, and `ui/src/ark` imports only from itself (`super::`) and the shared CSS class names listed in the style notes. Nothing refers to `App/ARK/`.

## 8. Known gaps

- Ini files saved as UTF-16 (a byte-order mark) are refused rather than overwritten: the settings screen, the raw editor and starting an ASE server say the file could not be read. Not tested with a real file; decoding UTF-16 is the follow-up.
- A single failed remote-console connection during stop means a kill after a few seconds, without a save.
- Restart cancel (stop/kill/quit during a restart), the restore swap rollback and the `.part` cleanup are written but never exercised by a test. The restore leftover/cleanup path is.

## 9. Update (after the second round)

- UTF-16 ini files (byte-order mark) are now read and written back in the same encoding (unit test).
- Stop: remote console retried 4 times, then a polite shutdown request (SIGTERM / taskkill without force), then a kill. A kill is reported in the server's error line. Survival Ascended now gets its player limit as `-WinLiveMaxPlayers`, not in the map argument.
- Servers that share a cluster id share its folder (`-clusterid` plus `-ClusterDirOverride`), tested.
- The screens compiled inside a scratch copy of the real `desktop/shared/interface` crate with the real tailwind build (`trunk build`) and were click-tested in a browser against mock data.
- Checked against public pages (third-party hosting docs and ark.wiki.gg): launch switches, RCON commands and the setting defaults. The "advertising for join" line is confirmed only by a hosting guide, not by the official wiki. Survival Ascended's default remote console port differs between sources (27020 or 37015); Nodexity writes the port it chose onto the launch line, so it does not depend on the default. `ListPlayers` output format and ASE `-MaxPlayers`/`ActiveMods` are still unverified.
- The ports table's firewall command is `netsh` on Windows and `sudo ufw allow ...` elsewhere.

## 10. Rail, dock, overlay, Discord, Tunnels (overnight round)

- `ArkRoot` props: `bare`, `back` + `back_label` (the Minecraft cube item on the rail; plays a 260 ms leave fade, then runs `back`), `dock: Vec<DockItem>` (glass dock under the rail, same `.rail-pages` classes as the Minecraft rail), `overlay: Option<ViewFn>` with `overlay_open: Option<Signal<bool>>` (the app's own page shown inside the ARK landscape) and `on_leave_overlay` (called when an ARK rail item is chosen while the overlay is open).
- `crate::ark::ICON` is the volcano emblem as one SVG path (24 x 24, stroke or fill); `crate::ark::port_rows()` lists the ARK servers' forwardable UDP ports for the Tunnels page.
- Tunnels: the app provides `InArk(true)` (`tunnels.rs`) while it opens from ARK; the page then shows ARK wording, the server's UDP ports, playit.gg only (ngrok and Cloudflare Tunnel cannot carry UDP).
- Discord: one bot. `ark-servers`, `ark-status`, `ark-players`, and for administrators `ark-start`, `ark-stop`, `ark-restart` (in `shell/src/discord.rs`), switched by "Include ARK servers" on the Discord page (`discordBot.features.includeArk`, on unless set false). Parsing and wording are unit-tested; never run against a real Discord token.
- Motion and style check: `tests/ark-motion/ark_motion.py <debug-port>` (start the app with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>` and a throwaway `NODEXITY_DATA_DIR`; do not set `NODEXITY_TEST_SINGLE_INSTANCE`, that makes a second copy quit). It sends pointer events over DevTools and asserts styles applied, animations on every panel, tab and overlay switch, nothing animating with `reduce-motion`, and nothing clipped at 1200x700 and 1280x800.
