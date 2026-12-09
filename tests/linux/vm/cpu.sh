# cpu.sh LABEL SECS : starts cpu_run.sh in the background (average CPU per thread over SECS, output /mnt/nx/out/LABEL.txt)
setsid bash /mnt/nx/cpu_run.sh "$1" "${2:-60}" >/dev/null 2>&1 &
