#!/usr/bin/env bash
# Last-resort Mac check for Nodexity. See MAC-TEST.md.
# Builds fresh, runs every check, opens the real app on a throwaway data folder,
# checks it stays running, screenshots only if Screen Recording is allowed.
# Never touches your real Nodexity data (~/Library/Application Support/.nodexity).
set -u
cd "$(dirname "$0")/.." || exit 2
REPO="$(pwd)"
APP_DIR="$REPO/App/Minecraft"
START_EPOCH=$(date +%s)
WORK="$(mktemp -d "${TMPDIR:-/tmp}/nodexity-selftest-run-XXXXXX")"
RESULTS=()
FAILED=0
APP_PID=""
cleanup() {
  [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null
  rm -rf "$WORK"
}
trap cleanup EXIT

record() { RESULTS+=("$1  $2${3:+ - $3}"); [ "$1" = "FAIL" ] && FAILED=1; echo "[$1] $2 ${3:-}"; }
run_check() { # name, command...
  local name="$1"; shift
  if "$@" >"$WORK/step.log" 2>&1; then record PASS "$name"
  else record FAIL "$name" "$(tail -n 3 "$WORK/step.log" | tr '\n' ' ' | cut -c1-240)"; return 1; fi
}

[ "$(uname -s)" = "Darwin" ] || { echo "This script is for macOS."; exit 2; }
ARCH=$(uname -m); [ "$ARCH" = "arm64" ] && BARCH=arm64 || BARCH=x64
echo "Mac $(sw_vers -productVersion) $ARCH, node $(node -v 2>/dev/null), java $(java -version 2>&1 | head -n1)"

cd "$APP_DIR" || exit 2
rm -rf release dist
run_check "npm ci" npm ci --no-audit --no-fund || exit 1
run_check "unit tests" npm test
run_check "build (tsc + vite)" npm run build || exit 1
run_check "package fresh app bundle ($BARCH)" npx electron-builder --config electron-builder.cross.json --mac --dir --$BARCH --publish never || exit 1

APP_BIN=$(ls -d "$APP_DIR"/release/mac*/Nodexity.app/Contents/MacOS/Nodexity 2>/dev/null | head -n1)
if [ -z "$APP_BIN" ]; then record FAIL "fresh bundle exists" "no Nodexity.app under release/"; else
  BUNDLE_EPOCH=$(stat -f %m "$APP_BIN")
  if [ "$BUNDLE_EPOCH" -lt "$START_EPOCH" ]; then record FAIL "bundle is fresh" "bundle is older than this run"; else record PASS "bundle is fresh"; fi
fi

if [ -n "$APP_BIN" ]; then
  mkdir -p "$WORK/home"
  HOME="$WORK/home" NODEXITY_DATA_DIR="$WORK/data" "$APP_BIN" --mute-audio >"$WORK/app.log" 2>&1 &
  APP_PID=$!
  sleep 20
  if kill -0 "$APP_PID" 2>/dev/null; then record PASS "app opens and stays running for 20s"; else record FAIL "app opens and stays running for 20s" "$(tail -n 3 "$WORK/app.log" | tr '\n' ' ')"; fi
  # Screenshot only when Screen Recording is allowed (otherwise macOS gives a blank wallpaper-only image).
  SHOT="$WORK/screen.png"
  if screencapture -x "$SHOT" 2>/dev/null && [ -s "$SHOT" ] && osascript -e 'tell application "System Events" to count processes' >/dev/null 2>&1; then
    mkdir -p "$REPO/mac-test-output"; cp "$SHOT" "$REPO/mac-test-output/screen.png"
    record PASS "screenshot saved" "mac-test-output/screen.png (check it shows the Nodexity window)"
  else
    record SKIPPED "screenshot" "Screen Recording not allowed for this terminal/Claude app"
  fi
  kill "$APP_PID" 2>/dev/null; wait "$APP_PID" 2>/dev/null; APP_PID=""
  if [ -d "$HOME/Library/Application Support/.nodexity" ] && [ "$(find "$HOME/Library/Application Support/.nodexity" -newermt "@$START_EPOCH" 2>/dev/null | head -n1)" != "" ]; then
    record FAIL "real data untouched" "files in the real .nodexity folder changed during this run"
  else record PASS "real data untouched"; fi
fi

if [ "${SKIP_SELFTEST:-0}" != "1" ] && [ -n "$APP_BIN" ]; then
  SELFTEST_OUT="$REPO/mac-test-output/selftest" run_check "automated self-test (see SELFTEST.md)" npm run selftest
fi

echo; echo "===== MAC TEST SUMMARY ====="
printf '%s\n' "${RESULTS[@]}"
echo "Manual items still to check by hand: see MAC-TEST.md"
exit $FAILED
