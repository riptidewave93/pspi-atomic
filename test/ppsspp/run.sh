#!/bin/bash
set -eu
export HOME=/tmp XDG_RUNTIME_DIR=/tmp/rt WLR_BACKENDS=headless WLR_RENDERER=pixman
mkdir -p -m 700 "$XDG_RUNTIME_DIR"
cd /out

PPSSPPSDL --version | tee version.txt
if ldd /usr/bin/PPSSPPSDL | grep "not found"; then
    exit 1
fi

pipewire > pipewire.log 2>&1 &
sleep 1
wireplumber > wireplumber.log 2>&1 &
sleep 2
pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=pspi-test node.description=pspi-test media.class=Audio/Sink object.linger=1 audio.position=[FL FR] }' > /dev/null

labwc -C /usr/share/pspi/labwc -S "sleep 600" > labwc.log 2>&1 &
for i in $(seq 50); do
    if [ -S "$XDG_RUNTIME_DIR/wayland-0" ]; then
        break
    fi
    sleep 0.2
done
export WAYLAND_DISPLAY=wayland-0
wlr-randr --output HEADLESS-1 --custom-mode 800x480

/usr/libexec/pspi/ppsspp $(ls /game/* 2>/dev/null || true) > ppsspp.log 2>&1 &
ppsspp=$!
sleep 45
grim ppsspp.png
wpctl status | grep -A1 Streams | tee audio.txt
kill "$ppsspp"
sleep 15
kill -9 "$ppsspp" 2> /dev/null || true
cp /var/mnt/data/saves/ppsspp/PSP/SYSTEM/ppsspp.ini /var/mnt/data/saves/ppsspp/PSP/SYSTEM/controls.ini .
grep -E '^(GraphicsBackend|InternalResolution|FrameSkip|AutoFrameSkip|AnisotropyLevel|VerticalSync|FirstRun) ' ppsspp.ini
