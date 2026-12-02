#!/bin/bash
# Builds and checks the Rust port (rust/, see RUST-PORT.md) on Ubuntu, on a private Xvfb screen.
#   bash tests/linux/rust-check.sh [SOURCE]     (git URL or local repo; committed files only)
# Run setup-ubuntu.sh first. Runs as root with a throwaway HOME and NODEXITY_DATA_DIR.
# Output: /opt/nodexity-rust-test/out (screenshots, smoke.json, logs). The cargo target
# folder is kept in /opt/nodexity-rust-target so later runs are fast.
set -uo pipefail
export PATH=/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
export DEBIAN_FRONTEND=noninteractive
SRC="${1:-https://github.com/404twillCODE/Nodexity.git}"
W=/opt/nodexity-rust-test; OUT=$W/out; export CARGO_TARGET_DIR=/opt/nodexity-rust-target

# Tauri build dependencies, plus openbox so window dragging and buttons can be tested.
apt-get install -y -qq build-essential pkg-config libwebkit2gtk-4.1-dev libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev rustup openbox xvfb xdotool imagemagick >/dev/null || exit 1
command -v cargo >/dev/null && cargo -V >/dev/null 2>&1 || rustup default stable

rm -rf "$W"; mkdir -p "$OUT"
if [ -d "$SRC" ]; then git -c safe.directory='*' clone -q --depth 1 "file://$(realpath "$SRC")" "$W/repo"
else git clone -q --depth 1 "$SRC" "$W/repo"; fi
echo "commit $(git -C "$W/repo" rev-parse --short HEAD)"

(cd "$W/repo/App/Minecraft" && npm ci --no-audit --no-fund >"$OUT/npm.log" 2>&1 && npm run build >>"$OUT/npm.log" 2>&1) \
  || { echo "FAIL: UI build"; tail -20 "$OUT/npm.log"; exit 1; }
echo "OK: UI build"
cd "$W/repo/rust"
cargo test -p nodexity-core >"$OUT/test.log" 2>&1; T=$?
grep -E "^test result|panicked|^error|warning: " "$OUT/test.log"
[ $T = 0 ] && echo "OK: core tests" || { echo "FAIL: core tests"; tail -30 "$OUT/test.log"; }
cargo build --release --features custom-protocol -p nodexity >"$OUT/build.log" 2>&1 \
  || { echo "FAIL: app build"; tail -30 "$OUT/build.log"; exit 1; }
grep -c '^warning' "$OUT/build.log" | sed 's/^/build warnings: /'
BIN=$CARGO_TARGET_DIR/release/nodexity
echo "OK: app build ($(du -h $BIN | cut -f1))"

for n in $(seq 90 140); do [ -e /tmp/.X$n-lock ] || break; done
Xvfb :$n -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 & X=$!
sleep 1; export DISPLAY=:$n GDK_BACKEND=x11 PULSE_SERVER=none; unset DBUS_SESSION_BUS_ADDRESS
TH=$(mktemp -d /var/tmp/nodexity-home.XXXX); export HOME=$TH XDG_RUNTIME_DIR=$TH
openbox >/dev/null 2>&1 & WM=$!
sleep 1
RC=0

echo "== smoke check (fresh data)"
NODEXITY_DATA_DIR=$TH/smoke NODEXITY_SMOKE_FILE=$OUT/smoke.json timeout 120 $BIN >"$OUT/smoke.log" 2>&1
S=$?
if [ $S = 0 ] && grep -qi nodexity "$OUT/smoke.json" 2>/dev/null; then echo "OK: smoke"; else echo "FAIL: smoke (exit $S)"; RC=1; fi
head -c 900 "$OUT/smoke.json" 2>/dev/null; echo

# Seeded "already set up" data with one made-up server, to reach the dashboard.
seed() { # dir showBoot
  mkdir -p "$1/servers/demo" "$1/backups"; : > "$1/servers/demo/server.jar"
  cat > "$1/servers.json" <<EOF
{"_setupComplete":true,
 "_appSettings":{"serversDirectory":"$1/servers","backupsDirectory":"$1/backups","showBootSequence":$2,"autoUpdateCheck":false},
 "demo":{"name":"demo","serverType":"paper","version":"1.21.11","ramGB":4,"port":25565,"jarFile":"server.jar","status":"STOPPED"}}
EOF
}
start() { NODEXITY_DATA_DIR=$1 $BIN >"$OUT/$2.log" 2>&1 & P=$!; }
stop() { kill -TERM $P 2>/dev/null; sleep 2; kill -0 $P 2>/dev/null && kill -9 $P; wait $P 2>/dev/null; }
win() { WIN=$(xdotool search --onlyvisible --name '^Nodexity$' 2>/dev/null | tail -1); }
geo() { eval "$(xdotool getwindowgeometry --shell $WIN)"; }
shot() { import -window root "$OUT/$1.png"; }

echo "== first-run screen"
start $TH/fresh first; sleep 12; shot rust-first-run; stop

echo "== boot sequence frames"
seed $TH/boot true; start $TH/boot boot
sleep 1.5; shot rust-boot-1; sleep 1; shot rust-boot-2; stop

echo "== dashboard, title bar"
seed $TH/dash false; start $TH/dash dash; sleep 10; shot rust-dashboard; win
if [ -z "$WIN" ]; then echo "FAIL: no window"; RC=1; else
  geo; echo "window ${WIDTH}x${HEIGHT} at $X,$Y"; X0=$X; Y0=$Y
  xdotool mousemove $((X+500)) $((Y+20)) mousedown 1; sleep 0.5
  for i in 1 2 3 4 5 6; do xdotool mousemove_relative -- 10 6; sleep 0.1; done
  xdotool mouseup 1; sleep 1; geo
  echo "after drag: $X,$Y"; [ "$X,$Y" != "$X0,$Y0" ] && echo "OK: title bar drag moves the window" || { echo "FAIL: title bar drag"; RC=1; }
  W0=$WIDTH
  xdotool mousemove $((X+WIDTH-82)) $((Y+23)) click 1; sleep 1.5; geo; echo "after maximize button: ${WIDTH}x${HEIGHT}"; [ $WIDTH -gt $W0 ] && echo "OK: maximize" || { echo "FAIL: maximize"; RC=1; }
  shot rust-maximized
  xdotool mousemove $((X+WIDTH-40)) $((Y+23)) click 1; sleep 3
  kill -0 $P 2>/dev/null && { echo "FAIL: still running after close button"; RC=1; } || echo "OK: close button quits"
fi
stop

# Xvfb can ignore SIGTERM while helper processes are still attached, so do not wait on it forever.
kill $WM $X 2>/dev/null; sleep 3; kill -9 $WM $X 2>/dev/null
rm -rf "$TH"
echo "--- app log (dashboard run)"; grep -v libEGL "$OUT/dash.log" | tail -8
[ $RC = 0 ] && echo "RESULT: passed" || echo "RESULT: something failed"
exit $RC
