# Nodexity notes (for later chats)

Local-first Minecraft server manager. The version is in `rust/app/tauri.conf.json`.

## Stack
- Desktop app: **Rust + Tauri 2**. Backend in `rust/crates/core` (no UI code) and `rust/app` (window, tray, commands, updates, Discord bot).
- Screens: **Rust (Leptos, WebAssembly)** + Tailwind in `rust/ui`. They call the backend with `invoke`.
- The old Electron app was removed after 0.3.1. It is in git history.
- Other folders: `App/ARK` (separate ARK app), `Website` (Next.js site), `archive/`, `docs/`.
- Data: Windows `%APPDATA%\.nodexity`, macOS `~/Library/Application Support/.nodexity`, Linux `~/.nodexity`. `NODEXITY_DATA_DIR` overrides it. Config is one `servers.json` (keys starting `_` are app settings). Servers in `servers/`.

## Commands
| Do | Where | Command |
|---|---|---|
| Build the screens | `rust/ui` | `trunk build --release` |
| Screen tests | `rust` | `cargo test -p nodexity-ui` |
| Backend tests | `rust` | `cargo test --locked -p nodexity-core` |
| Build the app | `rust` | `cargo build --release --locked --features custom-protocol -p nodexity` |

## Releases
`.github/workflows/rust.yml` builds Windows, macOS (arm64 and Intel) and Linux and publishes `v<version>` when the version is new. Download names must never change: `Nodexity.exe`, `Nodexity-mac-{arm64,x64}.{dmg,zip}`, `Nodexity-linux-x86_64.AppImage`.

## Test settings (never use real data)
`NODEXITY_DATA_DIR`, `NODEXITY_TEST_WINDOW="1600,-940,1280,800"`, `NODEXITY_SMOKE_FILE`, `NODEXITY_UPDATE_FEED=http://127.0.0.1:port/latest`, `NODEXITY_SELFTEST` (with a `selftest.marker` file, see [SELFTEST.md](SELFTEST.md)), `NODEXITY_TEST_SINGLE_INSTANCE=1` (build with `TAURI_CONFIG='{"identifier":"com.nodexity.selftest"}'` so it cannot reach a real copy). On Windows `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--mute-audio`.

## Known problems
1. Updates are checked against GitHub's published checksum but not signed with a private key.
2. Downloads are not signed by Apple or Microsoft.
3. The website's GitHub Pages and Website CI workflows fail; the live site is nodexity.com.
4. Now and then in testing the web view disappears or stops while the app process stays running. Cause unknown. Seen twice more with the 0.6.0 work (about 2 of 30 launches; Windows logged no crash). It could also fail a release's self-test: rerun the job.
5. Editor: files with Windows line endings are saved with Unix ones; no undo beyond the web view's own; PageUp and PageDown scroll without moving the cursor; on an extremely wide line the last character typed can sit just out of view (Linux).
6. Not yet released: on Minecraft 1.21.11 the pvp and spawn switches did nothing in 0.6.0; they are now hidden when the file lacks them. Defaults were checked on 1.21.1 and 1.21.11, not on 26.x (needs a newer Java).
