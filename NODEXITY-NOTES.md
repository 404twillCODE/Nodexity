# Nodexity notes (for later chats)

Local-first Minecraft server manager. Current version **0.1.0** (`App/Minecraft/package.json`).

## Stack
- Desktop app: **Electron 28** + **React 18** + **Vite 5** + TypeScript + Tailwind, in `App/Minecraft`. Packaged with electron-builder (Windows: portable `Nodexity.exe`).
- Backend lives in Electron's main process, plain JS: `electron/main.js` (windows, tray, IPC), `electron/preload.js` (`window.electronAPI`), `electron/modules/*` (`server-lifecycle`, `downloads`, `file-ops`, `config`, `system-info`, `discord-bot`). IPC is request/response (`ipcMain.handle`) plus `server-log` pushes.
- Other folders: `App/ARK` (separate ARK app), `Website` (Next.js marketing site, own CI), `archive/`, `docs/`.
- Data: Windows `%APPDATA%\.nodexity`, macOS `~/Library/Application Support/.nodexity`, Linux `~/.nodexity`. Config is one `servers.json` (keys starting `_` are app settings / setup flag). Servers in `servers/`, Electron caches in `_app/`.
- The committed `config.js` does **not** honour `NODEXITY_DATA_DIR` (a newer, unpushed local copy does). Tests isolate by overriding `HOME`/`USERPROFILE`.

## Commands (run in `App/Minecraft`)
| Do | Command |
|---|---|
| Install | `npm ci` |
| Dev (Vite on :3000 + Electron) | `npm run dev` |
| Type check + build renderer | `npm run build` |
| Unit tests (vitest) | `npm test` (24 app tests + 8 self-test safety tests) |
| Lint | `npm run lint` |
| Package Windows unpacked / portable | `npx electron-builder --win --dir` / `npm run build:win` |
| Package Mac / Linux | `npx electron-builder --config electron-builder.cross.json --mac\|--linux` |
| UI self-test | `npm run selftest` (see [SELFTEST.md](SELFTEST.md)) |

An **unpackaged** Electron run (`electron .`) loads `http://localhost:3000` (isDev is `!app.isPackaged`), so end-to-end tests must use a packaged build.

## CI
`.github/workflows/app-ci.yml`: Windows, macOS arm64, macOS Intel, Linux. Unit tests, build, package, self-test, installers uploaded, release on version bump. `ci-website.yml` and `deploy-pages.yml` are for the website.

## Known problems (found while setting up the self-test)
1. **Creating a Paper server through the app fails**: `downloads.js` calls `api.papermc.io/v2/...`, which PaperMC has shut down (`{"error":"sunset"}`). New API: `https://fill.papermc.io/v3/projects/paper/...`. Urgent: the headline feature is broken. Java for newer Paper builds also changes (26.x needs Java 25).
2. **No Java installer**: setup only opens adoptium.net; `checkJava` looks on PATH only. Setup cannot be completed without Java.
3. The server "RUNNING" status is a fixed 2-second timer, not the server's real "Done" line.
3a. **Mac and Linux: a running server shows STOPPED seconds after start.** `isProcessAlive` in `server-lifecycle.js` calls `process.kill(0)` on the Java child process object (not `process.kill(pid, 0)`); Node sets `child.killed = true` after that call, so the next status poll reports STOPPED while the server keeps running. Windows uses `tasklist` and is not affected. Effects: wrong status, no "close with running server" prompt, Stop/Start confusion. Seen in CI on both Macs. Urgent for Mac/Linux.
4. The committed `config.js` ignores `NODEXITY_DATA_DIR` although README documents it.
5. No create / rename / manual backup of worlds in the UI (only list and delete; backups are timed and invisible).
6. Notification toggles "Server status changes" and "Server crashes" are saved but never read.
7. `WorldsView.tsx` is dead code. `electron-builder.json` ships test files in the committed version.
8. Version, patch notes, "What's new" and Patch notes list do not exist yet.
9. Months of local work are **not pushed** (reworked setup screens, `papermc.js` / `java-runtime.js`, many UI changes; ~120 uncommitted files in the main checkout). CI and the self-test only see committed code; `selectors.mjs` will need updating when that lands.
