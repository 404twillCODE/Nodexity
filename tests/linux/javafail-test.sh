#!/bin/bash
# Runs ui-javafail.mjs with the computer's own Java hidden and the app's downloads sent through the script's own proxy.
H=$(cd "$(dirname "$0")" && pwd)
exec unshare -m bash -c 'mount -t tmpfs none /usr/lib/jvm && unset JAVA_HOME && HTTPS_PROXY=http://127.0.0.1:18080 NO_PROXY=127.0.0.1,localhost DRV=ui-javafail.mjs exec bash "$0/ui-test.sh"' "$H"
