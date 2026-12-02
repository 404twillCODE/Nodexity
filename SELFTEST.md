# Nodexity self-test

The old automated UI test drove the Electron app and was removed with it. A version for the Rust app is not finished yet.

What runs today on every release (`.github/workflows/rust.yml`), on Windows, macOS (arm64 and Intel) and Linux: screen tests, backend tests, build, and a start check that opens the packaged app on throwaway data and confirms the page appears.
