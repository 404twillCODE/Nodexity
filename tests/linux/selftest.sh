#!/bin/bash
# Runs the automated UI self-test (App/Minecraft/selftest, see SELFTEST.md) against the
# unpacked Linux build, on a private Xvfb screen, as the unprivileged test user.
#   bash tests/linux/selftest.sh [WORKDIR]     (default /opt/nodexity-linux-test; run build.sh first)
# Report and screenshots: WORKDIR/selftest-out. Downloads (Paper jar) are cached in
# WORKDIR/selftest-cache. Exit code is the self-test's.
set -uo pipefail
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
WORK="${1:-/opt/nodexity-linux-test}"
APPDIR="$WORK/repo/App/Minecraft"
[ -d "$APPDIR/release/linux-unpacked" ] || { echo "FAIL: build first (tests/linux/build.sh)"; exit 1; }
mkdir -p "$WORK/selftest-out" "$WORK/selftest-cache"
id nodexitytest >/dev/null 2>&1 || { echo "FAIL: run setup-ubuntu.sh first"; exit 1; }
chown -R nodexitytest "$WORK/selftest-out" "$WORK/selftest-cache" "$APPDIR/selftest" 2>/dev/null
chmod -R a+rwX "$WORK/selftest-out" "$WORK/selftest-cache"
TH=$(mktemp -d /var/tmp/nodexity-home.XXXX); chown nodexitytest "$TH"
cd "$APPDIR"
runuser -u nodexitytest -- env HOME="$TH" XDG_CONFIG_HOME="$TH/.config" PULSE_SERVER=none \
  SELFTEST_CACHE="$WORK/selftest-cache" SELFTEST_OUT="$WORK/selftest-out" GDK_BACKEND=x11 \
  xvfb-run -a --server-args="-screen 0 1600x1000x24 -nolisten tcp" npm run selftest
RC=$?
rm -rf "$TH"
echo "selftest exit code: $RC"
exit $RC
