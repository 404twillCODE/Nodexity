# Nodexity on Linux

Build, run and test the desktop app (`desktop/`) on Linux, including inside WSL. Only Ubuntu 26.04 x64 has been
tested (by an agent through VBoxManage in a VM, and in WSL); CI builds on Ubuntu 22.04.

## Build

```bash
sudo bash tests/linux/setup-ubuntu.sh
sudo bash tests/linux/build.sh "$PWD"
```

By hand: `(cd desktop/shared/interface && NO_COLOR=true trunk build --release)`, then in `desktop/shell`:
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
| `ui-test.sh` | Runs a driver against the AppImage on a private Xvfb with a throwaway home, openbox and a tray. `DRV=ui-drive.mjs` (default): every screen, a real Paper server, tray, quitting. `DRV=ui-worlds.mjs`: worlds, plugin updates, version pickers, quitting during a large restore. `DRV=ui-editor.mjs`: the text editor (colours compared pixel by pixel with the text box), game settings, plugin details, disk size. `DRV=ui-damaged.mjs`: the screen for an unreadable `servers.json`. `DRV=ui-update.mjs`: the AppImage updates itself from a local feed, with FUSE and without. `DRV=ui-typing.mjs`: the editor's undo and redo, page keys, line endings and very wide lines. `TLANG` sets the locale. |
| `ui-leftover.mjs` | `DRV=ui-leftover.mjs` with `ui-test.sh`: force-ends the test app under a running server, relaunches, presses Stop and checks the server saved. Downloads Paper. |
| `java-test.sh` | After `build.sh`: downloads Java inside the app and starts one Paper server per Java (`ui-java.mjs`). Not part of `all.sh`. |
| `javafail-test.sh` | After `build.sh`: Java downloads cut, stalled, unticked or interrupted, through its own local proxy (`ui-javafail.mjs`). Needs the internet. Not part of `all.sh`. |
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

## Java downloaded by Nodexity (after 0.6.0, not released), Ubuntu 26.04 in WSL, Xvfb

Built from `main` with commits `0a474c9` and `0d6819d`. `bash tests/linux/java-test.sh` hides the computer's own Java
(only for that run). It downloads about 195 MB of Java (590 MB unpacked) and four Paper servers.

Passed: unit tests, AppImage build, smoke check, self-test (9 steps), and:

- First run shows Java 8, 17, 21 and 25, all ticked; "Download Java (194 MB)" fetched all four (Eclipse Temurin, about
  20 seconds here), each runs, and Continue becomes available.
- Settings, Java shows all four downloaded and "Nothing to download".
- Paper 1.8.8, 1.17.1, 1.21.11 and 26.3 (1 GB, 127.0.0.1, one at a time) reached "Done", ran on Java 8, 17, 21 and 25
  from `<data>/runtimes` (`javaPath` in `servers.json` and the running process), and stopped cleanly.

Not tested: a failed or interrupted download, a download left halfway by closing the app, unticking versions, ARM64,
with the computer's own Java also present (it was hidden; a server may then use it instead of the downloaded one),
the "Get Java yourself" link, and the download screen on a real desktop.

## Real desktop: published 0.6.0 AppImage, Ubuntu 26.04.1 live session (GNOME, Wayland), VirtualBox

Done by an agent through VBoxManage (headless: screenshots, keyboard and mouse sent into the guest) in a VirtualBox VM: 4 CPUs, 6 GB, no 3D, no sound, 1280x800, booted
from the verified Ubuntu ISO and not installed. AppImage SHA256 as downloaded: `1da4e2ceaf418c5f0a7519febc61eabb80c982c4e749c494a00d65632032765a`.

Worked:

- Starts after `chmod +x`. The live system has `libfuse3` but no `libfuse2`; it ran anyway.
- Title bar drag, resize from the right edge, minimize and restore from the dock, maximize and un-maximize, Alt+F4.
- Files tab: opens and colours a `.yml`, EDIT, typing, SAVE (checked on disk).
- CHOOSE FOLDER (Import a server) opens the GTK folder picker and the chosen path arrives in the app. Import not run.
- With "Minimize to system tray" on: the close button hides to the tray, the icon shows in the top bar, its menu has
  Show Nodexity (window returns) and Quit (process and icon gone).

Problems seen:

- With "Minimize to system tray" on, the **minimize** button only minimizes to the dock; no tray icon. (Probably
  Wayland not telling the app it is minimized; not proven.)
- The first first-run setup screen (the only one reached) has no window buttons and cannot be dragged (dragging selects
  text). Alt+F4 closes it. The window code is shared, so this is probably not Linux-only.
