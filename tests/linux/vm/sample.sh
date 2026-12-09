# sample.sh LABEL SECONDS : background; per-thread CPU of the app, its web process and java, one line per second when >= 2%.
L="$1"; N="${2:-60}"; O=/mnt/nx/out/$L.txt
setsid sh -c "date +%T > $O; free -m | sed -n 2p >> $O; top -H -b -d 1 -n $N -w 200 | awk '/^top -/{t=\$3} \$9+0>=2 && (/nodexity|WebKit|Compositor|java|Thread|Receive|gmain|tokio/) {print t, \$1, \$9\"%\", \$12}' >> $O; echo --- >> $O; free -m | sed -n 2p >> $O; date +%T >> $O" >/dev/null 2>&1 &
