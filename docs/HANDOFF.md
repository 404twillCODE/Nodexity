# Handoff: where Nodexity stands, and how the owner likes to work

Written 2026-12-09 for a Claude chat taking over on another PC. Read CLAUDE.md and NODEXITY-NOTES.md first; this adds what those do not say. Where this and the code disagree, trust the code and tell the owner.

## How the owner wants things done
- Plain words in every report. Say what passed, what failed, what was NOT tested. Never claim something works that you did not see work.
- Nothing goes live and nothing is released until the owner has tested it by hand on Windows (and maybe Mac). No version bump, no tag, no release. Push with `[skip ci]`. The website never goes live from here.
- Test Linux in WSL (Xvfb) for every change. Use the VirtualBox VM (headless, driven with VBoxManage, see LINUX.md) when a change touches windows, tray, rendering or placement, or before a release. The owner gave standing permission for VM tests.
- Everything should feel polished: every click, tab and panel animates, no scrollbars anywhere (hidden, wheel still scrolls), the logo has a transparent background, spacing is consistent across the Minecraft, Play (launcher) and ARK parts.
- Test with throwaway data folders and made-up data, never the owner's real Nodexity data. No sound. Close only processes you started. Never touch other programs on the machine you run on.
- No AI credit anywhere (no Co-Authored-By, no "Generated with").
- Test builds for the owner go to a private GitHub repo (`nodexity-test-builds`, pre-releases, newest 5 kept), never the public repo's releases.

## What was built (all on main)
- Three optional parts: Minecraft servers, Play (launcher), ARK. Cargo features `minecraft`, `launcher`, `ark` in `desktop/shell`; `app_parts` tells the UI; `App::part_on("minecraft"|"launcher"|"ark")` gates screens. A copy without Minecraft skips Minecraft setup, hides its Home card, rail, tour step, Start-page option and Settings tabs. The Minecraft code is still compiled in (hidden, not removed). There is no installer part picker yet.
- Separate windows: `open_part_window` (label `part-<part>`, URL `index.html?part=...`). One window per part, no duplicates. Placement: centred on another screen if there is one, otherwise nudged and kept on screen (`window.rs`, unit tested; not yet seen on real two screens).
- ARK has its own scenery with a dock (Tunnels, Discord, Settings) and a Minecraft switch instead of Back (hidden in part windows).
- Discord: one bot with an "Include ARK servers" toggle.
- Leptos note: a reactive closure that returns the same element type patches in place, so CSS entrance animations do not replay. Tabs use alternating animation names via `data-flip`.

## Test tooling
- `tests/selftest/run.mjs <exe>` = the 9-step click-through (needs a real logged-in desktop on Windows). `tests/ui/cdp.mjs` drives WebView2 over remote debugging. Use a fresh data folder and an unused remote-debugging port every run.
- Linux: `tests/linux/` (build.sh, ui drivers under Xvfb, `tests/linux/vm/` for the VM). Mac: MAC.md, MAC-TEST.md.

## Open problems (as of this note)
- Linux VM: the server page costs about 100% of a core with two servers running; cause unknown. Idle CPU on Home and the "not responding" dialog were not settled. A Java stack trace in a test server's console was not read. The app's own `/list` poll fills the console.
- Mac: build, unit tests and self-test pass; the real-click walkthrough (windows, menu, Dock, tray, Cmd keys, retina, dark mode) is NOT done. Java on the test Mac is 17 and MAC.md asks for 21: check what the app does.
- Windows: Microsoft sign-in, a real game launch and real SteamCMD for ARK were never tested. ARK was only tested against a fake SteamCMD and fake server.
- Playit: a session ran the owner's real installed playit for about 15 seconds; its "tunnel is running" detection is a guess at playit's wording.
- Launcher sign-in needs an Azure app registration (not done).
- Server pictures are stored in servers.json; decide before release.
- An untracked `rust/` folder is leftover in the owner's main checkout; delete it only with the owner's OK.
- Removing an unwanted contributor from history needs a force push: ask the owner first, never do it unasked.
- The website start-page screenshot goes stale if the ARK icon changes.

## Decisions already made
- First server on a small PC starts at half the memory (2 to 4 GB) after a 6 GB machine froze at 4 GB.
- Linux only: the ARK lava pulse, glider, fireflies and embers hold still (`[data-linux]` CSS) because the VM draws on the CPU.
- A fresh install no longer offers Paper versions without a stable build.
