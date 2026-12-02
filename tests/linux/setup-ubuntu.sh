#!/bin/bash
# Installs everything needed to build and test Nodexity on Ubuntu (22.04+, also WSL).
# Safe to run again: apt skips what is already installed.
# Run as root:  sudo bash tests/linux/setup-ubuntu.sh
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive

# Under WSL the Windows PATH is appended; make sure Linux tools win.
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

apt-get update -qq

# Build tools. Node 20+ is needed (Vite 5, electron-builder 24).
apt-get install -y -qq git curl ca-certificates xz-utils >/dev/null

if ! command -v node >/dev/null || [ "$(node -p 'process.versions.node.split(".")[0]')" -lt 20 ]; then
  apt-get install -y -qq nodejs npm >/dev/null
fi

# Electron 28 runtime libraries (names differ between Ubuntu releases, so try both).
pkgs="libnss3 libatk1.0-0 libatk-bridge2.0-0 libcups2 libdrm2 libgbm1 libgtk-3-0 \
libxkbcommon0 libxcomposite1 libxdamage1 libxrandr2 libxss1 libxtst6 libpango-1.0-0 libcairo2"
for p in $pkgs; do
  apt-get install -y -qq "$p" >/dev/null 2>&1 || apt-get install -y -qq "${p}t64" >/dev/null 2>&1 || echo "WARN: could not install $p"
done
apt-get install -y -qq libasound2t64 >/dev/null 2>&1 || apt-get install -y -qq libasound2 >/dev/null

# AppImage runtime needs FUSE 2 (or run with --appimage-extract-and-run).
apt-get install -y -qq libfuse2t64 >/dev/null 2>&1 || apt-get install -y -qq libfuse2 >/dev/null 2>&1 || echo "WARN: no libfuse2"

# Headless GUI testing: virtual screen, input, screenshots.
apt-get install -y -qq xvfb xauth xdotool imagemagick x11-xserver-utils >/dev/null

# Java for running Minecraft servers (Paper 1.20.5+ needs Java 21).
apt-get install -y -qq openjdk-21-jre-headless >/dev/null 2>&1 || echo "WARN: openjdk-21 not available"

# Non-root user for launching the app (Electron refuses to run as root without --no-sandbox).
id nodexitytest >/dev/null 2>&1 || useradd -m -s /bin/bash nodexitytest

if [ "$(node -p 'process.versions.node.split(".")[0]')" -lt 20 ]; then
  echo "FAIL: apt gave Node $(node -v); Nodexity needs Node 20+. Install it from nodejs.org or NodeSource." >&2
  exit 1
fi
echo "node $(node -v), npm $(npm -v)"
java -version 2>&1 | head -1 || true
echo "setup-ubuntu: done"
