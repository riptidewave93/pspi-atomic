#!/bin/bash
set -eu
export HOME=/tmp XDG_RUNTIME_DIR=/tmp/rt WLR_BACKENDS=headless WLR_RENDERER=pixman LIBGL_ALWAYS_SOFTWARE=1
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
cd /out

pipewire > pipewire.log 2>&1 &
sleep 1
wireplumber > wireplumber.log 2>&1 &
sleep 2
pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=pspi-test media.class=Audio/Sink object.linger=1 audio.position=[FL FR] }' > /dev/null

labwc -C /usr/share/pspi/labwc -S "/usr/bin/pspi-launcher --fullscreen" > labwc.log 2>&1 &
for i in $(seq 50); do
    if [ -S "$XDG_RUNTIME_DIR/wayland-0" ]; then
        break
    fi
    sleep 0.2
done
export WAYLAND_DISPLAY=wayland-0
wlr-randr --output HEADLESS-1 --custom-mode 800x480
sleep 3
grim launcher.png

for i in 1 2 3 4 5 6; do
    wtype -k XF86AudioLowerVolume
    sleep 0.15
done
sleep 0.3
grim volume.png
wtype -k XF86AudioMute
sleep 0.3
grim muted.png
wpctl get-volume @DEFAULT_AUDIO_SINK@
