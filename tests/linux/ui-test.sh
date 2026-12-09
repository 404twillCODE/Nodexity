#!/bin/bash
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
renice -n 10 $$ >/dev/null # low priority, test servers included
# Leftovers of earlier runs: a live app makes a new one hand over to it and quit, and its server keeps running.
for p in $(ls /proc | grep -E '^[0-9]+$'); do c=$(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null); case "$c" in *nodexity-home.*|*/tmp/.mount_Nodexi*|nodexity*) kill -9 $p 2>/dev/null;; esac; done
# Runs ui-drive.mjs or ui-update.mjs against the built AppImage on a private Xvfb screen, with throwaway data.
#   DRV=ui-drive.mjs|ui-worlds.mjs|ui-editor.mjs|ui-damaged.mjs|ui-update.mjs TLANG=en_US.UTF-8 bash tests/linux/ui-test.sh
HERE=$(cd "$(dirname "$0")" && pwd); OUT=/opt/nodexity-rust-test/${DRV:-ui-drive.mjs}; OUT=${OUT%.mjs}; rm -rf $OUT; mkdir -p $OUT
export APP=$(ls /opt/nodexity-rust-target/release/bundle/appimage/*.AppImage | head -1) OUT
for n in $(seq 90 140); do [ -e /tmp/.X$n-lock ] || break; done
Xvfb :$n -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 & X=$!
sleep 1; TH=$(mktemp -d /var/tmp/nodexity-home.XXXX); mkdir -p $TH/run; chmod 700 $TH/run
export DISPLAY=:$n HOME=$TH XDG_RUNTIME_DIR=$TH/run XDG_CONFIG_HOME=$TH/.config XDG_DATA_HOME=$TH/.local/share XDG_CACHE_HOME=$TH/.cache \
 GDK_BACKEND=x11 PULSE_SERVER=none NODEXITY_DATA_DIR=$TH/data APPIMAGE_EXTRACT_AND_RUN=1 TAURI_AUTOMATION=true TAURI_WEBVIEW_AUTOMATION=true NO_AT_BRIDGE=1
export LANG=${TLANG:-en_US.UTF-8} LC_ALL=${TLANG:-en_US.UTF-8}; unset DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY
xset b off 2>/dev/null
openbox >/dev/null 2>&1 & A=$!; stalonetray --geometry 4x1+0+0 --grow-gravity NW >/dev/null 2>&1 & B=$!
sleep 1
cp $HERE/*.mjs $OUT/; export SHIM=/opt/nodexity-rust-test/repo/tests/ui/api-shim.js
timeout 2400 dbus-run-session -- bash -c "exec 2>>$OUT/dbus.log; WebKitWebDriver --port=4555 >$OUT/wd.log 2>&1 & W=\$!; sleep 2; node $OUT/${DRV:-ui-drive.mjs}; kill \$W"
# only processes that carry this run's throwaway HOME
for p in $(ls /proc | grep -E '^[0-9]+$'); do tr '\0' '\n' </proc/$p/environ 2>/dev/null | grep -qx "HOME=$TH" && [ $p != $$ ] && L="$L $p"; done
echo "left: $(ps -o comm= -p ${L// /,} 2>/dev/null | sort | uniq -c | tr '\n' ' ')"
kill $L 2>/dev/null; sleep 2; kill -9 $L $A $B $X 2>/dev/null
tail -5 $OUT/wd.log; rm -rf $TH
echo "screenshots: $OUT"
