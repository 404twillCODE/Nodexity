# Nodexity on Linux

How to build, run and test the Nodexity desktop app (`App/Minecraft`) on Linux,
including inside WSL on a Windows PC.

Status (December 2026, commit `2789a41`): the app builds as an AppImage and as an
unpacked folder on Ubuntu 26.04 (x64), starts, reaches the first-run screen
("Welcome to Nodexity", system scan all "Done"), keeps running, and quits cleanly
on SIGTERM. Nothing past the first-run screen has been tested on Linux yet.

## Prerequisites

- Ubuntu x64. Only Ubuntu 26.04 has been tested. Older releases (22.04, 24.04) ship
  a Node older than 20 in apt, so install Node 20+ from nodejs.org or NodeSource first;
  `setup-ubuntu.sh` stops with an error if it ends up with Node under 20.
- Node.js 20 or newer and npm.
- Electron runtime libraries: `libnss3 libgtk-3-0 libgbm1 libasound2 libxss1 libxtst6` and friends.
- `libfuse2` to run the AppImage directly (or set `APPIMAGE_EXTRACT_AND_RUN=1`).
- Java 21 (`openjdk-21-jre-headless`) to run Minecraft servers.
- For headless tests only: `xvfb xdotool imagemagick x11-xserver-utils`.

`tests/linux/setup-ubuntu.sh` installs all of these with apt (run as root).
Other distros should work but package names differ.

## Build

```bash
cd App/Minecraft
npm ci
npx vite build
npx electron-builder --linux AppImage dir --x64 --publish never \
  -c.linux.artifactName=Nodexity.AppImage -c.linux.category=Game
```

Output in `App/Minecraft/release/`:

- `Nodexity.AppImage`: single-file app (about 105 MB).
- `linux-unpacked/nodexity-desktop`: the same app as a folder; the executable is
  named after `package.json`'s `name`, not "Nodexity".

The file name is fixed to `Nodexity.AppImage` (no version in it) so that release
download links stay the same across versions, like `Nodexity.exe` on Windows.
`electron-builder.json` has no `linux` section yet, so the name and category are
passed on the command line. Moving them into the config is a suggested follow-up
(see Known problems).

`npm run dev` / an unpackaged `electron .` loads `http://localhost:3000`
(`isDev = !app.isPackaged`), so always test the packaged build.

## Run

```bash
chmod +x Nodexity.AppImage
./Nodexity.AppImage
```

Data lives in `~/.nodexity` (servers, config, and Electron's own data in
`~/.nodexity/_app`). To try the app without touching real data, give it a
throwaway home: `HOME=$(mktemp -d) ./Nodexity.AppImage`. The committed
`config.js` does not read `NODEXITY_DATA_DIR`; the test scripts set it anyway
for newer versions that do.

Running as root needs `--no-sandbox` (Electron refuses otherwise). The test
scripts launch as a normal user (`nodexitytest`) so the sandbox stays on.

## Test scripts (`tests/linux/`)

All scripts are bash and meant to run as root on Ubuntu (they use apt and
create a test user). They only work with committed files: `build.sh` clones the
source, so uncommitted changes in your checkout are not built.

| Script | What it does |
|---|---|
| `setup-ubuntu.sh` | apt-installs Node, Electron libraries, libfuse2, Xvfb, xdotool, ImageMagick, Java 21; creates user `nodexitytest`. Safe to rerun. |
| `build.sh [SOURCE] [WORKDIR]` | Clones SOURCE (git URL or local repo path, default GitHub) into `WORKDIR/repo` (default `/opt/nodexity-linux-test`), runs `npm ci`, `vite build`, and electron-builder for AppImage + dir. |
| `launch-xvfb.sh [APP] [OUTDIR]` | Starts APP (the `linux-unpacked` folder or the `.AppImage`) on a private Xvfb display with a throwaway HOME, `--mute-audio`, no PulseAudio, bell off. Checks it is running and has a visible "Nodexity" window after `WAIT` s (default 20) and still running `ALIVE` s later (default 20), saves `screen-1.png`/`screen-2.png` and `app.log` to OUTDIR, sends SIGTERM to the Electron main process, checks it exits within 20 s with no leftover processes, then deletes the throwaway HOME. Exit code 0 = all checks passed. |
| `all.sh [SOURCE]` | setup, build, launch both the folder and the AppImage. Prints `RESULT: ...`. Does not run the self-test yet. |
| `cleanup.sh` | Deletes `/opt/nodexity-linux-test`, leftover throwaway homes and the `nodexitytest` user. |

