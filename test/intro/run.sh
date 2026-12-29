#!/bin/bash
# Renders the launcher intro frame by frame, checks it and writes a contact sheet to out/intro.
set -eu
export SDL_VIDEODRIVER=offscreen XDG_CONFIG_HOME=/tmp/config HOME=/tmp
bin=/src/target/container/release/pspi-launcher
splash=/usr/share/plymouth/themes/pspi/splash.png
root=/tmp/root
frames=120

mkdir -p "$(dirname "$root$splash")" "$root/run/pspi" /tmp/frames
rsvg-convert -o "$root$splash" /splash.svg
cp "$root$splash" /tmp/frames/splash.png

# Renders $1 with keys $2 and extra flags from $3 on, one PNG per frame.
render() {
    dir=/tmp/frames/$1 keys=$2
    shift 2
    mkdir -p "$dir"
    rm -f "$root/run/pspi/launcher-up"
    PSPI_ROOT=$root $bin --config /src/config.toml --month 7 --keys "$keys" --frames $frames --screenshot "$dir/%.png" "$@"
}

render off "" &
render intro "" --intro &
render key-off ..r &
render key ..r --intro &
wait

test -e "$root/run/pspi/launcher-up"
mkdir -p /tmp/frames/again
PSPI_ROOT=$root $bin --config /src/config.toml --month 7 --intro --frames 1 --screenshot /tmp/frames/again/%.png
rm "$root$splash" "$root/run/pspi/launcher-up"
mkdir -p /tmp/frames/bare
PSPI_ROOT=$root $bin --config /src/config.toml --month 7 --intro --frames 1 --screenshot /tmp/frames/bare/%.png

python3 /test/media.py
