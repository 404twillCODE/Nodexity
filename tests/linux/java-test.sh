#!/bin/bash
# Runs ui-java.mjs with the computer's own Java hidden (in a private mount namespace; nothing is changed outside it).
H=$(cd "$(dirname "$0")" && pwd)
exec unshare -m bash -c 'mount -t tmpfs none /usr/lib/jvm && unset JAVA_HOME && DRV=ui-java.mjs exec bash "$0/ui-test.sh"' "$H"
