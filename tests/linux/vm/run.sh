# run.sh [keep]  : (re)start the app. Without "keep" the data folder is wiped first (fresh first run).
mkdir -p /mnt/nx/out; cd "$HOME"; pkill -x zenity; pkill -9 -x nodexity; pkill -9 -x java; sleep 3
[ -x Full.AppImage ] || { cp /mnt/nx/Full.AppImage . && chmod +x Full.AppImage; }
[ "$1" = keep ] || rm -rf ~/.nodexity ~/.local/share/com.nodexity.desktop ~/.config/com.nodexity.desktop
setsid ./Full.AppImage >/mnt/nx/out/full.log 2>&1 &
