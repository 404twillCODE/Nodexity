#!/bin/bash
# Installs what is needed to build and test Nodexity on Ubuntu (also WSL). Run as root; safe to rerun.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive PATH=/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
apt-get update -qq
apt-get install -y -qq git curl ca-certificates nodejs npm build-essential pkg-config file patchelf locales \
  libwebkit2gtk-4.1-dev libssl-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev >/dev/null
# Tests: virtual screen, window manager, tray, mouse, screenshots, Java for Paper.
apt-get install -y -qq xvfb xdotool imagemagick x11-utils x11-xserver-utils openbox stalonetray dbus-x11 xdg-utils \
  openjdk-21-jre-headless >/dev/null
apt-get install -y -qq webkitgtk-webdriver >/dev/null 2>&1 || apt-get install -y -qq webkit2gtk-driver >/dev/null
apt-get install -y -qq libfuse2t64 >/dev/null 2>&1 || apt-get install -y -qq libfuse2 >/dev/null || echo "WARN: no libfuse2"
locale -a | grep -qi en_US.utf8 || locale-gen en_US.UTF-8 >/dev/null
command -v cargo >/dev/null 2>&1 || apt-get install -y -qq rustup >/dev/null
cargo -V >/dev/null 2>&1 || rustup default stable
rustup target add wasm32-unknown-unknown
command -v trunk >/dev/null || CARGO_TARGET_DIR=/var/tmp/nodexity-trunk cargo install trunk --locked --version 0.21.14
rm -rf /var/tmp/nodexity-trunk
[ "$(node -p 'process.versions.node.split(".")[0]')" -ge 20 ] || { echo "FAIL: Node 20+ needed for the tests, found $(node -v)" >&2; exit 1; }
echo "setup-ubuntu: done"
