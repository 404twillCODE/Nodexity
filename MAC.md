# Nodexity on Mac

## Build and update

Prerequisites: macOS 12+, Node 20, Java 21 (for test servers), Xcode command line tools.

```bash
git pull --rebase origin main
cd App/Minecraft
npm ci
npm run build
npx electron-builder --config electron-builder.cross.json --mac --dir     # unpacked app for your CPU
# release-style outputs: --mac --arm64 or --mac --x64 (dmg + zip)
```

The app lands in `App/Minecraft/release/mac-arm64/Nodexity.app` (Apple silicon) or `release/mac/Nodexity.app` (Intel). Release builds are made by GitHub Actions; installers are named `Nodexity-mac-arm64.dmg/.zip` and `Nodexity-mac-x64.dmg/.zip`. The app is unsigned, so the first open from a download needs right-click > Open.

Your data lives in `~/Library/Application Support/.nodexity`. Update by pulling and rebuilding: data is kept.

## Standing rules (same as every Nodexity chat)

- Work on `main` only, no other branches. `git fetch` and rebase before pushing. Never force push.
- No AI credit anywhere: no Co-Authored-By, no "Generated with" lines.
- Every app change gets a release: bump the version, add a section to `PATCH-NOTES.md` (newest first, plain words), push. Keep new releases working with older ones. Never rename an installer file that installed apps look for.
- Every change to the Windows app is also made for Linux and Mac in the same push. Say plainly what you could not test. Never claim something works that you did not see work.
- Never use git stash, reset or clean in a checkout another session works in. Commit only your own files.
- Use a throwaway data folder and made-up data. Never touch real data or an installed Nodexity.
- The Mac is for last-resort checks only: see [MAC-TEST.md](MAC-TEST.md). GitHub's computers run the rest.
