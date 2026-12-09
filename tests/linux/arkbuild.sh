#!/bin/bash
# ARK-only AppImage from the clean clone left by build.sh (same commit). Copies it to the VM share as Ark.AppImage.
unset WAYLAND_DISPLAY DISPLAY
renice -n 10 $$ >/dev/null; export CARGO_BUILD_JOBS=6 RAYON_NUM_THREADS=6
export PATH=/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
export CARGO_TARGET_DIR=/opt/nodexity-rust-target APPIMAGE_EXTRACT_AND_RUN=1
cd /opt/nodexity-rust-test/repo/desktop || exit 1
git log --oneline -1
(cd shared/interface && NO_COLOR=true trunk build --release --no-default-features --features ark) >/opt/nodexity-rust-test/out/ark-ui.log 2>&1 || { echo "FAIL ui"; tail -20 /opt/nodexity-rust-test/out/ark-ui.log; exit 1; }
rm -rf $CARGO_TARGET_DIR/release/bundle
(cd shell && npx --yes @tauri-apps/cli@2.13.0 build --bundles appimage -- --locked --no-default-features --features ark) >/opt/nodexity-rust-test/out/ark-bundle.log 2>&1 || { echo "FAIL bundle"; tail -20 /opt/nodexity-rust-test/out/ark-bundle.log; exit 1; }
cp $CARGO_TARGET_DIR/release/bundle/appimage/*.AppImage /mnt/d/nodexity-linux-test/share/Ark.AppImage && echo "built ark-only"