- Without Java, Continue on that screen looks disabled (not clicked); 0.6.0 offers only "Get Java" and "Check again".
  Everything after setup was tested with a made-up data file that marks setup as done.
- Seen once: after minimizing with the app's button and restoring from the dock, the first click on maximize only
  highlighted the button and a second click maximized. Not rechecked the same way.
- The dock shows a generic gear named `nodexity`, not the app's icon (AppImage run without a desktop entry).
- Ctrl+Z does nothing in the editor.
- The app's picture often stayed old after a click (tabs, toggles, SAVE) for half a minute or more, until the pointer
  moved, although the action had been done. The terminal and the desktop in the same VM did not need that. Started
  with `WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1`, the few clicks tried (Settings, a tab, a
  toggle, maximize) showed within 25 seconds without moving the pointer. So it is probably the web view's drawing path
  with no 3D (the log has libEGL "failed to create dri2 screen" and "No 3D enabled"). Not known for real hardware;
  which of the two variables matters was not tried.

Then, with `default-jre-headless` (Java 25) and `nodejs` installed in the live system:

- The 0.6.0 self-test passed on the real desktop (all 9 steps).
- A vanilla 26.3 server (1 GB) was created through Create server with auto start, reached "Done", showed as Running with
  its usage, and Stop stopped it with no Java process left. The close button asked before closing; CANCEL kept the app
  open. (This run used the two `WEBKIT_DISABLE_*` variables above.)

Not done there: first-run setup past its first screen, with the folder pickers (the data file was made up to mark setup
as done), Get Java and web links, start at login, self-update, importing a server, closing the app with a server
running, the Java download added after 0.6.0 (tested in WSL only). Resizing: only the right edge was shown to work; the
left edge was only dragged inward at the minimum width, which shows nothing.

VM notes: with Hyper-V on, the first boot took about 25 minutes and the graphical screen stayed black until switching
to a text console and back (Ctrl+Alt+F3, then Ctrl+Alt+F2). Saving and resuming the VM state is quick, but after resuming the guest had no network until
`sudo nmcli networking off` and `on`. A later time that did not help; `VBoxManage controlvm nodexity-linux-test
setlinkstate1 off` and then `on` on the host did.

## Real desktop: `7ac7820` (window button fixes, not released), same VM

AppImage built in WSL (unit tests, smoke check and self-test passed there). First run with the computer's own Java
hidden.

Which `WEBKIT_*` variables were set differed per check (given below); no check was repeated under another set.

Worked:

- Default settings, first setup screen only: window buttons shown; maximize (restoring), dragging the restored window by
  the top strip, and close.
- Only `WEBKIT_DISABLE_DMABUF_RENDERER=1`: minimize on the first setup screen (tray option off) hid the window. Java
  download on first run: all four showed Downloaded, the Java card showed 25.0.5.1 and Continue became available.
- Both variables: after a restart the dashboard badge showed Java 25.0.5.1. Setup saved "Keep running in the tray" and
  Settings showed it on. The dashboard's minimize button hid the window to the tray (dock icon gone, tray icon shown,
  process still running). Tray "Show Nodexity" brought it back (second try; the first click only highlighted the item)
  and "Quit" ended it.

Not confirmed:

- Dragging the strip while maximized did nothing in the one attempt (not repeated).
- Restoring from the dock after the first-screen minimize was not seen: the click opened the dock menu.
- Setup steps 1 to 5 showed window buttons, but none were pressed or dragged there.

Problems seen (later: badge and wording changed in `9df47cf`, CPU measured further; see "Java badge fix" below):

- Right after downloading Java in first-run setup, the dashboard badge said "JAVA NOT FOUND" for over a minute, until a
  restart. From reading the code: `app.check_java()` runs only in `App::start` (`desktop/shared/interface/src/state.rs`), and the
  download on the setup screen rechecks only that screen. Probably the same on Windows and Mac (not tested). Whether a
  download from Settings refreshes the badge was not checked.
