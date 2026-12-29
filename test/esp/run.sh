#!/bin/bash
# Runs esp-sync against plain directories, a full tmpfs at /small and a FAT image made with mtools.
set -uo pipefail
export WORK=/tmp/work
sync=/esp-sync
esp=$WORK/esp
state=$WORK/state
deploys=$WORK/deploys
old=$deploys/default/deploy/a.0/usr/lib/pspi/esp
new=$deploys/default/deploy/b.0/usr/lib/pspi/esp
failed=0

check() {
    if "${@:2}"; then
        echo "ok: $1"
    else
        echo "FAIL: $1"
        failed=1
    fi
}

payload() {
    mkdir -p "$1/pspi/overlays"
    for f in start4.elf fixup4.dat start4x.elf fixup4x.dat pspi/rpi-u-boot.bin pspi/bcm2711-rpi-cm4.dtb pspi/splash-prev.bmp pspi/overlays/pspi-usb.dtbo; do
        { echo "$2 $f"; head -c 5000 /dev/urandom; } > "$1/$f"
    done
    printf 'os_prefix=pspi/\n# %s\ninclude lcd.txt\ninclude pspi.txt\n' "$2" > "$1/config.txt"
    printf 'enable_dpi_lcd=1\n' > "$1/lcd.txt"
    printf '[cm4]\ndtoverlay=pspi-usb\n[cm5]\ndtoverlay=pspi-usb\n' > "$1/pspi.txt"
}

# A card made from the old image, with the files a user or bootupd added. $1 = fresh also forgets the state.
card() {
    rm -rf "$esp" "$state"
    mkdir -p "$state" "$esp/EFI/fedora"
    cp -r "$old/." "$esp/"
    echo grub > "$esp/EFI/fedora/grub.cfg"
    echo mine > "$esp/pspi.txt.peripheral"
    echo mine > "$esp/pspi/rpi-u-boot.bin.prev"
    : > "$WORK/unsynced"
    echo 0 > "$WORK/count"
}

run() {
    $sync "$1" "$esp" "$state" "$deploys" > "$WORK/log" 2>&1
}

same() {
    (cd "$1" && find . -type f | sort | while read -r f; do cmp -s "$1/$f" "$2/$f" || echo "$f"; done) > "$WORK/diff"
    [ ! -s "$WORK/diff" ]
}

extras() {
    [ "$(cat "$esp/EFI/fedora/grub.cfg" "$esp/pspi.txt.peripheral" "$esp/pspi/rpi-u-boot.bin.prev")" = $'grub\nmine\nmine' ]
}

clean() {
    [ ! -e "$state/busy" ] && [ ! -e "$esp/pspi/overlays/pspi-sync" ] && [ ! -e "$esp/pspi-backup.new" ]
}

listing() {
    find "$esp" "$state/installed" -printf '%p %s %C@ %i\n' | sort
}

logged() {
    grep -qF -- "$1" "$WORK/log"
}

rm -rf "$WORK"
mkdir -p "$WORK"
payload "$old" old
payload "$new" new
echo new > "$new/pspi/overlays/pspi-new.dtbo"

card
run "$new"
check "first sync succeeds" [ $? = 0 ]
check "first sync matches the image" same "$new" "$esp"
check "first sync keeps the old files as backup" same "$old" "$esp/pspi-backup"
check "first sync keeps unknown files" extras
check "first sync cleans up" clean
check "first sync logs the U-Boot change" logged "updated pspi/rpi-u-boot.bin"
order=$(sed -n 's/^updated //p' "$WORK/log" | tr '\n' ' ')
echo "order: $order"
check "overlays go first, U-Boot and config.txt last" [ "${order#pspi/bcm}" != "$order" ]
check "config.txt is the last file" [ "${order%config.txt }" != "$order" ]
check "firmware pairs stay together" grep -q "fixup4.dat start4.elf fixup4x.dat start4x.elf pspi/rpi-u-boot.bin" <<< "$order"

before=$(listing)
run "$new"
check "no change succeeds" [ $? = 0 ]
check "no change writes nothing" [ "$before" = "$(listing)" ]
check "no change logs nothing" [ ! -s "$WORK/log" ]

run "$old"
check "rollback to the older image matches it" same "$old" "$esp"
check "rollback backup is the newer set" cmp -s "$new/pspi/rpi-u-boot.bin" "$esp/pspi-backup/pspi/rpi-u-boot.bin"

