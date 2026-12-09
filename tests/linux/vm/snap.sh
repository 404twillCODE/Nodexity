# snap.sh LABEL : memory, processes, listening ports, java command lines
{ date +%T; free -m | sed -n 2p; ps -eo pid,rss,pcpu,args --sort=-rss | head -8 | cut -c1-170; ss -ltn | grep -E ':25[0-9]{3}' ; } > /mnt/nx/out/$1.txt 2>&1
