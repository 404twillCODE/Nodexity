# Patch notes

Newest first, plain words.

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
