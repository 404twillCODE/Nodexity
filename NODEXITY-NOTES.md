# Nodexity notes (for later chats)

Local-first Minecraft server manager. The version is in `rust/app/tauri.conf.json`.

## Stack
- Desktop app: **Rust + Tauri 2**. Backend in `rust/crates/core` (no UI code) and `rust/app` (window, tray, commands, updates, Discord bot).
- Screens: still **React 18 + Vite 5** + TypeScript + Tailwind in `App/Minecraft/src`. They reach Rust through `window.electronAPI`, provided by `rust/app/src/shim.js`. A Leptos rewrite of the screens has not been started.
- The old Electron app was removed after 0.3.1. It is in git history.
- Other folders: `App/ARK` (separate ARK app), `Website` (Next.js site), `archive/`, `docs/`.
- Data: Windows `%APPDATA%\.nodexity`, macOS `~/Library/Application Support/.nodexity`, Linux `~/.nodexity`. `NODEXITY_DATA_DIR` overrides it. Config is one `servers.json` (keys starting `_` are app settings). Servers in `servers/`.

## Commands
| Do | Where | Command |
|---|---|---|
| Build the screens | `App/Minecraft` | `npm ci`, then `npm run build` |
| Screen tests | `App/Minecraft` | `npm test` |
| Backend tests | `rust` | `cargo test --locked -p nodexity-core` |
| Build the app | `rust` | `cargo build --release --locked --features custom-protocol -p nodexity` |

## Releases
`.github/workflows/rust.yml` builds Windows, macOS (arm64 and Intel) and Linux and publishes `v<version>` when the version is new. Download names must never change: `Nodexity.exe`, `Nodexity-mac-{arm64,x64}.{dmg,zip}`, `Nodexity-linux-x86_64.AppImage`.

## Test settings (never use real data)
`NODEXITY_DATA_DIR`, `NODEXITY_TEST_WINDOW="1600,-940,1280,800"`, `NODEXITY_SMOKE_FILE`, `NODEXITY_UPDATE_FEED=http://127.0.0.1:port/latest`, `NODEXITY_TEST_SINGLE_INSTANCE=1` (build with `TAURI_CONFIG='{"identifier":"com.nodexity.selftest"}'` so it cannot reach a real copy). On Windows `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--mute-audio`.

## Known problems
1. Updates are checked against GitHub's published checksum but not signed with a private key.
2. Downloads are not signed by Apple or Microsoft.
3. The console can show raw color codes.
4. First-time setup can offer a Paper version that needs a newer Java than is installed.
5. No create, rename or manual backup of worlds in the app.
6. The website's GitHub Pages and Website CI workflows fail; the live site is nodexity.com.
