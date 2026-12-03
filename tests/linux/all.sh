#!/bin/bash
# Everything: install, build, test the screens and the updater. Run as root.
#   bash tests/linux/all.sh [SOURCE]
H=$(cd "$(dirname "$0")" && pwd)
bash $H/setup-ubuntu.sh && bash $H/build.sh ${1:+"$1"} || { echo "RESULT: build failed"; exit 1; }
for d in ui-drive ui-worlds ui-editor ui-typing ui-damaged ui-update; do DRV=$d.mjs bash $H/ui-test.sh 2>/dev/null | tee -a /opt/nodexity-rust-test/all.log; done
grep -q '^PASS' /opt/nodexity-rust-test/all.log && ! grep -q '^FAIL' /opt/nodexity-rust-test/all.log && echo "RESULT: passed" || { echo "RESULT: something failed"; exit 1; }
