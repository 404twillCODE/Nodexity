L="$1"; O=/mnt/nx/out/proc_$L.txt
setsid sh -c "date +%T > $O; free -m | sed -n 2p >> $O; top -b -n 2 -d 30 -w 200 | awk '/^top -/{n++} n==2 && NR>7 && \$9+0>=1 {print \$1, \$9\"%cpu\", \$6/1024\"MB-res\", \$12}' >> $O; date +%T >> $O" >/dev/null 2>&1 &
