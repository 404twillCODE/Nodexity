# Nodexity self-test

An automated UI test of the **real packaged app**. It runs on GitHub's Windows, macOS (arm64 and Intel) and Linux computers on every push to `main`, so nobody has to click through the app by hand.

## How it works

Nodexity is Electron, so the test uses Playwright's Electron support (`playwright-core`, `_electron.launch`). Same code on all three systems. Files are in `App/Minecraft/selftest/`:

| File | Job |
|---|---|
| `run-selftest.mjs` | The test: launches the packaged app, drives it, writes the report |
| `selectors.mjs` | **All** on-screen text the test looks for. When the UI changes, edit only this file |
| `safety.mjs` / `safety.test.mjs` | Rails: the test only runs against a fresh `nodexity-selftest-run-*` folder in the temp directory; unit-tested |
| `capture.mjs` | Operating-system screenshots (Windows PowerShell, macOS `screencapture`, Linux ImageMagick `import`); falls back to a page screenshot |

Safety, in order: (1) the throwaway root is created fresh and validated; (2) `HOME`, `USERPROFILE` and `NODEXITY_DATA_DIR` all point into it (the committed app ignores `NODEXITY_DATA_DIR`, so the home folder is what really isolates it); (3) before the first click the app's live `userData` path is read and the run aborts if it is outside the throwaway folder; (4) the real `servers.json` is fingerprinted before and after and the run fails if it changed; (5) only processes whose command line contains the throwaway path are killed. Audio is off (`--mute-audio`; the app has no sounds), notifications are switched off in setup, "check for updates" is switched off (it spends GitHub's 60 requests/hour), "start with Windows" is never enabled, the preset-server option is switched off, and the test server uses port 25591.

### What it covers (made-up data, throwaway folder)

First run (boot, detection, 5 setup pages, finish); empty server list; settings; the error state (version list fails) and slow state (versions load slowly) in the create dialog; creating a Paper server **through the app**; starting it and waiting for `Done (` in the console; console commands (`say`, `list`); the close-with-running-server prompt; clean stop; plugins empty / no-results / install 3 from Modrinth (LuckPerms, Chunky, ViaVersion) / load on next start; listing and deleting a world; server detail tabs; main screens and all settings tabs; clean quit; second launch keeps its data.

Marked **NOT-IN-APP** (neither pass nor fail): create world, rename world, back up world. The app has no such buttons.

### Known limits of the harness

- Paper is created through the app (Create server > Custom setup > Paper). Only if that fails does the test build the server from a Paper jar fetched from papermc.io (the "Manual" type) and patch its config to type `paper`, so later steps can still run. The create step stays FAIL in that case.
- "Started" needs all three: `Done (` in the console, the app's status RUNNING, and the server's port answering. "Stopped" needs status STOPPED and the port free. Plugins count as loaded only when the server's own log says `Enabling <name> v`.
- The close prompt is only tried while the app's status is RUNNING: otherwise the app would close for real and later steps would fail in a chain.
- Not covered yet: easy presets, importing a server, server types other than Paper, mods, editing files, saving game settings, restart, force stop and deleting a server.
- On Windows, the first run of a build may bring up a Windows Firewall prompt. The test never answers it.
- Version 1.21.11 is pinned (`PAPER_VERSION` in the workflow, `SELFTEST_PAPER_VERSION` locally) so the download cache key is stable.
- The test cannot cover: the menu-bar or tray icon, real desktop feel, native window behaviour (dragging, snapping, fullscreen), the first-open security prompt on Mac, real sound, or connecting machines over a network. Use [MAC-TEST.md](MAC-TEST.md) for the Mac ones.

## Output

`report.txt` (readable text, including the text of key screens), `report.json`, and `screens/*.png`. In CI these are uploaded as the `selftest-<platform>` artifact (14 days) and failures are printed as `::error::` annotations and a job summary, readable without signing in.

## The release switch

In `.github/workflows/app-ci.yml`: `SELFTEST_BLOCKS_RELEASE: "false"`. While false, a failing self-test is shown red but does **not** stop a release. Set it to `"true"` after the self-test has been green on all four platforms for several runs in a row. It is currently `false`.

Releases: a push to `main` that **changes `version` in `App/Minecraft/package.json`** (and whose tag `v<version>` does not exist) publishes a GitHub release with the installers and that version's section of `PATCH-NOTES.md`. Other pushes only build and test. You can also run the workflow by hand with "publish" ticked.

## Run it locally on Windows (silent)

```powershell
cd App/Minecraft
npm ci
npm run build
npx electron-builder --win --dir     # makes release/win-unpacked (no installer)
npm run selftest
```

A visible window opens on the 30-inch secondary monitor, 1280x800 at Windows position 1600,-940, and its measured position is in the report. Set `SELFTEST_PLACE_WINDOW=0` to skip the placement. No sound. Output goes to `App/Minecraft/selftest-output/` (ignored by git); set `SELFTEST_OUT` to change it. Needs Java on PATH. Downloads are cached in `%TEMP%\nodexity-selftest-cache`. Local pictures show only the app's page, never other windows (`SELFTEST_OS_SCREENSHOTS=1` takes real screen pictures). Other settings: `SELFTEST_PAPER_VERSION`, `SELFTEST_PORT`, `SELFTEST_DONE_TIMEOUT_MS`, `SELFTEST_KEEP=1` (keep the throwaway folder), `SELFTEST_APP` (path to the app binary).

Stop a stuck run by closing only the processes whose command line contains `nodexity-selftest-run-`.

## Add a step

In `run-selftest.mjs`, add a block inside `main()`:

```js
await step('Name shown in the report', async () => {
  await button('SOME BUTTON').click();           // helpers: button(), byText(), visible(), setToggle(), api(), waitFor()
  await byText('Expected text').waitFor({ timeout: 10000 });
  await screen('short-name');                     // OS screenshot + page text into the report
  return 'optional detail';                       // shown next to PASS
});
```

Throw `new Skip('why')` to skip, `new NotInApp('why')` for missing features. Put any new on-screen text in `selectors.mjs`. Keep steps independent where you can: a failing step records FAIL and the run continues (`{ critical: true }` aborts instead).
