#!/bin/bash
# Tests and builds the AppImage from committed files, then runs the smoke check and the self-test on Xvfb.
#   bash tests/linux/build.sh [SOURCE]     (git URL or local repo)
# Output: /opt/nodexity-rust-target/release/bundle/appimage, logs in /opt/nodexity-rust-test/out
# No window on the Windows desktop: WSL offers its own display (WSLg), so drop it. Anything graphical runs on Xvfb.
unset WAYLAND_DISPLAY DISPLAY; export GDK_BACKEND=x11 XDG_RUNTIME_DIR=$(mktemp -d /var/tmp/nodexity-run.XXXX)
trap 'rm -rf "$XDG_RUNTIME_DIR"' EXIT
set -uo pipefail; renice -n 10 $$ >/dev/null; export CARGO_BUILD_JOBS=6 RAYON_NUM_THREADS=6
export PATH=/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
SRC="${1:-https://github.com/404twillCODE/Nodexity.git}"
W=/opt/nodexity-rust-test; O=$W/out; export CARGO_TARGET_DIR=/opt/nodexity-rust-target APPIMAGE_EXTRACT_AND_RUN=1
rm -rf $W; mkdir -p $O
[ -d "$SRC" ] && SRC="file://$(realpath "$SRC")"
git -c safe.directory='*' clone -q "$SRC" $W/repo || exit 1
git -C $W/repo log --oneline -1
cd $W/repo/desktop
for p in nodexity-core nodexity-ui; do cargo test --locked -p $p >$O/test-$p.log 2>&1 && echo "OK: tests $p" || { echo "FAIL: tests $p"; tail -20 $O/test-$p.log; exit 1; }; done
# Same as CI (.github/workflows/rust.yml): downloads Java 8 and 25 and runs them.
NODEXITY_JAVA_TEST="8,25" cargo test --locked -p nodexity-core live_download_and_run -- --ignored --nocapture >$O/test-java.log 2>&1 && echo "OK: java download test" || { echo "FAIL: java download test"; tail -20 $O/test-java.log; exit 1; }
(cd shared/interface && NO_COLOR=true trunk build --release) >$O/ui.log 2>&1 || { echo "FAIL: screens"; tail -20 $O/ui.log; exit 1; }
rm -rf $CARGO_TARGET_DIR/release/bundle
(cd shell && npx --yes @tauri-apps/cli@2.13.0 build --bundles appimage -- --locked) >$O/bundle.log 2>&1 || { echo "FAIL: bundle"; tail -20 $O/bundle.log; exit 1; }
APP=$(ls $CARGO_TARGET_DIR/release/bundle/appimage/*.AppImage); ls -la "$APP"
T=$(mktemp -d /var/tmp/nodexity-home.XXXX)
HOME=$T NODEXITY_DATA_DIR=$T/data NODEXITY_SMOKE_FILE=$O/smoke.json timeout 120 xvfb-run -a "$APP" >$O/smoke.log 2>&1
rm -rf $T
grep -qi nodexity $O/smoke.json 2>/dev/null && echo "OK: smoke" || { echo "FAIL: smoke"; tail $O/smoke.log; exit 1; }
# The self-test of tests/selftest (see SELFTEST.md), with its own throwaway data and home.
T=$(mktemp -d /var/tmp/nodexity-home.XXXX)
HOME=$T TMPDIR=$T PULSE_SERVER=none timeout 300 xvfb-run -a node $W/repo/tests/selftest/run.mjs "$APP" $T/work >$O/selftest.log 2>&1; R=$?
rm -rf $T
[ $R = 0 ] && echo "OK: self-test ($(grep '^PASS' $O/selftest.log | sort -u | wc -l) steps)" || { echo "FAIL: self-test"; grep -E '^(PASS|FAIL|Self-test)' $O/selftest.log || tail $O/selftest.log; exit 1; }
