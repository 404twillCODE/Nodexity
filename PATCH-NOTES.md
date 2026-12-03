# Patch notes

Newest first, plain words.

## 0.6.0
- File editor: configuration files are coloured, you can find and replace text, and you are warned before saving a file that looks broken (JSON, YAML, TOML or properties). You can still save it anyway.
- Game settings show Minecraft's defaults and will not save an unusable number or port.
- Plugins and mods show their version and description.
- The Advanced tab shows how much disk space the server uses.
- A damaged data file is now reported, instead of Nodexity looking like it was never set up.
- What was checked: the new screens on Windows and on Linux (in WSL), and an automatic click-through on Windows, macOS and Linux that now runs with every release.
- Not checked yet: anything on a real Mac or a real Linux desktop by hand.

## 0.5.0
- Worlds: you can now create a new world (with an optional seed), switch between worlds, rename them, back them up and restore a backup. The Overworld, Nether and End are handled together. Stop the server first.
- Plugins and mods: you can turn them off and on without deleting them, check Modrinth for updates and update them. Only full releases are offered.
- Choosing a version now defaults to one your installed Java can run, and marks the ones it cannot.
- Quitting while files are being changed now waits for the change to finish, and nothing else can touch that server's worlds until it does.
- World backups are kept with your other backups, in a manual-worlds folder, and are never removed automatically.
- Correction to 0.4.0: stopping servers when Nodexity is shut down was tested on Linux, not on a Mac.
- What was checked: on Windows and on Linux (in WSL), the new world and plugin buttons. On Linux also the version choices and quitting during a large restore.
- Not checked yet: anything on a Mac beyond the automatic start check.

## 0.4.0
- Nodexity is now written entirely in Rust, screens included. It looks and works the same. The screens are still drawn by your system's web view, so do not expect a big change in speed.
- The console no longer shows raw color codes.
- Fixed: "Delete server" and "Reset setup" now work. In earlier test builds of these screens they did nothing.
- Fixed on Linux: the console stayed empty on systems set to the "C" language.
- Fixed on Linux and Mac: shutting down or killing Nodexity now stops your servers instead of leaving them running.
- Fixed: the setup screen's button text disappeared when you pointed at it.
- "Start with Windows" is now "Start when you sign in", and the settings file location shows correctly on Linux and Mac.
- Removed three settings that did nothing.
- Fixed: switching files quickly could save one file's contents over another.
- Fixed: saving before a file had finished loading could empty it.
- Fixed: something typed in Settings could be undone while it was still saving.
- On a Mac, Nodexity now needs macOS 13 or newer. If you have macOS 12 or older, stay on 0.3.1.
- What was checked: on Windows, creating a server, starting, console commands, stopping, plugins, worlds, files, game settings, world data editing, closing, first-time setup and updating (against a test copy of GitHub). On Linux and macOS, see the notes for each release build.
- Not checked yet: the tray on Windows and macOS, the file and folder pickers, starting with the computer, and the Discord bot with a real bot token.
- The downloads are not signed by Apple or Microsoft.

## 0.3.1
- Updating is safer: the old copy now steps aside fully before the new one starts, so "Update now" cannot leave Nodexity closed.
- Checked on Windows: updating from real GitHub to 0.3.0, and restarting after an update against a test copy of GitHub.

## 0.3.0
- Nodexity has been rebuilt in Rust. It starts faster and the download is much smaller. It looks the same and uses the same servers, settings and folders.
- Nodexity can now update itself: it tells you when a newer version is out, and "Update now" downloads it and restarts. Running servers are stopped first and given time to save.
- After an update you see "What's new" once, and Settings > About has Patch notes and Check for updates.
- Fixed: editing values in a world's data files is now actually saved.
- Fixed: the "close Nodexity?" question could appear off screen.
- Fixed: first-time setup could get stuck if your first server could not start, for example when Java is too old. The server screen now shows why.
- Only one copy of Nodexity runs at a time.
- Coming from 0.2.0 or older: this one update has to be downloaded by hand. Close the old app, then run the new one.
- Windows needs Microsoft's WebView2, which Windows 10 and 11 normally already have.
- What was checked: on Windows, creating a server, starting, console commands, stopping, plugins, worlds, file editing and updating (against a test copy of GitHub). On Linux (in WSL), setup, servers, console, plugins, worlds, closing and the tray menu. On macOS only that the app starts.
- Not checked yet: updating from real GitHub, the tray on Windows and macOS, the file and folder pickers, starting with the computer, and the Discord bot with a real bot token.
- Known problems: the console can show raw color codes. The downloads are not signed by Apple or Microsoft, so your computer may warn you the first time.

## 0.2.0
- Redesigned first-time setup, dashboard and server screens.
- Nodexity now looks for installed Java and tells you when it is missing, with a link to get it.
- Creating a Paper server works again (it now uses PaperMC's current download service).
- First downloads for macOS and Linux, alongside Windows. They are unsigned, so your computer may warn you the first time.
- What was checked: on Windows, creating a Paper server, starting it, console commands, stopping and installing plugins worked in an automated test. These have not been confirmed on macOS or Linux.
- Known problems: the console can show raw color codes, and Windows may call the app "Electron" in some system prompts.
- There is no automatic update yet: download new versions from the Releases page.

## 0.1.0
- First numbered version. Create and run Minecraft servers, console, plugins from Modrinth, world list and delete, settings, optional Discord bot.
