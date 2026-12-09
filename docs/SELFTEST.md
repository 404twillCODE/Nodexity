# Nodexity self-test

A script clicks through the real screens of the built app. The old Electron test was removed with the Electron app.

```bash
node tests/selftest/run.mjs <built app> [empty work folder]
```

- `<built app>` is `Nodexity.exe`, the AppImage, or `Nodexity.app/Contents/MacOS/nodexity`.
- It prepares a temporary data folder with one made-up server and a made-up plugin, starts the app, prints PASS or
  FAIL per step, and exits 1 on any failure. It never reads or writes real Nodexity data.
- The app only runs it when `NODEXITY_SELFTEST` and `NODEXITY_DATA_DIR` are set and the data folder holds
  `selftest.marker`. The script itself is `desktop/shell/selftest/walkthrough.js`.

## What it covers

Dashboard, patch notes, the file editor (colouring, layer alignment, find, warning before saving a broken file, saving),
game settings (defaults, refusing a bad port, saving), plugin details and turning a plugin off and on, a world backup,
and the disk size.

## What it does not cover

Starting a server, the console, creating or importing a server, downloads, plugin install and update, restores, setup,
tray, closing and quitting, file pickers, Discord, and the app updating itself.

Every release runs it on Windows, macOS (arm64 and Intel) and Linux, after the screen tests, backend tests, build and
start check (`.github/workflows/rust.yml`).
