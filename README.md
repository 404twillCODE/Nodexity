# Nodexity

[![License (App: AGPL-3.0)](https://img.shields.io/badge/License-App%20AGPL--3.0-blue.svg)](rust/LICENSE) [![License (Website: MIT)](https://img.shields.io/badge/License-Website%20MIT-green.svg)](Website/LICENSE) [![GitHub repo](https://img.shields.io/badge/GitHub-404twillCODE%2FNodexity-24292e?logo=github)](https://github.com/404twillCODE/Nodexity)

> **⚠️ Early Development Notice**
> 
> This project is currently in early development. Nothing is finished, and features are still being actively worked on. The software and website are not production-ready and may have bugs, incomplete features, or breaking changes.

## Overview

Nodexity is a local-first Minecraft server management system. It provides a desktop application for server creation and management, a custom Minecraft launcher for game and mod management, and planned hosting infrastructure. All data remains local and portable by default.

## Current Status

### In Development
- **Website**: Marketing and landing site for Nodexity
- **Server Manager**: Desktop application for creating and managing Minecraft servers

### Planned
- **Launcher**: Custom Minecraft launcher application
- **Premium Hosting**: Premium hosting infrastructure
- **Recycle Hosting**: Budget hosting using recycled business PCs

## Which systems are tested

- **Windows and Linux:** tested by us.
- **Mac: may or may not work.** Last version tested by hand on a real Mac: **none yet**. Every release is built and click-tested automatically on GitHub's Mac computers (Apple silicon and Intel), which cannot catch everything. The app is not signed by Apple, so macOS blocks it the first time you open it.

Something not working? Please [open an issue](https://github.com/404twillCODE/Nodexity/issues/new/choose) and say which system and Nodexity version you have.

## Project Structure

- `/rust` - the Minecraft desktop application, all Rust (Tauri backend, Leptos screens)
- `/App/ARK` - ARK desktop application
- `/archive` - Retained website and tunnel-integration prototypes
- `/docs` - Project documentation
- `/assets/branding` - Brand assets and editable logo sources
- `/Website` - Marketing/landing website (Next.js)

## Getting Started

This project is still in active development. Check back later for installation and usage instructions.

### Running the App Locally (Development)

To just use the app, download it from [the latest release](https://github.com/404twillCODE/Nodexity/releases/latest).

To build it you need Rust and Java (to run Minecraft servers). Linux and Mac also need the tools listed in [LINUX.md](LINUX.md) and [MAC.md](MAC.md).

```bash
git clone https://github.com/404twillCODE/Nodexity.git
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.21.14
cd Nodexity/rust/ui
trunk build --release
cd ..
cargo run --release --features custom-protocol -p nodexity
```

## Website

🌐 Live Website: [nodexity.com](https://nodexity.com)

> **Note:** The website is also in active development and may have incomplete features or styling issues.

## Community

- Discord: `https://discord.gg/rFJeUQ6CbE`

## Support

Want to support Nodexity development? Here are ways you can help:

- Join the Discord and share feedback: `https://discord.gg/rFJeUQ6CbE`
- Star the repo on GitHub
- Donate (coming soon):
  - GitHub Sponsors: [Coming soon](#)
  - Ko-fi: [Coming soon](#)
  - PayPal: [Coming soon](#)

See [DONATE.md](DONATE.md) for more information.

## Repository

GitHub: [https://github.com/404twillCODE/Nodexity](https://github.com/404twillCODE/Nodexity)

For renaming the repo and updating GitHub Settings (description, secrets, environments, Pages), see [docs/GITHUB_SETTINGS_CHECKLIST.md](docs/GITHUB_SETTINGS_CHECKLIST.md).

## License

This repository is **multi-licensed by directory**:

- `App/` (Desktop app / Server Manager): **AGPL-3.0**
- `Website/` (Marketing site): **MIT**

Hosting backend/infra code will be kept private until it is ready.

## Upgrade Notes (rebrand to Nodexity)

- **Brand:** All visible branding is now Nodexity (app name, window titles, tray, default paths).
- **Data directory:** New installs use `AppData\Roaming\.nodexity` (Windows). To keep using an existing `.hexnode` folder, set `NODEXITY_DATA_DIR` to that path.
- **Env:** Use `NODEXITY_DATA_DIR`; `HEXNODE_DATA_DIR` is still supported for one release with a deprecation warning.
- **URLs:** Update links to the new repo and GitHub Pages URL (e.g. `.../Nodexity/`). The Minecraft implementation supports both data-directory variables.

## Disclaimer

Nodexity is not affiliated with Mojang AB or Microsoft. “Minecraft” is a trademark of Mojang AB.

