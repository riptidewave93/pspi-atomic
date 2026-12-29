#!/bin/bash
# Drives the volume OSD in a headless labwc session through the real autostart and volume script, against the fake wpctl in bin/.
set -eu
export PATH=/test/bin:$PATH HOME=/tmp XDG_RUNTIME_DIR=/tmp/rt XDG_CONFIG_HOME=/tmp/config WPCTL_STATE=/tmp/wpctl PSPI_ROOT=/tmp/root WLR_BACKENDS=headless WLR_RENDERER=pixman
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
shm=$PSPI_ROOT/dev/shm/my_shm
mkdir -p "$(dirname "$shm")"
printf '\0\0\0\0\10' > "$shm"
cd /out
failed=0

labwc -C /usr/share/pspi/labwc -S "swaybg -m fill -i /bg/dunes.png" > labwc.log 2>&1 &
for i in $(seq 50); do
    if [ -S "$XDG_RUNTIME_DIR/wayland-0" ]; then
        break
    fi
    sleep 0.2
done
export WAYLAND_DISPLAY=wayland-0
wlr-randr --output HEADLESS-1 --custom-mode 800x480
wpctl status > /dev/null
sleep 1
grim /tmp/empty.png

# Sets the fake sink to volume $1 and mute $2, then runs the volume script.
volume() {
    echo "$1" > "$WPCTL_STATE/vol-41"
    echo "$2" > "$WPCTL_STATE/mute-41"
    /usr/libexec/pspi/volume
}

# Sends brightness level $1 to the OSD FIFO, as the gamepad daemon does.
bright() {
    echo "bright $1" 1<> "$XDG_RUNTIME_DIR/pspi-osd"
}

# Sets the gamepad status byte to octal $1, 0 with headphones in and 10 without, and tells the OSD as the gamepad daemon does.
plug() {
    printf "\\0\\0\\0\\0\\$1" > "$shm"
    echo output 1<> "$XDG_RUNTIME_DIR/pspi-osd"
}

# Checks that the fake sink is at volume $2 after step $1.
level() {
    if [ "$(cat "$WPCTL_STATE/vol-41")" = "$2" ]; then
        echo "ok: $1 at volume $2"
    else
        echo "FAIL: $1 at volume $(cat "$WPCTL_STATE/vol-41"), not $2"
        failed=1
    fi
}

# Runs the rest of the arguments as a command and saves the screen as $1.png.
shot() {
    local name=$1
    shift
    "$@"
    sleep 0.4
    grim "$name.png"
    echo "rendered /out/$name.png"
    if cmp -s "$name.png" /tmp/empty.png; then
        echo "FAIL: $name shows no OSD"
        failed=1
    fi
}

shot level-0 volume 0 0
shot level-25 volume 25 0
shot level-60 volume 60 0
shot level-100 volume 100 0
shot muted volume 40 1
shot bright-1 bright 1
shot bright-4 bright 4
shot bright-8 bright 8
mkdir -p "$XDG_CONFIG_HOME/pspi-launcher"
echo 'color = "#1f8a80"' > "$XDG_CONFIG_HOME/pspi-launcher/settings.toml"
shot teal volume 75 0
shot speaker volume 30 0
shot phones plug 0
level "first plug in" 30
shot phones-60 volume 60 0
shot phones-muted volume 60 1
shot unplugged plug 10
level "pulling the headphones" 30
echo 0 > "$WPCTL_STATE/mute-41"
shot plugged plug 0
level "plugging in again" 60

sleep 2
grim hidden.png
if cmp -s hidden.png /tmp/empty.png; then
    echo "ok: the OSD fades out"
else
    echo "FAIL: the OSD is still shown after 2 s"
    failed=1
fi

if grep -qx pspi-osd /proc/[0-9]*/comm; then
    echo "ok: pspi-osd is running"
else
    echo "FAIL: pspi-osd is not running"
    failed=1
fi

mkdir -m 700 /tmp/stale
mkfifo /tmp/stale/pspi-osd
for dir in /tmp/none /tmp/stale; do
    if XDG_RUNTIME_DIR=$dir timeout 2 /usr/libexec/pspi/volume up; then
        echo "ok: volume returns with no OSD reading $dir"
    else
        echo "FAIL: volume hung or failed with no OSD reading $dir"
        failed=1
    fi
done

exit $failed
