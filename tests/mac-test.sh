#!/usr/bin/env bash
# Last-resort Mac check for Nodexity. See MAC-TEST.md.
# Builds fresh, runs the unit tests, packages the app, runs the self-test on throwaway data and
# takes a screenshot if allowed. Never touches your real data (~/.nodexity).
set -u
cd "$(dirname "$0")/.." || exit 2
REPO="$(pwd)"
[ "$(uname -s)" = "Darwin" ] || { echo "This script is for macOS."; exit 2; }
for tool in cargo trunk node npx; do
  command -v "$tool" >/dev/null || { echo "Missing $tool: see MAC.md"; exit 2; }
done
WORK="$(mktemp -d "${TMPDIR:-/tmp}/nodexity-mac-test-XXXXXX")"
RESULTS=()
FAILED=0
trap 'rm -rf "$WORK"' EXIT
run_check() { # name, command...
  local name="$1"; shift
  if "$@" >"$WORK/step.log" 2>&1; then RESULTS+=("PASS  $name"); echo "[PASS] $name"
  else RESULTS+=("FAIL  $name"); FAILED=1; echo "[FAIL] $name"; tail -n 20 "$WORK/step.log"; return 1; fi
}

echo "Mac $(sw_vers -productVersion) $(uname -m)"
run_check "backend tests" bash -c 'cd desktop && cargo test --locked -p nodexity-core' || exit 1
run_check "screen tests" bash -c 'cd desktop && cargo test --locked -p nodexity-ui' || exit 1
run_check "build the screens" bash -c 'cd desktop/shared/interface && NO_COLOR=true trunk build --release' || exit 1
rm -rf desktop/target/release/bundle
run_check "package the app" bash -c 'cd desktop/shell && npx --yes @tauri-apps/cli@2.13.0 build --bundles app -- --locked' || exit 1
APP="$REPO/desktop/target/release/bundle/macos/Nodexity.app/Contents/MacOS/nodexity"
run_check "self-test (see SELFTEST.md)" node tests/selftest/run.mjs "$APP" "$WORK/run"
cat "$WORK/step.log"

# macOS gives a blank picture when Screen Recording is not allowed, so ask before trusting one.
if osascript -e 'tell application "System Events" to count processes' >/dev/null 2>&1; then
  mkdir -p "$WORK/data" "$REPO/mac-test-output"
  NODEXITY_DATA_DIR="$WORK/data" "$APP" >/dev/null 2>&1 &
  PID=$!
  sleep 15
  screencapture -x "$REPO/mac-test-output/screen.png" && RESULTS+=("LOOK  mac-test-output/screen.png should show Nodexity")
  kill "$PID" 2>/dev/null
else
  RESULTS+=("SKIPPED  screenshot (not allowed)")
fi

echo; echo "===== MAC TEST SUMMARY ====="
printf '%s\n' "${RESULTS[@]}"
echo "Items to check by hand: see MAC-TEST.md"
exit $FAILED
