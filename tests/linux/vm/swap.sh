mkdir -p /mnt/nx/out; cd "$HOME"; pkill -x zenity; pkill -9 -x nodexity; sleep 3; rm -f Full.AppImage; cp /mnt/nx/Full.AppImage . && chmod +x Full.AppImage
setsid ./Full.AppImage >/mnt/nx/out/full2.log 2>&1 &
