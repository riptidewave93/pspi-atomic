#!/bin/bash
# Renders Settings > Theme: the custom color picker, hex entry, background images and wave styles, and checks settings.toml.
set -eu
export SDL_VIDEODRIVER=offscreen PSPI_ROOT=/tmp/root XDG_CONFIG_HOME=/tmp/config
bin=/src/target/container/release/pspi-launcher
settings=$XDG_CONFIG_HOME/pspi-launcher/settings.toml
failed=0

mkdir -p "$PSPI_ROOT/var/mnt/data/backgrounds"
cp /test/backgrounds/* "$PSPI_ROOT/var/mnt/data/backgrounds/"
printf "\xff\xd8\xff\xe0 not really a jpeg" > "$PSPI_ROOT/var/mnt/data/backgrounds/zz-broken.jpg"
echo "not an image" > "$PSPI_ROOT/var/mnt/data/backgrounds/notes.txt"

# Keys that type $1 on the hex keyboard, a 4x4 grid of 0-9a-f, then press Done.
hex() {
    local text=$1 r=0 c=0 out="" i n
    for ((i = 0; i < ${#text}; i++)); do
        n=$((16#${text:i:1}))
        while [ "$r" -lt $((n / 4)) ]; do out+=d; r=$((r + 1)); done
        while [ "$r" -gt $((n / 4)) ]; do out+=u; r=$((r - 1)); done
        while [ "$c" -lt $((n % 4)) ]; do out+=r; c=$((c + 1)); done
        while [ "$c" -gt $((n % 4)) ]; do out+=l; c=$((c - 1)); done
        out+=a
    done
    while [ "$r" -lt 4 ]; do out+=d; r=$((r + 1)); done
    printf '%srrrrrrrrra' "$out"
}

# Renders screen $1 after keys $2 and fails when the launcher exits non zero.
shot() {
    if $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png" 2> "/out/$1.log"; then
        echo "rendered /out/$1.png"
    else
        echo "FAIL: $1 exited $?"
        failed=1
    fi
}

expect() {
    if grep -qxF -- "$1" "$settings"; then
        echo "ok: settings has $1"
    else
        echo "FAIL: settings lacks $1"
        cat "$settings"
        failed=1
    fi
}

theme=ddddda
custom=${theme}addddddddddddda
wait=......

printf '[theme]\n\n[[categories]]\nname = "Systems"\nicon = "pad"\n\n[[categories]]\nname = "Power"\nicon = "power"\n' > /tmp/empty.toml
if $bin --config /tmp/empty.toml --month 7 --frames 160 --keys rlrarbla --screenshot /out/empty.png 2> /out/empty.log; then
    echo "ok: empty category"
else
    echo "FAIL: empty category exited $?"
    failed=1
fi
shot theme "$theme"
shot colors "${theme}a"
shot picker "${custom}rrrrrrrrrrdllllldrrrrr"
if [ -e "$settings" ]; then
    echo "FAIL: the open picker saved settings"
    failed=1
fi
shot cancel "${custom}rrrrrrrrrrb"
if [ -e "$settings" ]; then
    echo "FAIL: B in the picker saved settings"
    failed=1
fi
shot custom "${custom}rrrrrrrrrrdllllldrrrrra"
expect 'color = "#4860c9"'
shot colors-custom "${theme}a"

shot hex "${theme}aadddaxxxxxx$(hex a1b2c3 | sed 's/d*rrrrrrrrra$//')"
shot hex-done "${theme}aadddaxxxxxx$(hex a1b2c3)"
expect 'color = "#4860c9"'
shot hex-saved "${theme}aadddaxxxxxx$(hex a1b2c3)ua"
expect 'color = "#a1b2c3"'
shot hex-invalid "${theme}aadddaxxxxxx$(hex 12)"
expect 'color = "#a1b2c3"'

shot images "${theme}dad$wait"
shot image-png "${theme}dauuuuda$wait"
expect 'image = "dunes.png"'
shot image-jpeg "${theme}dauuuudda$wait"
expect 'image = "tiles.jpg"'
shot image-broken "${theme}dauuuuddda$wait"
expect 'image = "zz-broken.jpg"'
if grep -q "cannot load background.*zz-broken.jpg" /out/image-broken.log; then
    echo "ok: the broken image was reported"
else
    echo "FAIL: the broken image was not reported"
    failed=1
fi

styles=(Off Silk Wisp Dune Ribbon Veil Neon Dust)
waves=${theme}dda$(printf 'u%.0s' {1..9})
downs=dddddddd
shot monthly "${theme}a$(printf 'u%.0s' {1..14})a"
expect 'color = ""'
for i in "${!styles[@]}"; do
    shot "waves-${styles[i]}" "$waves${downs:0:i}a"
    expect "waves = \"${styles[i]}\""
done
shot image-pick "${theme}dauuuuda$wait"
expect 'image = "dunes.png"'
for i in "${!styles[@]}"; do
    shot "image-${styles[i]}" "$waves${downs:0:i}a$wait"
done
expect 'waves = "Dust"'
expect 'image = "dunes.png"'
expect 'color = ""'
shot restored "$wait"
cp "$settings" /out/settings.toml

rm -rf "$XDG_CONFIG_HOME"
mkdir -p "$XDG_CONFIG_HOME/pspi-launcher"
echo 'color = "#3f7f4a"' > "$settings"
shot old "$wait"
shot old-saved "${waves}dddda"
expect 'color = "#3f7f4a"'
expect 'waves = "Ribbon"'
if grep -q image "$settings"; then
    echo "FAIL: the old settings gained an image"
    failed=1
fi
exit $failed
