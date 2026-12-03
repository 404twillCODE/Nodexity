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
| `build.sh [SOURCE]` | Unit tests, screens, AppImage, smoke check, self-test ([SELFTEST.md](SELFTEST.md)). |
| `ui-test.sh` | Runs a driver against the AppImage on a private Xvfb with a throwaway home, openbox and a tray. `DRV=ui-drive.mjs` (default): every screen, a real Paper server, tray, quitting. `DRV=ui-worlds.mjs`: worlds, plugin updates, version pickers, quitting during a large restore. `DRV=ui-editor.mjs`: the text editor (colours compared pixel by pixel with the text box), game settings, plugin details, disk size. `DRV=ui-damaged.mjs`: the screen for an unreadable `servers.json`. `DRV=ui-update.mjs`: the AppImage updates itself from a local feed, with FUSE and without. `TLANG` sets the locale. |
| `all.sh [SOURCE]` | All of the above. |
| `cleanup.sh` | Deletes what the scripts created. |

The build uses at most 6 jobs, and builds and tests run at low priority (`nice` 10). Test servers use 1 GB.

`ui-drive.mjs` and `ui-worlds.mjs` download Paper and a plugin. The drivers use local ports 4555 and 4556 and end every process
named `nodexity`, so do not run them where a real Nodexity is open.

From Windows, in PowerShell (not Git Bash):

```powershell
wsl -d Ubuntu -u root --exec /bin/bash /mnt/c/path/to/Nodexity/tests/linux/all.sh /mnt/c/path/to/Nodexity
```

Never use WSLg's visible display: a WSLg window makes Windows play sounds. The scripts always use their own Xvfb.
Build in the Linux filesystem (the scripts use `/opt`).

## Last result: 0.6.0, Ubuntu 26.04 in WSL, Xvfb, `en_US.UTF-8`

Screen and update checks of the released commit `04e47dc`: `ui-update.mjs` passes all 6 steps (the AppImage updates
itself from a local feed with FUSE and without; a bad checksum is refused) and `ui-damaged.mjs` all 9 (an unreadable
`servers.json` is reported on screen with its path and reason, is never overwritten, and works again once repaired).

On `41088b2` with the 0.6.0 version, passed: unit tests, AppImage build, smoke check, self-test, all 39 steps of `ui-drive.mjs`, all 28 of `ui-worlds.mjs`
and all 38 of `ui-editor.mjs`. In the editor the coloured text is exactly under the text box's own text (0 pixels
differ) in the Files tab and the plugin CONFIG window, with long lines, tabs, CRLF, accents, Chinese and emoji, and
after adding, deleting and moving lines. In the CONFIG window the last line and CLOSE stay reachable, also in a small
window.

Also seen: on a line of very wide characters, typing at its end can leave the last character just out of view;
PageUp and PageDown scroll without moving the cursor; Ctrl+Z does nothing (a plain text box behaves the
same); files with CRLF line endings are saved with LF.

The update check uses a made-up newer version from a local feed, not the published release on GitHub.

Not run since 0.4.0: `LANG=C` (last passed on `6a0f5ff`).

Not tested: real desktops and Wayland, ARM64, other distros by hand, emoji and Chinese with proper fonts installed,
file dialogs, web links, start at login, Discord bot, mods, server backups, importing a server, Ctrl+C in a terminal,
tray Quit during a restore.
