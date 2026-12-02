#!/bin/bash
# One-shot Linux check: install deps, build from committed files, launch both the
# unpacked app and the AppImage on a virtual screen, then run the self-test if present.
#   bash tests/linux/all.sh [SOURCE]
# From Windows (WSL), in PowerShell:
#   wsl -d Ubuntu -u root --exec /bin/bash /mnt/c/path/to/Nodexity/tests/linux/all.sh /mnt/c/path/to/Nodexity
# Screenshots and logs end up in /opt/nodexity-linux-test/out*.
set -uo pipefail
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
HERE="$(cd "$(dirname "$0")" && pwd)"
SRC="${1:-https://github.com/404twillCODE/Nodexity.git}"
WORK=/opt/nodexity-linux-test
APPDIR="$WORK/repo/App/Minecraft"
FAIL=0

bash "$HERE/setup-ubuntu.sh" || exit 1
bash "$HERE/build.sh" "$SRC" "$WORK" || { echo "RESULT: build failed"; exit 1; }

echo "== launch: linux-unpacked"
bash "$HERE/launch-xvfb.sh" "$APPDIR/release/linux-unpacked" "$WORK/out" || FAIL=1
echo "== launch: AppImage"
WAIT=25 ALIVE=10 bash "$HERE/launch-xvfb.sh" "$APPDIR/release/Nodexity.AppImage" "$WORK/out-appimage" || FAIL=1

if [ -f "$HERE/selftest.sh" ] && [ -d "$APPDIR/selftest" ]; then
  echo "== selftest"
  bash "$HERE/selftest.sh" "$WORK" || FAIL=1
else
  echo "== selftest: not in this commit, skipped"
fi

[ $FAIL = 0 ] && echo "RESULT: all passed" || echo "RESULT: something failed (see above)"
exit $FAIL
