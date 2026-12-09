# Contributing to Nodexity

Thanks for wanting to help.

## Before you start
- Check existing issues, or ask in Discord: https://discord.gg/rFJeUQ6CbE
- Keep pull requests small and focused.
- Read [docs/NODEXITY-NOTES.md](docs/NODEXITY-NOTES.md) first: the stack, the commands and the known problems.

## Folders
- `desktop/`: the app, all Rust (AGPL-3.0)
- `website/`: the website (MIT)
- `docs/`: notes for contributors
- `tests/`: the self-test and platform scripts
- `archive/`: old material kept for reference; please do not change it

## Working on the app
```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.21.14
cd desktop/shared/interface && trunk build --release && cd ..
cargo test -p nodexity-ui -p nodexity-core
cargo run --release --features custom-protocol -p nodexity
```
Java is needed to start Minecraft servers. Set `NODEXITY_DATA_DIR` so your development data stays apart from your real servers. The automated click-through test is described in [docs/SELFTEST.md](docs/SELFTEST.md).

## Working on the website
```bash
cd website
npm install
npm run dev
```

## Reporting bugs
Open a GitHub issue with what you expected and what happened, the steps to reproduce it, screenshots or logs if you have them, and your system and Nodexity version.
