# The Rust app

Nodexity is written in Rust. The backend has been Rust since 0.3.0 and the screens since 0.4.0. The screens are Leptos compiled to WebAssembly and are drawn by the system's web view (WebView2 on Windows, WebKit on macOS and Linux).

## Layout
- `rust/crates/core`: backend with no UI toolkit.
- `rust/app`: the Tauri shell: window, tray, commands, updates, Discord bot.
- `rust/ui`: the screens (Leptos), styles and Tailwind config.
- `tests/ui`: Windows test scripts that drive the built app on throwaway data.
- `.github/workflows/rust.yml`: tests, builds and start-checks it on Windows, macOS and Linux.

## Build and run
```
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.21.14
cd rust/ui && trunk build --release
cd .. && cargo run --release --features custom-protocol -p nodexity
```
Set `NODEXITY_DATA_DIR` to a throwaway folder when testing: without it the app uses the real data. If `NO_COLOR=1` is set, `trunk` fails; use `NO_COLOR=true`.
