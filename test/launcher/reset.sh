#!/bin/bash
# Runs the factory reset script as root on made up files in a throwaway container and checks what it erased and kept.
set -eu
failed=0
data=/var/mnt/data
ini=$data/saves/ppsspp/PSP/SYSTEM
gone="/var/home/pspi/.config/a /var/home/pspi/.pcsx/memcards /etc/NetworkManager/system-connections/a /var/lib/bluetooth/a/b /var/lib/pspi-gamepad/brightness /etc/sysconfig/regdomain $ini/ppsspp.ini /var/lib/pspi-reset"
kept="$data/saves/pcsx/memcards/card1.mcd $data/roms/psp/a.iso $ini/CACHE/a"
for f in $gone $kept; do
    mkdir -p "$(dirname "$f")"
    [ "$f" = /var/home/pspi/.pcsx/memcards ] || touch "$f"
done
ln -s $data/saves/pcsx/memcards /var/home/pspi/.pcsx/memcards
/usr/libexec/pspi/reset
for f in $gone; do
    if [ -e "$f" ] || [ -L "$f" ]; then
        echo "FAIL: the reset left $f"
        failed=1
    fi
done
for f in $kept; do
    if [ ! -e "$f" ]; then
        echo "FAIL: the reset erased $f"
        failed=1
    fi
done
if [ "$failed" = 0 ]; then
    echo "ok: the reset erased the settings and kept the saves"
fi
exit $failed
