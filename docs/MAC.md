# Nodexity on Mac

## Build and update

Prerequisites: macOS 13 or newer, Xcode command line tools, Rust (rustup, with the `wasm32-unknown-unknown` target),
trunk 0.21.14, Node 20, and Java 21 for real servers.

```bash
git pull --rebase origin main
(cd desktop/shared/interface && NO_COLOR=true trunk build --release)
(cd desktop/shell && npx --yes @tauri-apps/cli@2.13.0 build --bundles app,dmg -- --locked)
```

The app lands in `desktop/target/release/bundle/macos/Nodexity.app`. Release builds are made by GitHub Actions; installers
are named `Nodexity-mac-arm64.dmg/.zip` and `Nodexity-mac-x64.dmg/.zip`. The app is not signed by Apple, so the first
open of a download needs your approval in System Settings or right-click > Open.

Your data lives in `~/.nodexity`. Updating keeps it.

## Standing rules (same as every Nodexity chat)

- Work on `main` only, no other branches. `git fetch` and rebase before pushing. Never force push.
- No AI credit anywhere: no Co-Authored-By, no "Generated with" lines.
- Every app change gets a release: bump the version, add a section to `PATCH-NOTES.md` (newest first, plain words), push. Keep new releases working with older ones. Never rename an installer file that installed apps look for.
- Every change to the Windows app is also made for Linux and Mac in the same push. Say plainly what you could not test. Never claim something works that you did not see work.
- Never use git stash, reset or clean in a checkout another session works in. Commit only your own files.
- Use a throwaway data folder and made-up data. Never touch real data or an installed Nodexity.
- After a test by hand on a real Mac, update "Last version tested by hand" in README.md, website/app/software/page.tsx and .github/workflows/rust.yml.
- The Mac is for last-resort checks only: see [MAC-TEST.md](MAC-TEST.md). GitHub's computers run the rest.

## Hand test on a real Mac (commit 5801cc1, plus the part-window fix in 76445a7)

Mac mini/MacBook with an Apple M2 Pro, macOS 27.0.1, throwaway data folder, Java 17 installed on the Mac. What was seen on screen:

- `tests/mac-test.sh` passed (unit tests, screens, packaged app, self-test).
- First run: the scan found Java 17 and listed Java 8, 17, 21 and 25 per Minecraft version. Downloading Java 21 (46 MB) worked and was detected as 21.0.13.1. Real Paper 1.21.11 servers need Java 21, so the app is right to offer it; Java 17 on the Mac is not used for them.
- Setup wizard (5 steps), first Paper server created and started, Stop and Start again, console live, world saved on stop.
- Home, tour (steps 1 to 6 seen), Settings (all tabs), Discord, Tunnels and the ARK page all draw correctly. ARK says plainly there is no Mac server for either game.
- Own windows for Minecraft, Play and ARK: each opens once (a second click does not duplicate it), no Home button or tour inside, minimize works, closing one leaves the rest. They used to open exactly on top of each other; now each one is a step further (fixed).
- Quit from the menu and closing the main window (with a server running, tray off) both stop the server and quit; "Keep playing" keeps everything. With "Minimize to system tray" on, closing the main window hides it and leaves the part windows open.
- ARK-only copy (`--no-default-features --features ark,custom-protocol`): no Minecraft first run, Home shows only the ARK card, a 7-step ARK tour, Settings has only General, Developer and About. The Start page list was not opened on screen (the code lists Home and ARK servers only).
- Not seen: the tray icon itself (menu bar extra), Cmd+W / Cmd+M by keyboard, full screen, the Dock bounce, dark mode switch, the first-open security prompt of a downloaded build, two machines on one network.
- Known: the window has no red/yellow/green buttons; it uses Nodexity's own minimize, maximize and close buttons at the top right. The memory card can show "0 GB available" because the Mac counts memory it can reclaim as used.