touch "$esp/pspi-prev"
before=$(listing)
run "$new"
check "L and R boot leaves everything alone" [ "$before" = "$(listing)" ]

card
head -c 700 "$new/pspi/rpi-u-boot.bin" > "$esp/pspi/rpi-u-boot.bin"
cp "$new/start4.elf" "$esp/start4.elf"
rm "$esp/pspi/overlays/pspi-usb.dtbo"
run "$new"
check "partial copy is completed" same "$new" "$esp"

card
sed -i 's/dtoverlay=pspi-usb/dtoverlay=dwc2,dr_mode=peripheral/' "$esp/pspi.txt"
run "$new"
check "hand set peripheral mode moves to pspi-usb" same "$new" "$esp"
check "the replaced pspi.txt is in the backup" grep -q peripheral "$esp/pspi-backup/pspi.txt"
sed -i 's/dtoverlay=pspi-usb/dtoverlay=dwc2,dr_mode=peripheral/' "$esp/pspi.txt"
run "$new"
check "peripheral mode set again later is kept" grep -q peripheral "$esp/pspi.txt"

card
echo "arm_freq=1200" >> "$esp/config.txt"
echo "# mine" >> "$esp/pspi.txt"
sed -i 's/dtoverlay=pspi-usb/dtoverlay=dwc2,dr_mode=peripheral/' "$esp/pspi.txt"
cp "$esp/config.txt" "$esp/pspi.txt" "$WORK/"
run "$new"
check "edited config.txt is kept" cmp -s "$WORK/config.txt" "$esp/config.txt"
check "edited pspi.txt is kept" cmp -s "$WORK/pspi.txt" "$esp/pspi.txt"
check "edited files are logged" logged "kept config.txt, it was edited by hand"
check "the other files still update" cmp -s "$new/pspi/rpi-u-boot.bin" "$esp/pspi/rpi-u-boot.bin"
cp "$old/config.txt" "$esp/config.txt"
run "$new"
check "config.txt updates again once the edit is undone" cmp -s "$new/config.txt" "$esp/config.txt"

card
rm "$esp/config.txt"
run "$new"
check "a boot partition without config.txt is refused" [ $? = 1 ]
check "and left alone" same "$old/pspi" "$esp/pspi"

# The first real card: no record, text files no image on the card knows, a hand copied U-Boot and many backups.
real() {
    card
    echo "boot_delay=1" >> "$esp/config.txt"
    echo "dpi_group=2" >> "$esp/lcd.txt"
    cp "$new/pspi.txt" "$esp/pspi.txt"
    echo candidate > "$esp/pspi/rpi-u-boot.bin"
    for f in config.txt.bootdelay config.txt.orig lcd.txt.c1 lcd.txt.orig lcd.txt.sync pspi.txt.orig uboot.env.cand3 uboot.env.orig ubootefi.var \
        pspi/rpi-u-boot.bin.8bit pspi/rpi-u-boot.bin.fedora pspi/splash-prev.bmp.8bit; do
        echo "keep $f" > "$esp/$f"
    done
    rm -rf "$WORK/before"
    cp -r "$esp" "$WORK/before"
}
kept() {
    (cd "$WORK/before" && find . -type f) | while read -r f; do
        if { [ ! -e "$new/$f" ] || [ "$f" = ./config.txt ] || [ "$f" = ./lcd.txt ]; } && ! cmp -s "$WORK/before/$f" "$esp/$f"; then
            echo "$f"
        fi
    done > "$WORK/diff"
    [ ! -s "$WORK/diff" ]
}
real
run "$new"
check "real card: sync succeeds" [ $? = 0 ]
check "real card: unknown config.txt, lcd.txt and every backup file are untouched" kept
check "real card: both kept files are logged" [ "$(grep -c '^kept' "$WORK/log")" = 2 ]
check "real card: U-Boot is updated" cmp -s "$new/pspi/rpi-u-boot.bin" "$esp/pspi/rpi-u-boot.bin"
check "real card: the old U-Boot is in the backup" [ "$(cat "$esp/pspi-backup/pspi/rpi-u-boot.bin")" = candidate ]
check "real card: the kept files are not recorded as ours" [ "$(grep -cE ' (config|lcd)\.txt$' "$state/installed")" = 0 ]
before=$(listing)
run "$new"
check "real card: the second run writes nothing" [ "$before" = "$(listing)" ]

