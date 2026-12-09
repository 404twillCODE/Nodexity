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
