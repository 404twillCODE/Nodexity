# Nodexity on Linux

Build, run and test the desktop app (`rust/`) on Linux, including inside WSL. Only Ubuntu 26.04 x64 has been
tested by hand; CI builds on Ubuntu 22.04.

## Build

```bash
sudo bash tests/linux/setup-ubuntu.sh
sudo bash tests/linux/build.sh "$PWD"
```

By hand: `(cd rust/ui && NO_COLOR=true trunk build --release)`, then in `rust/app`:
`APPIMAGE_EXTRACT_AND_RUN=1 npx --yes @tauri-apps/cli@2.13.0 build --bundles appimage -- --locked`.
CI renames the result to `Nodexity-linux-x86_64.AppImage` (installed apps look for that name).

## Run

`chmod +x Nodexity-linux-x86_64.AppImage`, then start it. Without FUSE, set `APPIMAGE_EXTRACT_AND_RUN=1`.
Data is in `~/.nodexity`; `NODEXITY_DATA_DIR` overrides it.

## Tests (`tests/linux/`)

Run as root. Only committed files are built.

| Script | What it does |
|---|---|
| `setup-ubuntu.sh` | Installs build and test packages, Rust, trunk. |
| `build.sh [SOURCE]` | Unit tests, screens, AppImage, smoke check. |
| `ui-test.sh` | Runs a driver against the AppImage on a private Xvfb with a throwaway home, openbox and a tray. `DRV=ui-drive.mjs` (default): every screen, a real Paper server, tray, quitting. `DRV=ui-update.mjs`: the AppImage updates itself from a local feed, with FUSE and without. `TLANG` sets the locale. |
| `all.sh [SOURCE]` | All of the above. |
| `cleanup.sh` | Deletes what the scripts created. |

`ui-drive.mjs` downloads Paper and a plugin. The drivers use local ports 4555 and 4556 and end every process
named `nodexity`, so do not run them where a real Nodexity is open.

From Windows, in PowerShell (not Git Bash):

```powershell
wsl -d Ubuntu -u root --exec /bin/bash /mnt/c/path/to/Nodexity/tests/linux/all.sh /mnt/c/path/to/Nodexity
```

Never use WSLg's visible display: a WSLg window makes Windows play sounds. The scripts always use their own Xvfb.
Build in the Linux filesystem (the scripts use `/opt`).

## Last result: commit `6a0f5ff` (0.4.0), Ubuntu 26.04 in WSL, Xvfb

All passed: unit tests, AppImage build, smoke check, all 40 screen steps in `en_US.UTF-8` and again in `LANG=C`,
and all 6 update checks. Covered: first-run setup, create, start, console, stop, restart, force stop, plugins,
world delete, text and NBT editing, game settings, memory, settings, close prompt, tray (show, quit), minimize to
tray, title bar, SIGTERM with a running server, delete server, reset setup, updates with FUSE and extract-and-run
(bad checksum refused).

No open Linux problems are known from these tests.

Not tested: real desktops and Wayland, ARM64, other distros by hand, file dialogs, web links, start at login,
Discord bot, mods, backups, importing a server, Ctrl+C in a terminal.
