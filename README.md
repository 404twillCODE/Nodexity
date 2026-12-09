<h1 align="center">Nodexity</h1>

<p align="center">
  <b>Run Minecraft servers with a few clicks, play with your friends, and (soon) launch the game and host ARK too.</b><br>
  Free, local-first, and built in Rust. <a href="https://nodexity.com">nodexity.com</a>
</p>

<p align="center">
  <a href="https://github.com/404twillCODE/Nodexity/releases/latest">Download</a> ·
  <a href="https://nodexity.com">Website</a> ·
  <a href="https://discord.gg/rFJeUQ6CbE">Discord</a> ·
  <a href="PATCH-NOTES.md">Patch notes</a> ·
  <a href="https://github.com/404twillCODE/Nodexity/issues/new/choose">Report a problem</a>
</p>

> **Early development.** Nodexity is not fully released yet. Things change, some parts are unfinished, and bugs are expected.

## What it is

Nodexity is one desktop app with three parts. Install all of them or only the ones you want, and open each in the same window or its own.

| Part | What it does | State |
| --- | --- | --- |
| **Minecraft server manager** | Create, run and look after Minecraft servers. Paper, Vanilla, Fabric, Purpur, Forge, Spigot and proxies. Plugins and mods from Modrinth, worlds and backups, a live console, graphs and players, a file editor, and a public address for friends. | Working, in early development |
| **Minecraft launcher** | Play Minecraft with mods and modpacks, in the spirit of the Modrinth App: instances, one-click Play, updates. | In development |
| **ARK server manager** | The same simple server management for ARK: Survival, with its own jungle-and-dinosaur look. | In development |

Everything stays on your computer. Nothing is uploaded, and there is nothing to pay for.

## Download

Get the newest version from [Releases](https://github.com/404twillCODE/Nodexity/releases/latest).

- **Windows and Linux:** tested by us.
- **Mac:** may or may not work. Every release is built and click-tested on GitHub's Mac computers (Apple silicon and Intel), but nobody has tried it by hand on a real Mac yet. The app is not signed by Apple, so macOS blocks it the first time you open it.

Something not working? [Open an issue](https://github.com/404twillCODE/Nodexity/issues/new/choose) and say which system and Nodexity version you have.

## Build it yourself

You need Rust and Java (Minecraft servers run on Java). Linux and Mac also need the tools in [docs/LINUX.md](docs/LINUX.md) and [docs/MAC.md](docs/MAC.md).

```bash
git clone https://github.com/404twillCODE/Nodexity.git
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.21.14
cd Nodexity/desktop/shared/interface
trunk build --release
cd ..
cargo run --release --features custom-protocol -p nodexity
```

Use `NODEXITY_DATA_DIR` to keep a development copy away from your real servers and settings.

## What is in this repository

| Folder | What is in it |
| --- | --- |
| [`desktop/`](desktop) | The app, one folder per part: `shell` (window, tray, updates), `shared/interface` (the common screens and the Minecraft server screens), `minecraft-server`, `minecraft-launcher` and `ark-server`, each with a `backend` and (for the launcher and ARK) its own `screens`. |
| [`website/`](website) | The website, nodexity.com (Next.js). |
| [`docs/`](docs) | Notes for people working on Nodexity: stack and commands, the self-test, Linux and Mac, roadmap. |
| [`tests/`](tests) | The automated click-through test and platform scripts. |
| [`assets/`](assets) | The current logo. |
| [`archive/`](archive) | Old apps, prototypes, artwork and notes, kept for reference. Not part of Nodexity today. |

## Community and support

- [Discord](https://discord.gg/rFJeUQ6CbE): feedback, questions and updates.
- Star the repository, or see [docs/DONATE.md](docs/DONATE.md).

## License

This repository is licensed by folder: the app in `desktop/` is **AGPL-3.0** ([license](desktop/LICENSE)), and the website in `website/` is **MIT** ([license](website/LICENSE)). The Nodexity name and logo are covered by [docs/TRADEMARKS.md](docs/TRADEMARKS.md).

Nodexity is not affiliated with Mojang AB, Microsoft or Studio Wildcard. "Minecraft" is a trademark of Mojang AB. "ARK" belongs to Studio Wildcard.