The screenshot shows a 1600x1000 virtual screen with the 1400x900 app window.
Look at `screen-2.png` to see what the app showed.

### On a Linux machine

```bash
sudo bash tests/linux/all.sh "$PWD"
```

### On Windows, in WSL

Run from PowerShell (not Git Bash). Each `wsl` call may start a fresh distro
instance, so `/tmp` is not kept between calls; the scripts keep their build in
`/opt/nodexity-linux-test` and rebuild what they need.

```powershell
wsl --install -d Ubuntu --no-launch
```

```powershell
wsl -d Ubuntu -u root --exec /bin/bash /mnt/c/Developer/Personal/Programs/Nodexity/tests/linux/all.sh /mnt/c/Developer/Personal/Programs/Nodexity
```

```powershell
wsl -d Ubuntu -u root --exec /bin/bash /mnt/c/Developer/Personal/Programs/Nodexity/tests/linux/cleanup.sh
```

Never start the app on WSLg's visible display (`DISPLAY=:0`): a WSLg window makes
Windows play sounds. `launch-xvfb.sh` always uses its own Xvfb display (`:90` and up).
Build inside the Linux filesystem (the scripts use `/opt`), not on `/mnt/c`:
`npm ci` on `/mnt/c` is slow and Windows `node_modules` do not work on Linux.
Under WSL the Windows `PATH` is appended, so `npm` may resolve to the Windows one;
the scripts reset `PATH` to Linux directories only.

## Known problems

App and packaging issues seen on Linux (not fixed; app code was left unchanged):

1. `electron-builder.json` has no `linux` section: no target, no artifact name, no
   icon. The AppImage uses the default Electron icon ("default Electron icon is used,
   reason=application icon is not set"). Suggested config:
   `"linux": { "target": [{"target": "AppImage", "arch": ["x64"]}], "icon": "logo/icon.png", "category": "Game", "artifactName": "Nodexity.AppImage" }`.
2. `package.json` has no `author` (electron-builder warns "author is missed in the
   package.json"); a `.deb` target would need it plus a `maintainer`.
3. There is no `build:linux` npm script (only `build:win`/`build:exe`).
4. The Linux executable is called `nodexity-desktop`, and the process name, icon
   name and `.desktop` file use that name (the window title is "Nodexity") (set `executableName` in the linux config to change it).
5. `config.js` (committed version) ignores `NODEXITY_DATA_DIR`, so the only way to
   isolate test data is a throwaway `HOME`.

Harmless log noise under Xvfb/WSL (the app still works):

- `Failed to connect to the bus` (no D-Bus session in a headless shell).
- `Exiting GPU process due to errors during initialization` and
  `dri3 extension not supported` (no GPU in Xvfb; Chromium falls back to software).

## Not tested yet on Linux

- Anything past the first-run screen: creating a server, downloading Paper,
  starting/stopping a server with Java, plugins, console, Discord bot.
- Tray icon / minimize to tray (needs a desktop with a system tray).
- Wayland, real desktops (GNOME, KDE), ARM64, non-Ubuntu distros.
- Running the AppImage through FUSE (the scripts use `APPIMAGE_EXTRACT_AND_RUN=1`).
- Launching as root (`RUN_AS=root`, which adds `--no-sandbox`).
- The automated self-test (`App/Minecraft/selftest/`): not in the repo at the
  time of writing.
