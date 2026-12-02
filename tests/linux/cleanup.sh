#!/bin/bash
# Removes everything the Linux test scripts created (build folder, throwaway homes,
# the nodexitytest user). Does not uninstall apt packages.
#   bash tests/linux/cleanup.sh
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
rm -rf /opt/nodexity-linux-test /opt/nodexity-rust-test /opt/nodexity-rust-target /var/tmp/nodexity-home.*
if id nodexitytest >/dev/null 2>&1 && ! pgrep -u nodexitytest >/dev/null; then
  userdel -r nodexitytest 2>/dev/null
fi
echo "cleanup: done"
