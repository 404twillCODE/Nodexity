# Nodexity notes (for later chats)

Local-first Minecraft server manager. The version is in `desktop/shell/tauri.conf.json`.

## Stack
- Desktop app: **Rust + Tauri 2**. Backend in `desktop/minecraft-server/backend` (no UI code) and `desktop/shell` (window, tray, commands, updates, Discord bot).
- Screens: **Rust (Leptos, WebAssembly)** + Tailwind in `desktop/shared/interface`. They call the backend with `invoke`.
- The old Electron app was removed after 0.3.1. It is in git history.
- Other folders: `App/ARK` (separate ARK app), `Website` (Next.js site), `archive/`, `docs/`.
- Data: Windows `%APPDATA%\.nodexity`, macOS `~/Library/Application Support/.nodexity`, Linux `~/.nodexity`. `NODEXITY_DATA_DIR` overrides it. Config is one `servers.json` (keys starting `_` are app settings). Servers in `servers/`.

## Commands
| Do | Where | Command |
|---|---|---|
| Build the screens | `desktop/shared/interface` | `trunk build --release` |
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
3. The live website is nodexity.com (Vercel). The old GitHub Pages workflow was removed: the site needs a server.
4. RivaTuner Statistics Server (MSI Afterburner) can crash the Windows web view (access violation in RTSSHooks64.dll, also with --disable-gpu). Nodexity now opens a new window and keeps servers running; after three crashes in five minutes it leaves only the tray icon. Recovery was tested by forcing crashes. Real RivaTuner crashes also happened in test runs here (about 5 of 17 runs of one test); the app stayed alive with a new page, which that test did not go on to use.
5. Linux in a VM without 3D: the picture can stay old after a click until the pointer moves; no WEBKIT_* variable cures it. Not known on real hardware. At the 1100x680 size used on small screens, two labels on the server list wrap to two lines. The dock shows a generic icon when the AppImage has no desktop entry.
6. If the app itself is force-ended (Task Manager), running Java servers keep running. The next launch shows them as running and will not start a second copy, but has no console for them; Stop asks them to save and exit (tried on Windows). Quitting the app leaves such servers running.
7. Not yet released: Nodexity downloads Java itself; whitelist default for Minecraft 26.3; first-run window buttons; tray minimize on Linux; crash recovery on Windows; editor undo, Page Up/Down and Windows line endings; stoppable Java downloads; lower idle CPU; a smaller window on small Linux screens; Stop saves the world of a server left from a force-ended app.
