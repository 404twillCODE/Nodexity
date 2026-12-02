#!/bin/bash
# Builds the Linux app from a clean copy of the repo.
#   bash tests/linux/build.sh [SOURCE] [WORKDIR]
# SOURCE  git URL or local repo path (only committed files are used).
#         Default: https://github.com/404twillCODE/Nodexity.git
# WORKDIR where to clone and build. Default: /opt/nodexity-linux-test
# Output: $WORKDIR/repo/App/Minecraft/release/linux-unpacked/  and  .../release/Nodexity-linux-x86_64.AppImage
set -euo pipefail
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

SRC="${1:-https://github.com/404twillCODE/Nodexity.git}"
WORK="${2:-/opt/nodexity-linux-test}"

mkdir -p "$WORK"
rm -rf "$WORK/repo"
if [ -d "$SRC" ]; then
  git -c safe.directory='*' clone -q --depth 1 "file://$(realpath "$SRC")" "$WORK/repo"
else
  git clone -q --depth 1 "$SRC" "$WORK/repo"
fi
cd "$WORK/repo/App/Minecraft"
echo "build: commit $(git -C "$WORK/repo" rev-parse --short HEAD)"

npm ci --no-audit --no-fund
npx vite build

# Same config CI uses: AppImage named Nodexity-linux-<arch>.AppImage, executable "nodexity".
# "dir" additionally keeps release/linux-unpacked for the launch and self-test scripts.
npx electron-builder --config electron-builder.cross.json --linux AppImage dir --x64 --publish never

chmod -R a+rX "$WORK"
ls -la release/ release/linux-unpacked/ | head -40
echo "build: done"
