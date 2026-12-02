#!/bin/bash
# Starts the packaged app on a private virtual screen (Xvfb), takes screenshots,
# checks it keeps running, then quits it and cleans up. Never opens a visible window.
#   bash tests/linux/launch-xvfb.sh [APP] [OUTDIR]
# APP     path to release/Nodexity.AppImage or release/linux-unpacked
#         Default: /opt/nodexity-linux-test/repo/App/Minecraft/release/linux-unpacked
# OUTDIR  where screenshots and the log go. Default: /opt/nodexity-linux-test/out
# Env: WAIT (seconds before first screenshot, default 20), ALIVE (extra seconds, default 20),
#      RUN_AS (user to launch as, default nodexitytest; use "root" to add --no-sandbox).
set -uo pipefail
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

APP="${1:-/opt/nodexity-linux-test/repo/App/Minecraft/release/linux-unpacked}"
OUT="${2:-/opt/nodexity-linux-test/out}"
WAIT="${WAIT:-20}"; ALIVE="${ALIVE:-20}"; RUN_AS="${RUN_AS:-nodexitytest}"
mkdir -p "$OUT"; chmod 777 "$OUT"

if [ -d "$APP" ]; then BIN="$APP/nodexity-desktop"; else BIN="$APP"; fi
[ -x "$BIN" ] || { echo "FAIL: no executable at $BIN"; exit 1; }

# Pick a free display number (other sessions may use Xvfb too).
for n in $(seq 90 140); do [ -e /tmp/.X$n-lock ] || { D=":$n"; break; }; done
Xvfb "$D" -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 &
XVFB=$!
sleep 2
export DISPLAY="$D"
xset b off 2>/dev/null || true

# Throwaway home and data folder with no real user data in it.
TH=$(mktemp -d /var/tmp/nodexity-home.XXXX)
chmod 755 "$TH"
[ "$RUN_AS" != root ] && chown "$RUN_AS" "$TH"
LOG="$OUT/app.log"
FLAGS="--mute-audio"
[ "$RUN_AS" = root ] && FLAGS="$FLAGS --no-sandbox"
[ -f "$BIN" ] && [[ "$BIN" == *.AppImage ]] && export APPIMAGE_EXTRACT_AND_RUN=1

unset DBUS_SESSION_BUS_ADDRESS
ENVV="HOME=$TH NODEXITY_DATA_DIR=$TH/.nodexity DISPLAY=$D GDK_BACKEND=x11 \
XDG_CONFIG_HOME=$TH/.config XDG_RUNTIME_DIR=$TH APPIMAGE_EXTRACT_AND_RUN=${APPIMAGE_EXTRACT_AND_RUN:-0} \
ELECTRON_ENABLE_LOGGING=1 PULSE_SERVER=none"
if [ "$RUN_AS" = root ]; then
  env $ENVV "$BIN" $FLAGS >"$LOG" 2>&1 &
else
  runuser -u "$RUN_AS" -- env $ENVV "$BIN" $FLAGS >"$LOG" 2>&1 &
fi
PID=$!
echo "launch: pid $PID on $D, home $TH"

sleep "$WAIT"
RESULT=0
if kill -0 $PID 2>/dev/null; then echo "OK: running after ${WAIT}s"; else echo "FAIL: exited early"; RESULT=1; fi
WIN=$(xdotool search --onlyvisible --name Nodexity 2>/dev/null | head -1)
[ -z "$WIN" ] && { echo "FAIL: no visible Nodexity window"; RESULT=1; }
echo "window: ${WIN:-none} $( [ -n "$WIN" ] && xdotool getwindowname "$WIN" ) $( [ -n "$WIN" ] && xdotool getwindowgeometry "$WIN" | tr '\n' ' ')"
import -display "$D" -window root "$OUT/screen-1.png" && echo "screenshot: $OUT/screen-1.png"

sleep "$ALIVE"
if kill -0 $PID 2>/dev/null; then echo "OK: still running after $((WAIT+ALIVE))s"; else echo "FAIL: died before $((WAIT+ALIVE))s"; RESULT=1; fi
import -display "$D" -window root "$OUT/screen-2.png"
echo "data dir: $(cd "$TH" && find .nodexity -maxdepth 2 2>/dev/null | tr '\n' ' ')"
[ -d "$TH/.nodexity" ] || echo "NOTE: nothing created in NODEXITY_DATA_DIR yet"

# Quit: SIGTERM to the main process (Electron quits normally on SIGTERM), wait up to 20 s.
# runuser kills its child hard on SIGTERM, and the AppImage runtime does not pass it on,
# so find the Electron main process (the one without --type=) and signal it directly.
APPPID=""
for p in $(pgrep -x nodexity-deskto); do
  [ "$RUN_AS" != root ] && [ "$(stat -c %U /proc/$p)" != "$RUN_AS" ] && continue
  tr '\0' ' ' </proc/$p/environ 2>/dev/null | grep -q "HOME=$TH " || continue
  tr '\0' ' ' </proc/$p/cmdline | grep -q -- '--type=' || { APPPID=$p; break; }
done
echo "quit: SIGTERM to app main pid ${APPPID:-not found}"
kill -TERM "${APPPID:-$PID}" 2>/dev/null
for i in $(seq 1 20); do kill -0 "${APPPID:-$PID}" 2>/dev/null || break; sleep 1; done
if kill -0 "${APPPID:-$PID}" 2>/dev/null; then
  echo "FAIL: still running 20s after SIGTERM, killing"; kill -KILL "${APPPID:-$PID}" $PID; RESULT=1
else
  echo "quit: main process gone after ${i}s"
fi
wait $PID; echo "launcher exit code: $?"
sleep 1
LEFT=""
for p in $(pgrep -x nodexity-deskto; pgrep -f Nodexity.AppImage); do
  tr '\0' ' ' </proc/$p/environ 2>/dev/null | grep -q "HOME=$TH " && LEFT="$LEFT $p"
done
[ -n "$LEFT" ] && { echo "FAIL: leftover processes:$LEFT"; ps -o pid,args -p ${LEFT// /,} ; kill -KILL $LEFT; RESULT=1; }

kill $XVFB 2>/dev/null; wait $XVFB 2>/dev/null
rm -rf "$TH"
echo "--- last log lines ---"; tail -25 "$LOG"
exit $RESULT