esp=/small/esp
card
head -c 60000 /dev/zero > /small/filler
cat /dev/zero > /small/rest 2> /dev/null
truncate -s -16384 /small/rest
run "$new"
check "full disk fails" [ $? != 0 ]
check "full disk leaves the old files" same "$old" "$esp"
check "full disk cleans up" clean
check "full disk is logged" logged "boot partition left as it was"
rm /small/filler /small/rest
run "$new"
check "it updates once there is space" same "$new" "$esp"
esp=$WORK/esp

export PATH=/test/bin:$PATH
whole() {
    (cd "$new" && find . -type f) | while read -r f; do
        fine=no
        if cmp -s "$new/$f" "$esp/$f" || cmp -s "$old/$f" "$esp/$f"; then
            fine=yes
        fi
        if [ ! -e "$old/$f" ] && [ ! -e "$esp/$f" ]; then
            fine=yes
        fi
        if [ "$fine" = no ]; then
            echo "$f"
        fi
    done > "$WORK/broken"
    [ ! -s "$WORK/broken" ]
}
cut() {
    : > "$WORK/unsynced"
    echo 0 > "$WORK/count"
    CUT=$1 $sync "$new" "$esp" "$state" "$deploys" > "$WORK/log" 2>&1
}
quiet() {
    if ! "${@:2}"; then
        echo "FAIL: $1"
        cat "$WORK/log" "$WORK/broken" "$WORK/diff"
        failed=1
    fi
}
card
cut 0
steps=$(cat "$WORK/count")
runs=0
for ((i = 1; i <= steps; i++)); do
    for j in 0 $((i % 7 + 1)) $((i % 29 + 8)) $((i % 31 + 37)); do
        card
        cut "$i" 2> /dev/null
        quiet "cut at $i left a broken file" whole
        if [ "$j" -gt 0 ]; then
            cut "$j" 2> /dev/null
            quiet "cuts at $i and $j left a broken file" whole
        fi
        cut 0
        quiet "cuts at $i and $j do not recover" same "$new" "$esp"
        quiet "cuts at $i and $j lost the old backup" same "$old" "$esp/pspi-backup"
        quiet "cuts at $i and $j left work files" clean
        quiet "cuts at $i and $j touched unknown files" extras
        runs=$((runs + 1))
    done
done
echo "cut power at each of $steps steps, $runs runs"
for ((i = 1; i <= steps; i++)); do
    real
    cut "$i" 2> /dev/null
    quiet "real card: cut at $i touched a kept file" kept
    if ! cmp -s "$new/pspi/rpi-u-boot.bin" "$esp/pspi/rpi-u-boot.bin" && [ "$(cat "$esp/pspi/rpi-u-boot.bin")" != candidate ]; then
        echo "FAIL: real card: cut at $i broke U-Boot"
        failed=1
    fi
    cut 0
    quiet "real card: cut at $i does not recover" cmp -s "$new/pspi/rpi-u-boot.bin" "$esp/pspi/rpi-u-boot.bin"
    quiet "real card: recovery from $i touched a kept file" kept
    quiet "real card: cut at $i left work files" clean
done
echo "real card: cut power at each step"
PATH=${PATH#/test/bin:}

# A cut inside a FAT rename leaves two entries on the same clusters. fsck.fat must empty the staged one, never the live one.
fat=$WORK/fat.img
for target in start4.elf pspi/rpi-u-boot.bin pspi/overlays/pspi-usb.dtbo; do
    rm -f "$fat"
    truncate -s 64M "$fat"
    mkfs.fat -F 32 "$fat" > /dev/null
    mmd -i "$fat" ::pspi ::pspi/overlays ::pspi/overlays/pspi-sync
    head -c 9000 /dev/urandom > "$WORK/data"
    mcopy -i "$fat" "$WORK/data" ::pspi/overlays/pspi-sync/STAGED.BIN
    mcopy -i "$fat" "$WORK/data" "::$target"
    python3 /test/crosslink.py "$fat" STAGED.BIN "$WORK/data"
    fsck.fat -a "$fat" > "$WORK/fsck"
    code=$?
    check "fsck.fat repairs a cut rename of $target" [ "$code" = 1 ]
    check "fsck.fat found shared clusters" grep -q "share clusters" "$WORK/fsck"
    mcopy -n -i "$fat" "::$target" "$WORK/after"
    check "$target survives" cmp -s "$WORK/data" "$WORK/after"
    rm -f "$WORK/after"
    fsck.fat -n "$fat" > "$WORK/fsck"
    check "the image is clean afterwards" [ $? = 0 ]
done
exit $failed
