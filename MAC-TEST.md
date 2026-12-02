# Mac last-resort checks

GitHub's Mac computers already build Nodexity (arm64 and Intel) and run the full automated self-test on every push (see [SELFTEST.md](SELFTEST.md)). Only use a real Mac for what no automated test can see. Do not re-run what CI already covers.

## 1. Run the script

```bash
bash tests/mac-test.sh
```

It rebuilds from scratch (it fails if it would test an old bundle), runs the unit tests, packages the app, opens the real app on a temporary data folder with made-up data, checks it stays running for 20 seconds, takes a screenshot only if Screen Recording is allowed (otherwise the line says SKIPPED), runs the self-test, and prints a summary. It never touches `~/Library/Application Support/.nodexity`.

Set `SKIP_SELFTEST=1` to skip the long self-test. Needs Node 20 and Java 21 installed.

## 2. Check by hand (only these)

Always use a throwaway data folder. Launch the binary (not `open`, which drops environment variables):
`HOME=/tmp/nx-home NODEXITY_DATA_DIR=/tmp/nx-data App/Minecraft/release/mac*/Nodexity.app/Contents/MacOS/Nodexity`
Delete `/tmp/nx-home` and `/tmp/nx-data` afterwards.

| Item | What to look for |
|---|---|
| Menu-bar / tray icon | Turn on "Minimize to system tray", minimize: an icon appears in the menu bar, its menu has Show Nodexity and Quit |
| Real desktop feel | Window drags, resizes, minimizes and fullscreens smoothly; the custom title bar buttons work; Dock icon is right |
| Window behaviour | Closing the window with a server running asks first; Cmd+Q stops servers and quits |
| First-open security prompts | A downloaded build (zip or dmg from a release) shows the unidentified-developer prompt; right-click > Open gets past it. Note the exact wording |
| Connecting to a Windows PC | A server started on the Mac is joinable from Minecraft on the Windows PC on the same network (and the reverse) |
| Real sound | The app is silent by design; confirm nothing beeps |

## Needed permissions for hand-driven checks

For Claude to click and screenshot on your Mac, allow the **Claude app** in System Settings > Privacy & Security > **Accessibility** and **Screen Recording**. Without Screen Recording the script reports the screenshot as SKIPPED, which is fine.

## What this cannot cover

Anything needing a second machine you did not set up, real player connections, long-running server stability, or notarization (the app is unsigned).
