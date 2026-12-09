# Nodexity: working rules for Claude chats

Read [NODEXITY-NOTES.md](docs/NODEXITY-NOTES.md) first (stack, commands, known problems). The automated UI test is described in [SELFTEST.md](docs/SELFTEST.md). Linux: [LINUX.md](docs/LINUX.md). Mac: [MAC.md](docs/MAC.md) and [MAC-TEST.md](docs/MAC-TEST.md).

## Rules (every chat: Windows, Linux, Mac)
- Work on `main` only, no other branches. Always `git fetch` and rebase before pushing. Never force push.
- No AI credit anywhere: no Co-Authored-By, no "Generated with" lines, nothing naming Claude as author.
- Every app change gets a release: bump the version in `desktop/shell/tauri.conf.json`, both `desktop` `Cargo.toml` files and `desktop/shared/interface/Cargo.toml` (all the same; the release comes from `.github/workflows/rust.yml`), add a section to `PATCH-NOTES.md` (newest first, plain words), push. Small change = next patch, big change = next minor. After an update the app shows "What's new" once, and Settings has a Patch notes list. Keep new releases working with older ones. Never rename an installer file that installed apps look for (`Nodexity.exe` is one).
- Every change to the Windows app is also made for Linux and Mac in the same push. Test what you can, and say plainly what you could not test. Never claim something works that you did not see work.
- Never use git stash, reset or clean in a checkout another session is working in. Only one session writes to a set of files at a time. Commit only your own files.
- CI must build and test all three platforms and publish releases. Read CI results in the built-in browser pane (signed in to GitHub). Do not poll GitHub's anonymous API (60 requests/hour). The browser pane cannot download files.
- Tests use a throwaway data folder and made-up data, never real Nodexity data or an installed Nodexity. Visible test windows on this PC open on the 30-inch secondary monitor (1280x800 at Windows position 1600,-940), never the primary. No sound; never touch Windows audio devices. Close only processes you started.
- WSL (Linux tests): run as `wsl -d Ubuntu -u root --exec /bin/bash <script>` from PowerShell. /tmp is wiped between runs. Use Xvfb, never a visible WSLg window.
- After every change, commit and push. Every feature or fix is also released: small = next patch, big = next minor.
- Never discard, reset or overwrite uncommitted local work. Say what it is and ask first.
- Test windows are silent, medium size (1280x800), on the right side of the 30-inch monitor.
- Give these rules to every sub-chat.
