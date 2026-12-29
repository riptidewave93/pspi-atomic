#!/bin/bash
# Renders a games list from fake files in roms/psp, the greyed system with no games, and checks the path each game launches with.
set -eu
export SDL_VIDEODRIVER=offscreen PSPI_ROOT=/tmp/root XDG_CONFIG_HOME=/tmp/config
bin=/src/target/container/release/pspi-launcher
roms=$PSPI_ROOT/var/mnt/data/roms/psp
failed=0

printf '#!/bin/sh\nprintf "%%s\\n" "$@" > /tmp/launched\n' > /tmp/emu
chmod +x /tmp/emu
printf '[theme]\n\n[[categories]]\nname = "Systems"\nicon = "pad"\n\n  [[categories.items]]\n  name = "PSP"\n  info = "PPSSPP"\n  icon = "handheld"\n  games = "psp"\n  extensions = ["iso", "cso", "chd", "pbp"]\n  command = "/tmp/emu"\n\n[[categories]]\nname = "Power"\nicon = "power"\n' > /tmp/games.toml

# Renders screen $1 after keys $2 and fails when the launcher exits non zero.
shot() {
    rm -f /tmp/launched
    if $bin --config /tmp/games.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png" 2> "/out/$1.log"; then
        echo "rendered /out/$1.png"
    else
        echo "FAIL: $1 exited $?"
        failed=1
    fi
}

# Checks that the last launch got exactly the argument $1.
launched() {
    if [ "$(cat /tmp/launched 2> /dev/null)" = "$1" ]; then
        echo "ok: launched $1"
    else
        echo "FAIL: launched '$(cat /tmp/launched 2> /dev/null)', not $1"
        failed=1
    fi
}

shot no-folder a
shot no-games-launch aa
if [ -e /tmp/launched ]; then
    echo "FAIL: a system with no games launched something"
    failed=1
fi
mkdir -p "$roms/Homebrew Demo" "$roms/Empty Folder"
touch "$roms/Alpha Quest.iso" "$roms/beta's run.CSO" "$roms/Gamma.chd" "$roms/Delta.pbp" "$roms/notes.txt" "$roms/Homebrew Demo/EBOOT.PBP"
shot list a
shot list-bottom adddd
shot launch-first aa
launched "$roms/Alpha Quest.iso"
shot launch-quote ada
launched "$roms/beta's run.CSO"
shot launch-eboot adddda
launched "$roms/Homebrew Demo/EBOOT.PBP"
printf '#!/bin/sh\nsleep 9\n' > /tmp/emu
shot opening aa
if ! cmp -s /out/launch-first.png /out/opening.png; then
    echo "ok: a slow game shows the opening pill"
else
    echo "FAIL: a slow game shows no opening pill"
    failed=1
fi
sed -i '1i start = "Power"' /tmp/games.toml
shot start .
if cmp -s /out/list.png /out/start.png; then
    echo "FAIL: the launcher ignores the start category"
    failed=1
else
    echo "ok: the launcher opens on the start category"
fi
sed -i 1d /tmp/games.toml
rm "$roms"/*.* "$roms/Homebrew Demo/EBOOT.PBP"
shot no-games a
exit $failed
