# Rust port

Nodexity is being rewritten in Rust (Tauri 2, then a Leptos UI). Since 0.3.0 the Rust app is the released app (`.github/workflows/rust.yml`). `App/Minecraft` still holds the React screens it loads, and the old Electron code until it is removed.

## Layout
- `rust/crates/core`: backend with no UI toolkit. `cargo test -p nodexity-core`.
- `rust/app`: the Tauri shell. For now it loads the React build through `src/shim.js`.
- `.github/workflows/rust.yml`: tests, builds and start-checks it on Windows, macOS and Linux.

## Build and run
```
cd App/Minecraft && npm ci && npm run build
cd ../../rust && cargo build --release --features custom-protocol -p nodexity
```
Set `NODEXITY_DATA_DIR` to a throwaway folder when testing: without it the app uses the real data. `NODEXITY_TEST_WINDOW=x,y,w,h` places the window. `NODEXITY_SMOKE_FILE=path` writes what the page rendered, then quits.

## Order
1. Backend commands, riskiest first: start, stop and console; downloads and create; files and NBT; plugins and mods; system info; Discord last.
2. "What's new", Patch notes button and in-app updates.
3. Leptos screens, one at a time, compared against the React ones.
4. Packaging: keep the current download names; decide whether Windows can stay a single portable exe (needs WebView2).

## State
Ported: setup and settings, server list, create, import, delete, start/stop/restart/kill, console and logs, player count, RAM, version lists, files, NBT, worlds, properties, plugins, mods, system info, usage, disk usage, automatic backups, folder and jar dialogs, tray, minimize to tray, close prompt, stop servers on quit, start with the computer, web links, Discord bot, update check, in-app update, "What's new" and Patch notes.

Not ported: the screens (every screen is still React).

Seen working in the Rust app: the dashboard with a throwaway server, system info, usage, disk usage and an automatic backup, all on Windows. Core tests cover the file, server, backup and Discord command logic. The Discord bot has never connected with a real token. Not tried by hand on any system: tray, minimize to tray, close prompt, dialogs, start with the computer, web links, and most screens. An in-app update was run end to end on Windows against a local stand-in for GitHub.
