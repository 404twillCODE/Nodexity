L="$1"; N="$2"; O=/mnt/nx/out/$L.txt
snap(){ for p in $(pgrep -x nodexity) $(pgrep -f WebKitWebProcess) $(pgrep -x java); do for t in /proc/$p/task/*; do tid=$(basename $t); echo "$p $tid $(sed 's/^[0-9]* (.*) //' $t/stat 2>/dev/null | awk '{print $12+$13}') $(cat $t/comm 2>/dev/null | tr ' ' _)"; done; done; }
snap > /tmp/a_$L; t0=$(date +%s%N); sleep "$N"; snap > /tmp/b_$L; t1=$(date +%s%N)
{ date +%T; free -m | sed -n 2p
  awk -v dt=$(( (t1 - t0) / 1000000 )) 'NR==FNR{a[$1" "$2]=$3; next} {k=$1" "$2; if (k in a) { d=($3-a[k])*10/dt*100; if (d>=1.5) printf "%.1f%% pid%s tid%s %s\n", d, $1, $2, $4 } }' /tmp/a_$L /tmp/b_$L | sort -rn
  echo "wall_ms=$(( (t1 - t0) / 1000000 ))"
  for p in $(pgrep -x nodexity) $(pgrep -f WebKitWebProcess); do echo "pid $p $(cat /proc/$p/comm) rss_mb=$(( $(awk '/VmRSS/{print $2}' /proc/$p/status) / 1024 ))"; done; } > "$O"
