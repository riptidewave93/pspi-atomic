#!/bin/bash
# Renders Settings > Sound against the fake wpctl in bin/ and the real volume script, and Settings > About against fake files.
set -eu
export PATH=/test/bin:$PATH SDL_VIDEODRIVER=offscreen PSPI_ROOT=/tmp/root XDG_CONFIG_HOME=/tmp/config
bin=/src/target/container/release/pspi-launcher
failed=0

# Renders screen $1 after keys $2, with wpctl state in /tmp/wpctl-$1 and the lines sent to the OSD FIFO in /tmp/wpctl-$1/osd.
shot() {
    mkdir -p "/tmp/wpctl-$1"
    mkfifo "/tmp/wpctl-$1/pspi-osd"
    cat <> "/tmp/wpctl-$1/pspi-osd" > "/tmp/wpctl-$1/osd" &
    local reader=$!
    if WPCTL_STATE=/tmp/wpctl-$1 XDG_RUNTIME_DIR=/tmp/wpctl-$1 $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png"; then
        echo "rendered /out/$1.png"
    else
        echo "FAIL: $1 exited $?"
        failed=1
    fi
    sleep 0.1
    kill "$reader"
}

# Checks that the last line of file $2 of screen $1 is $3.
expect() {
    if [ "$(tail -n 1 "/tmp/wpctl-$1/$2" 2> /dev/null)" = "$3" ]; then
        echo "ok: $1 $2 is $3"
    else
        echo "FAIL: $1 $2 is $(tail -n 1 "/tmp/wpctl-$1/$2" 2> /dev/null), not $3"
        failed=1
    fi
}

ran() {
    if grep -qxF -- "$2" "/tmp/wpctl-$1/log"; then
        echo "ok: $1 ran $2"
    else
        echo "FAIL: $1 did not run $2"
        failed=1
    fi
}

sound=dddda..
wait=......

shot sound "$sound$wait"
expect sound vol-41 40
shot louder "${sound}rrr$wait"
expect louder vol-41 55
expect louder osd 55
ran louder "wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"
shot quieter "${sound}lllllllll$wait"
expect quieter vol-41 0
ran quieter "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"
shot full "${sound}rrrrrrrrrrrrrr$wait"
expect full vol-41 100
shot muted "${sound}da$wait"
expect muted mute-41 1
expect muted osd "40 muted"
shot unmuted "${sound}da..ur$wait"
expect unmuted mute-41 0
expect unmuted vol-41 45
shot output "${sound}ddda$wait"
expect output default 46
ran output "wpctl set-default 46"
WPCTL_SINKS=bt XDG_STATE_HOME=/tmp/state-bt shot bluetooth "${sound}r$wait"
expect bluetooth vol-52 65
expect bluetooth osd "65 phones"
WPCTL_SINKS=bt WPCTL_STATE=/tmp/wpctl-bluetooth XDG_STATE_HOME=/tmp/state-bt XDG_RUNTIME_DIR=/tmp /usr/libexec/pspi/volume output
expect bluetooth vol-52 65
if [ "$(ls /tmp/state-bt/pspi)" = volume-bluetooth ]; then
    echo "ok: bluetooth left the speaker and headphone levels alone"
else
    echo "FAIL: bluetooth wrote $(ls /tmp/state-bt/pspi)"
    failed=1
fi
WPCTL_SINKS=one shot single "$sound$wait"
WPCTL_SINKS=none shot none "$sound$wait"

mkdir -p /tmp/wpctl-keys
WPCTL_STATE=/tmp/wpctl-keys XDG_RUNTIME_DIR=/tmp/wpctl-keys $bin --config /src/config.toml --month 7 --frames 300 --keys "$sound" --screenshot /out/keys.png &
sleep 2.5
for key in up up up mute; do
    WPCTL_STATE=/tmp/wpctl-keys XDG_RUNTIME_DIR=/tmp/wpctl-keys /usr/libexec/pspi/volume "$key"
done
wait $!
echo "rendered /out/keys.png, the hardware keys set 55% muted while it was open"
expect keys vol-41 55
polls=$(grep -c "wpctl status" /tmp/wpctl-keys/log)
if [ "$polls" -ge 6 ]; then
    echo "ok: keys polled wpctl status $polls times"
else
    echo "FAIL: keys polled wpctl status only $polls times"
    failed=1
fi

for log in /tmp/wpctl-*/log; do
    if grep -q UNHANDLED "$log"; then
        grep UNHANDLED "$log"
        failed=1
    fi
    cp "$log" "/out/$(basename "$(dirname "$log")").log"
done

if grep -qaE '[0-9]{8}\.[0-9]{4}\.(nogit|[0-9a-f]{7,})' $bin; then
    echo "ok: the binary embeds $(grep -aoE '[0-9]{8}\.[0-9]{4}\.(nogit|[0-9a-f]{7,})' $bin | head -1)"
else
    echo "FAIL: the binary has no build version"
    failed=1
fi

mkdir -p "$PSPI_ROOT/usr/lib"
printf 'NAME="Fedora Linux"\nVERSION_ID=45\nPRETTY_NAME="Fedora Linux 45 (Forty Five)"\nIMAGE_VERSION=20261213.1405.1a2b3c4\n' > "$PSPI_ROOT/usr/lib/os-release"
shot about "dddddddda$wait"
shot about-storage "dddddddda..ddd"
PSPI_ROOT=/tmp/bare shot about-missing "dddddddda$wait"
exit $failed