- Setup, "App preferences" says "Launch with Windows" on Linux (`desktop/shared/interface/src/setup/options.rs`).
- High CPU while idle on the first setup screen: `WebKitWebProcess` at 109% of one core (only
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`, Java still missing) and 127% (both variables, scan complete). Typed characters in
  another window were dropped while the app was running, also with it minimized normally (first run); the process had
  about 1:50 of CPU time roughly 100 s after launch, so the load was sustained. Hidden in the tray, the web process no longer appeared among
  the top processes. Not measured: default settings, the dashboard, real hardware with 3D.

Stale picture with only `WEBKIT_DISABLE_DMABUF_RENDERER=1`: not seen in that run. Scrolling the setup screen and the
Java download progress repainted without the pointer moving.

Not tested here (default settings: see "Tray with default settings" below): minimize to tray from a first-run screen (the option cannot be on before setup), start at login, ARM64.

## Java badge fix (`9df47cf`) and idle CPU, WSL, Xvfb 1400x900 window, no `WEBKIT_*` variables

AppImage built from `9df47cf` (unit tests, smoke check, self-test passed). Computer's own Java hidden, throwaway data,
driven by a one-off WebDriver script (not in the repo).

- Badge: first run, Java download (all four), setup finished without restarting: the dashboard said "JAVA 25.0.5.1" at
  once and 10 s later. Downloading or rechecking from Settings was not tested.
- "Launch at sign-in" wording was not looked at. From the code, the switch's own label (for screen readers) is still
  "Start with Windows" (`desktop/shared/interface/src/setup/options.rs`).
- Not repeated in the VM, where the stale badge was seen.

Idle CPU of `WebKitWebProcess`, percent of one core over 20 s. The only animation running on each screen was
`grid-drift` on `body::before` (`desktop/shared/interface/styles/index.css`: the background grid, moving 50 px every 120 s, forever).

| Screen | As shipped | `grid-drift` paused | Resumed |
|---|---|---|---|
| First setup (Java missing) | 219 | 0.1 | 221 |
| Dashboard (no servers) | 131 | 0.1 | 136 |
| Settings, General | 166 | 0.0 | 159 |

The app's own process went from about 3% to 0 to 0.1% too. Pausing every animation gave the same as pausing only
`grid-drift`. So that animation is the cause here, likely by making the whole window repaint (not measured). No `prefers-reduced-motion` rule covers `body::before`.
Measured in WSL only, not in the VM where the load was first seen. Xvfb and the VM have no 3D; the
cost on a computer with a graphics card, on Windows or on Mac was not measured.

## Tray with default settings, VM (build `7ac7820`)

No `WEBKIT_*` variables, tray option on: the dashboard's minimize button hid the window to the tray (process still
running), "Show Nodexity" restored it on the first click and "Quit" ended it.

## Idle CPU after `9f6ca23` (`grid-drift` now `steps(120)`)

`WebKitWebProcess`, percent of one core over 20 s, no `WEBKIT_*` variables.

WSL, same method as above (unit tests, smoke check, self-test passed on this build):

| Screen | Before (`9df47cf`) | `9f6ca23` | Animation paused |
|---|---|---|---|
| First setup (Java missing) | 219 | 4.4 to 4.9 | 0.1 |
| Dashboard (no servers) | 131 | 2.7 | 0.1 |
| Settings, General | 166 | 3.4 | 0.0 |

VM (Ubuntu 26.04.1, GNOME Wayland, 4 CPUs, no 3D, maximized window), sampled from a script after 100 s:

| Screen | `7ac7820` (smooth) | `9f6ca23`, two runs | `animation: none` |
|---|---|---|---|
| First setup (scan complete, Java present) | 181 | 73, 77 | 0 |
| Dashboard (no servers) | 178 | 63, 84 | 0 |

So the steps remove nearly all of the cost in WSL but not in the VM, where turning the animation off does. The
`animation: none` build was a throwaway copy of `9f6ca23` with that one CSS line changed, for this measurement only (not
committed). Why one step a second costs so much more in the VM was not investigated. Settings was not measured in the VM.
Not measured: a computer with 3D, Windows, Mac.

## Idle CPU after `0ddccd4` (no background drift on Linux), VM, default settings

Built in WSL (unit tests, smoke check, self-test passed). Same VM and script method as above; `WebKitWebProcess`,
percent of one core over 20 s.

| Screen | Sampled from | CPU |
|---|---|---|
| Settings, General | 100 s | 0 |
| Dashboard (no servers) | 100 s | 0 |
| First setup (scan complete, Java present), launch 1 | 100 s | 55 |
| First setup, launch 2 | 100 s, 180 s, 260 s | 0, 0, 6 |

The app's own process read 0 on the three launch-1 screens. First setup is quiet once the scan has finished. The 55 was
most likely the tail of the scan: in that launch it still showed "Detecting storage" about 65 s in and was complete by
about 90 s, and the scan screen has its own animations (`scan-breathe`, `desktop/shared/interface/styles/SetupView.css`). That was not
measured directly. The 6 in the last sample is unexplained. First setup with Java missing was not measured in the VM.

## Retest before the next release (`1e5d6ed`): WSL with Xvfb, and the VM

Unit tests, smoke check, self-test passed. `ui-drive` 39 passed, `ui-worlds` 28, `ui-editor` 38 (after its CRLF
expectation was updated: a CRLF file is now saved with CRLF).

### Editor (`ui-typing`, WebKit)

Passed: Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z in steps; undo of delete, cut, paste and Replace All; history does not cross files
or a cancelled edit; PageUp/PageDown with and without Shift, also while reading; CRLF files stay CRLF and LF stay LF.

Problems:
- A line of very wide characters: after typing at its end, the last character and the cursor are just past the right
  edge. An ordinary 3300-character line is fine. Cause not confirmed.
- Ctrl+Z straight after pressing REPLACE ALL does nothing until the text is clicked again (focus is on the button).

### Java downloads that go wrong (`javafail-test.sh`)

Passed, nothing half-installed and a retry worked each time: one version unticked; network cut mid-download; process
killed mid-download and while unpacking; window closed mid-download. Leftover `.downloading-*` folders were removed on
the next launch.

Seen:
- A download that stalls without disconnecting stayed on "Downloading" for the 180 s watched, with no way to cancel and
  Continue disabled (the code allows 3 hours).
- "Check again" does not clear a row's earlier download error.

### Stale picture in the VM: still happens

Ten clicks (tabs, one switch, Servers, Create server), picture taken with the pointer still, then after moving it.

| Run | Wait | Pictures that changed only after the pointer moved |
|---|---|---|
| Default settings, 1 | 20 s | opening Settings; opening Create server |
| Default settings, 2 | 40 s | clicking SERVERS |
| `WEBKIT_DISABLE_DMABUF_RENDERER=1`, 1 | 20 s | none |
| `WEBKIT_DISABLE_DMABUF_RENDERER=1`, 2 | 20 s | opening Create server |

**`WEBKIT_DISABLE_DMABUF_RENDERER=1` alone does not fix it** (checked that the web process had the variable). In its
second run a switch click also brought up the boot screen. That is not counted: turning "Show boot sequence" on replays
the boot animation at once (`desktop/shared/interface/src/app.rs`), so it says nothing certain about repainting.
Some switch and sidebar clicks in these runs showed no change at all; whether the click or the repaint was lost is not
known. Four switch clicks in a row (variable set) each repainted within 20 s.

### The two second-click oddities (default settings)

- Tray "Show Nodexity": one click was enough, twice out of two.
- Maximize after restoring from the tray: one click was enough, twice out of two. The first time the picture did not
  change until the pointer moved, so the earlier report was probably the stale picture, not a lost click.
- The window made by "restore down" is larger than the 1280x800 screen, so its minimize, maximize and close buttons
  are off screen. Super+Up brought it back; one double-click on the title bar did not.

## Retest of the fixes (`35154c8`): WSL with Xvfb, and the VM (headless)

Unit tests, smoke check, self-test passed. `ui-drive`, `ui-worlds`, `ui-editor`, `ui-typing`, `javafail-test.sh`: all
steps passed (`ui-typing` after a mistake in the test itself was fixed).

- Editor: Ctrl+Z works straight after REPLACE ALL; the end of a very wide line is visible.
- Java: a silent connection gave up after 60 s with a message; "Stop download" stopped in about 0.2 s, also while
  silent; "Check again" cleared the row errors; retries worked and nothing half-installed was left.
- VM 1280x800: the window starts filling the screen, which looks the same as before the fix. "Restore down" now leaves the title buttons on screen, but the
  window sits shifted left: its left edge is under the dock and off screen. Maximize puts it back.

### Stale picture: no variable tested fixes it

Same ten clicks, 20 s wait. Counted: pictures that changed in more than a scrollbar after the pointer moved.

| Variables | Runs, stale of 10 |
|---|---|
| `WEBKIT_DISABLE_COMPOSITING_MODE=1` | 1, 2, 0 |
| Both that and `WEBKIT_DISABLE_DMABUF_RENDERER=1` | 1, 1 |

The switch clicks are left out of the count, because turning "Show boot sequence" on replays the boot animation at once
(probably not intended) and the animation was sometimes still on screen 20 s later.

Variables checked in the web process: the second and third compositing-only runs (one process: the third was meant to
use both, but the app had not restarted), and both runs with both variables. The first compositing-only run was not
checked.

This VM has no 3D, yet `/dev/dri` holds `card1` and `renderD128` (driver `vmwgfx`), so their presence does not tell it
apart. The app's log does: `libEGL warning: egl: failed to create dri2 screen` (5), `DRI2: failed to create screen` (4),
`failed to get driver name for fd -1` (2), `MESA-LOADER: failed to retrieve device information` (1), and
`MESA: error: ZINK: failed to choose pdev` (1). A machine with working 3D was not available to compare.

### Windows on the Windows desktop

`build.sh` used to run its smoke check and self-test with WSL's own display still set, and the windows appeared on the
Windows desktop (seen in `/mnt/wslg/weston.log`). It now removes that display; the log showed no window after the fix.
Start the VM with `--type headless`.

## Two questions before release (`4ad03b1`)

`4ad03b1`: unit tests, smoke and self-test (9 steps) passed in WSL with Xvfb. No WSLg windows.

### Stale picture: a control app is stale too

A plain Python Gtk3 + WebKit2 4.1 window (WebKitGTK 2.52.3, no Tauri or Nodexity code; undecorated, maximized, buttons
at the same places, short fade-in) ran the same 10-click screenshot test in the same VM, three times: 5 of 30 clicks left
a stale picture until the pointer moved. Nodexity with default settings had 2 of 10 and 1 of 10 earlier.
So this comes from the VM with WebKitGTK, not from Nodexity's code. Limits: the control is WebKitGTK too (no
non-WebKit app was tried); Epiphany is not installed and Help (yelp, GTK4) was not used; a build was running on the PC
during part of the control runs. A real PC has not been tried.

### "Restore down" left edge off screen

VM screen 1280x800, usable 1214x768 (dock 66 px, top bar 32 px). All in throwaway builds, no app code committed.

Why `fit()` in `desktop/shell/src/window.rs` does nothing here: when it runs (window still hidden), `current_monitor()` and
`primary_monitor()` both return none. `available_monitors()`, called on the same built window, does return the screen
(1280x800). Later,
`current_monitor()` works but gives the work area as the whole 1280x800. GNOME maximizes the window by itself.

- 95% inside the real `fit()`: no change (it returns early).
- Resizing to 1152x720 a few seconds after the window appears: restore down is 1152x720 but the left edge is still at -27.
- Size and minimum size set **when the window is created** (window starts maximized in every case), then restore down:

| Created at | Restored window (screenshot) | Fully on screen |
| --- | --- | --- |
| 1100x680 | x 123 to 1223, y 76 to 756 | yes |
| 1150x720 | x 98 to 1248, y 56 to 776 | yes |
| 1216x760 (95% of screen) | about x 65 to 1265, y 36 to 785 (about 1200x750) | borderline: touches the dock; came out smaller than asked, and the log of this run was not read |
| 1400x900 (current) | 1200 wide, left edge -27 | no |

Sizes that were honoured exactly and stayed on screen: 1100x680 and 1150x720. At both, the "Create server" button and
the Java badge on the server list wrap to two lines.

Suggestion: when the screen is smaller than 1400x900, take it from `available_monitors()` and create the window at about
90% (1152x720 here), with the minimum size no bigger than that. The minimum has to come down too: it is 1200 wide now,
close to the whole usable width. Not tested: calling `set_size` from `fit()` before the window is shown (only the
builder's size was), asking the app for the monitors before the window is built, other screen sizes, Windows and Mac.

## Smaller window on small screens (`ce18840`): works

- WSL: unit tests (core, UI), smoke and self-test (9 steps) passed. No WSLg window.
- Xvfb, without `NODEXITY_TEST_WINDOW`, window size read with `xwininfo`, with openbox and with no window manager:
  1920x1080 gives 1400x900; 1280x800 gives 1100x680.
- VM (GNOME Wayland, 1280x800, headless): opens maximized; "restore down" gives 1100x680 at x 123 to 1223, y 76 to
  756 (screenshot), so the whole window and its title buttons are on screen. This confirms the monitor can be asked
  for before the window is built there.
- At 1100 wide the "Create server" button and the Java badge on the server list wrap to two lines.
- Not tested: other screen sizes, scaling above 100%, more than one screen, a real PC.

## Stop on a server left over from a force-ended app (`264b217`): saves, works

WSL, Xvfb, throwaway data, one real Paper 1.21.11 server with 1 GB on 127.0.0.1 (`ui-leftover.mjs`):

- Server running, then `kill -9` on the test app only: Java stayed alive and kept running.
- After relaunch the status was RUNNING and the Stop button was there.
- Stop: Java was gone after 1.6 s, status STOPPED, port free, and `logs/latest.log` gained "Stopping server",
  "Saving players", "Saving worlds" and "All dimensions are saved".
- Unit tests (core, UI), smoke and self-test (9 steps) passed. No WSLg window, nothing left running.
- Not tested: a server too slow to save within the time limit (the forced kill after it), a world with players or
  many loaded chunks.

## Full run: `144d360` and `5f176ea`, VM (headless) and WSL

By an agent through VBoxManage. `5f176ea` (origin/main plus two CSS fixes made in this run) was built from a clean clone in WSL: unit tests,
Java download test, AppImage, smoke and self-test (9 steps) all passed. Run in the VM on empty data folders. Pictures were looked at after
nudging the pointer (the VM does not repaint until it moves).

Seen on `5f176ea` (full app): first run, tour stepped through with Enter, 9 steps, ends on Home (pictures of steps 1, 4, 6 and 9 and of Home were looked at, the others only advanced), main window closed with default settings leaves no nodexity
process, also with an ARK part window open (the part window goes with it), closing a part window with its own button leaves the main window,
idle CPU (below).

Seen only on `144d360` (full app, before the CSS fixes): Minecraft server create, start and stop, Settings, Discord, Tunnels, ARK page and
dock, Minecraft and Play part windows (one each, no duplicates, restore on screen, minimize and reopen), no scrollbars, logo looks
transparent, tray with "Minimize to system tray" on (closing keeps the process, tray icon menu has Show Nodexity and Quit, both work),
Start page set to ARK opened on ARK after relaunch. ARK-only build (`--no-default-features --features ark`) at `144d360`: no Minecraft
first-run, tour of 7 steps naming ARK only, Home has only the ARK card, rail without Minecraft or Play. No ARK-only build of `5f176ea` was run.

Found and fixed: on the ARK page the compositor thread used 25-55% of a core in the VM (pulsing lava, gliding bird). On Linux the lava now
keeps a fixed glow and the glider is hidden (`[data-linux]` rules in Ark.css). Checked on an ARK-only build with the first variant of the fix
(compositor idle except one 19% blip) and on the full app at `5f176ea` (ARK page, web process 5.2%, shell 0.3%).

Idle CPU is not settled. Home, same VM: web process 0.1% at `144d360` (earlier script, not kept), 9.8% (shell 0.4%) at `5f176ea` about 90 s after launch,
and 30.8% (shell 18.2%) at `5f176ea` with the tour card still open and a first server being prepared. The recorded baseline above (`0ddccd4`) is
0 on the dashboard after 100 s, so 9.8% does not match it; the same page showed a 55 launch-1 tail in that run, so a startup tail is possible, but
it was not shown. The two builds differ only in the ARK CSS. Needs a repeat on Home, tour finished, 3 minutes untouched. Treat idle CPU as open.

Out of memory, seen once: a first run that kept "Create my first server" on (the detection screen said 3 GB available, setup still defaulted
to 4 GB, the VM has 5.9 GB and no swap; the live session also keeps files in RAM, "shared" was 1.7 GB afterwards) started Java
at 2.5 GB, the desktop froze for about 4 minutes, then the kernel killed Java and the app (GNOME: "Application Stopped"). The VM is small, but setup offered more memory
than the machine reported free, and the machine froze instead of warning. Whether to change that default is open (all platforms). GNOME's "nodexity is not
responding" appeared twice earlier after first runs (once after the Minecraft card click, once on the first tour step of the ARK-only
build); Wait made it recover. Cause not found: the ARK-only hit had no Java running, so memory pressure does not explain it; it was not seen again on `5f176ea` (the "Skip tour" then card path was not validly tried there: a log window covered the clicks). I read the shell's commands
that run on the main thread and found nothing slow in them. WebKit memory grew 693 to 798 MB in two minutes in an earlier run, unexplained.
Cosmetic: the pop-out button on a Home card overlaps the word "Open"; the Discord page title overlaps the moon.

Not tested: tab animations (not attempted, not even under Xvfb), part windows on a second screen, real graphics hardware, Mac.
Seen in ARK-only pictures, not followed up: Settings still lists "Server defaults", "Console" and "Java" tabs, and the rail Home button shows the Minecraft grass block.

## Job run: `d49b2b3` and `ea24ccc`, VM (16 GB, 8 CPUs, no disk) and WSL

Seen on `d49b2b3` (VM, fresh data folder, full build) unless it says `ea24ccc`.

**VM setup (no disk, nothing survives a reboot, by design)**
1. VirtualBox VM `nodexity-linux-test`: 8 CPUs, 16 GB RAM, no hard disk, Ubuntu 26.04.1 desktop ISO in the drive, start it headless (`VBoxManage startvm nodexity-linux-test --type headless`). Boot takes about 5 minutes. Close the "Welcome to Ubuntu" installer window with its X. Never press Install.
2. Host: `VBoxManage sharedfolder add nodexity-linux-test --name nx --hostpath <folder with the AppImage and tests/linux/vm/*.sh> --transient` (must be redone after every power-off).
3. Guest (Alt+F2, or a terminal): `sudo mkdir -p /mnt/nx; sudo mount -t vboxsf -o uid=1000,gid=1000 nx /mnt/nx`, then copy the AppImage to `Full.AppImage` in that folder and run `bash /mnt/nx/run.sh` (wipes the app's data folder, starts the app and logs to `/mnt/nx/out/full.log`).
4. In the app: first-run setup downloads its own Java (about 200 MB, fine). Measuring: `sample.sh LABEL SECONDS` (per-thread CPU), `proc.sh LABEL` (per-process CPU, 30 s), `snap.sh LABEL` (memory, top processes, ports), `stopchk.sh` (any Java left, last log lines). They write to `/mnt/nx/out/`.
5. If the VM has no network after a resume or boot, run `nmcli networking off; nmcli networking on` in the guest. The AppImage is the one built by `tests/linux/build.sh` (`/opt/nodexity-rust-target/release/bundle/appimage/` in WSL), copied to the share as `Full.AppImage`.
6. The root of the live session is a RAM overlay of 8 GB, so server files also use RAM.

**Results**
- First run, Skip tour, card clicks, first server created, with 1 GB: works (`d49b2b3`). Server `paper1` reached "Done (24 s)" in its own log and "Ready to join" in the app.
- Two real Paper servers (version 26.3 downloaded by the app, 1 GB each, ports 25565 and 25566, port 25566 chosen automatically): both reached "Done" (24 s and 50 s, the second while the first was busy), both listened, ran about 8 minutes, stopped with the Stop button, chunks saved, no Java process left, ports free (`d49b2b3`, again with `ea24ccc`: started, stopped, no Java left).
- Memory with both running: each Java process about 1.5 to 1.7 GB resident for a 1 GB heap, the web view about 0.9 GB, the app 0.2 GB, the desktop 0.4 GB; `free` showed about 9 GB still available of 16 GB. Java CPU about 4 to 12% of one core each once started (the start itself uses more).
- Idle CPU on Home, no server running, about 2 minutes after start (`ea24ccc`, one 30 s reading): nothing above 1% in any process. Home with both servers running (`ea24ccc`): two readings that disagree: the per-thread sampler gave about 5% of one core over 40 s (one-second web view spikes of about 98% roughly every 20 s, but that run took 78 s of wall time, so the guest may have stalled), a per-process 30 s reading gave about 52%. Not settled; cause not found.
- Server page (Overview with the console) with two servers running: web view about 160% of one core on `d49b2b3`, about 104% on `ea24ccc` (one sample each, the console was scrolling). Still high in the VM (no 3D there, so drawing is on the CPU). Not measured on a real PC in this run. What runs on that page was not found. The `/list` lines (see below) may be part of it: not tested.
- Change in `ea24ccc` (not proven to be the cause): under `data-linux`, the fireflies (and ARK embers) are hidden and the floating icon and beating dots stand still. Reason: on the "Your servers" page with one server running (`d49b2b3`, 60 s) the compositor thread averaged 23.6% of one core. After the change that page was not sampled per thread again, and no running-server picture of `ea24ccc` was checked for the fireflies. The selectors match the markup (`.scene` contains `.fireflies`, `.ark-scene` has class `scene`).
- Seen working on `ea24ccc` in the VM: ARK page (empty state, picture), Tunnels page, Discord page, Settings with its tabs (General, Server defaults, Console, Java, Developer, About), switching between Minecraft and ARK in the dock. Pictures were looked at. Only the General Settings tab was opened; the Start page choice was not changed. paper2's console showed a Java stack trace at 20:09 on `ea24ccc` (picture only); its log was not read, so a clean start on `ea24ccc` is not confirmed.
- WSL with Xvfb on `ea24ccc`: core tests, UI tests, Java download test, smoke, self-test (9 steps) all pass.
- The console shows a `/list` line from Essentials every few seconds. The app sends `list` to read the player count. Whether it costs CPU was not tested. Not changed.

**Not reproduced, not done**
- "nodexity is not responding": not seen in this run (first run, Skip tour and card clicks, both servers, page switching, in a 8-CPU VM). Earlier sightings were in a small (6 GB) VM that ran out of memory. Not proven either way. The sampler files that would show main-thread stalls in the first run were deleted before they were checked for stalls.
- NOT DONE this run: ARK-only build (Settings tabs hidden by `d49b2b3`, rail icon), Minecraft and Play part windows, a second screen, tab animations, scrollbars, logo on a real desktop, the pop-out button against "Open", the Discord title against the moon, WebKit memory growth over hours. No Play instance was created.

**Is the VM powerful enough?** Yes for a couple of small servers: two 1 GB Paper servers ran with about 9 GB still available and the 8 CPUs mostly idle. For real play, give the VM 12 to 16 GB RAM (each server's heap plus about 0.5 GB for Java itself, plus 2 GB for the app and desktop), 4 to 8 CPUs, and a real virtual disk of 60 GB or more (worlds and downloads). With no disk the 8 GB RAM overlay is the limit and everything is lost at shutdown.

## Job run 2: `c5a0e4c`, `01b988b`, `e3a557f`, WSL with Xvfb (the VM was stopped at the user's request before its after-numbers)

**Running-server CPU (found by experiment, fixed in `01b988b`)**
- Harness: `tests/linux/ui-prof.mjs` (`DRV=ui-prof.mjs bash tests/linux/ui-test.sh`): two 1 GB Paper servers running, settles 25 s on each server tab and on Home, then measures the web view over 15 s (CPU, timers, DOM changes, running animations, main-thread stalls over 100 ms).
- Cause: the pulsing 6 px status dot (`.pulse`, shown on the Advanced tab) under software drawing (no GPU). Before: Advanced tab 775 to 854% of one core. After (`data-linux` rule, animation off): 22%. Timers, polling, the `/list` poll and the console are not the cause (0 stalls over 100 ms, few DOM changes). Windows and Mac are unchanged (the rule only applies under `data-linux`).
- After, same harness, one 60 s reading per tab (`SECS=60`): Overview 23%, Console 0%, Files 0%, Plugins 0%, Worlds 0%, Game settings 0%, Advanced 14% (a 15 s reading gave 22%). Home with both servers running, four 60 s readings in a row (`HOMEN=4`): 0%, 0%, 0%, 0%. Home with no server: 6%. WSL, not the VM. The Overview 23% is steady (about 26 page updates per reading from the live uptime and player numbers); not looked into further.
- Opening a server page still has a short drawing burst (about 10 s, about 240%) that none of the tested CSS switches removed. Not fixed.
- NOT done: the VM before/after in the same setup. The user stopped all VM work, so the VM's earlier ~68% on Overview (before) has no after-number. Real-GPU machines are not measured.

**`/list` lines** (`c5a0e4c`): the app's own player-count poll echoed `/list` into the console. The app now hides that echo only while its own poll is waiting for the answer (unit test `knows_the_echo_of_its_own_list`). Only the unit test proves this. The harness servers have no Essentials, so no echo line ever appeared (0 in the server log, 0 in the console) and the filter was never exercised end to end. Older echo lines already in `latest.log` are still shown when a console is opened (the history comes straight from the log file); not changed.

**paper2's stack trace**: not reproduced. The original log was deleted before it could be read. A restart of a Paper server in the harness gives 47 lines, only WARN lines (running as root, "behind latest release"), no Exception. So it is not shown to be an app bug, a port clash or a world lock; it is unknown.

**"Not responding"**: read the shell (`desktop/shell/src/main.rs`): heavy commands are `(async)`; no blocking file or process work found on the main thread at start or on card clicks. Not reproduced. A plausible but unproven factor is the drawing burst above on software drawing.

**Layout and settings** (`tests/linux/ui-layout.mjs`, build `e3a557f`, WSL): PASS pop-out button no longer covers "Open" (moved to the card's bottom corner), Discord title clears the moon at 1280x800 and 1000x700, no scrollbars on Home, Discord, Settings, Settings tabs all open, tab change animations, Start page opens on the chosen page after a restart, no script errors. (The Start page check first failed only because the first-run tour takes over on a fresh install and the harness had not marked it done.)

**Part windows** (`ui-parts.mjs`, `e3a557f`): PASS. Play, ARK and Minecraft each open one window, a second open does not duplicate, all three alongside the main window, no page errors.

**ARK-only build** (`ui-ark.mjs`, built from `e3a557f` with `--no-default-features --features ark`): PASS in WSL. Rail has Home, New, ARK, Tunnels, Discord, Settings (no Minecraft servers, no Play). Settings tabs are General, Developer, About (Server defaults, Console, Java hidden). The tour says it runs ARK servers. No script errors. The picture of Settings was looked at. Tunnels is still in the rail (not changed). In the picture the Home button of the ARK-only build shows a Minecraft block icon (not changed, to be decided). Rebuild with `tests/linux/arkbuild.sh` after `tests/linux/build.sh` (it replaces the bundle folder, so copy the full AppImage back before running other tests). The test seeds `tourDone` and closes "What's new".

**Not tested**: the VM for these builds, a second screen, a real GPU, Mac, WebKit memory over hours, Play launcher animation cost, the logo on a real desktop.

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

Not tested in WSL: real desktops and Wayland (see above), ARM64, other distros by hand, emoji and Chinese with proper fonts installed,
file dialogs, web links, start at login, Discord bot, mods, server backups, importing a server, Ctrl+C in a terminal,
tray Quit during a restore.
