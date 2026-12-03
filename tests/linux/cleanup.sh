#!/bin/bash
# Removes what the Linux test scripts created. Does not uninstall packages.
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
rm -rf /opt/nodexity-linux-test /opt/nodexity-rust-test /opt/nodexity-rust-target /var/tmp/nodexity-home.*
echo "cleanup: done"
