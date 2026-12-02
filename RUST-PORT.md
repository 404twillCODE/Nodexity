# Rust port

Nodexity is being rewritten in Rust (Tauri 2, then a Leptos UI). The Electron app in `App/Minecraft` stays the released app until the Rust one matches it. No version bump or patch note for Rust-only work until then.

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

## Backend commands
Seen working so far: on Windows, the dashboard listing a throwaway server. Anything not marked is not ported and returns an error.

| Preload method | Ported |
|---|---|
| `checkJava` | partial: reports newest runtime |
| `getPaperVersions` |  |
| `getSpigotVersions` |  |
| `getVanillaVersions` |  |
| `getFabricVersions` |  |
| `getForgeVersions` |  |
| `getPurpurVersions` |  |
| `getVelocityVersions` |  |
| `getWaterfallVersions` |  |
| `getBungeeCordVersions` |  |
| `selectJarFile` |  |
| `getSystemInfo` |  |
| `isSetupComplete` | yes |
| `getAppSettings` | yes |
| `saveAppSettings` | partial: tray and start-with-OS not applied |
| `completeSetup` | partial: same |
| `resetSetup` | yes |
| `showFolderDialog` |  |
| `listServers` | partial: no process tracking, always STOPPED |
| `findAvailablePort` |  |
| `createServer` |  |
| `importServer` |  |
| `startServer` |  |
| `stopServer` |  |
| `restartServer` |  |
| `killServer` |  |
| `getServerLogs` |  |
| `setupLogStreaming` |  |
| `getPlayerCount` |  |
| `updateServerRAM` |  |
| `sendCommand` |  |
| `getServerFiles` |  |
| `readServerFile` |  |
| `readServerFileBinary` |  |
| `writeServerFile` |  |
| `writeServerFileBinary` |  |
| `readServerFileNbt` |  |
| `writeServerFileNbt` |  |
| `getServerConfig` |  |
| `listPlugins` |  |
| `deletePlugin` |  |
| `checkJarSupportsPlugins` |  |
| `getModrinthPlugins` |  |
| `installEssentialsXFromGitHub` |  |
| `installModrinthPlugin` |  |
| `listMods` |  |
| `deleteMod` |  |
| `checkJarSupportsMods` |  |
| `getModrinthMods` |  |
| `installModrinthMod` |  |
| `installGeyserFloodgate` |  |
| `listWorlds` |  |
| `deleteWorld` |  |
| `getServerProperties` |  |
| `updateServerProperties` |  |
| `deleteServer` |  |
| `getServerUsage` |  |
| `getAllServersUsage` |  |
| `getServersDiskUsage` |  |
| `onServerLog` | listener only |
| `removeServerLogListener` | no-op |
| `onAppSettingsUpdated` | yes |
| `onUpdateAvailable` | listener only |

Also not ported: close prompt, tray, single instance, update check, external links.
UI: every screen is still React.
