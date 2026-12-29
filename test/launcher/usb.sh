#!/bin/bash
# Renders Settings > USB Storage and the storage screen against the fake systemctl in bin/ and a fake configfs gadget.
set -eu
export PATH=/test/bin:$PATH SDL_VIDEODRIVER=offscreen XDG_CONFIG_HOME=/tmp/config
bin=/src/target/container/release/pspi-launcher
failed=0

# Renders screen $1 after keys $2, with the fake gadget and the systemctl log in /tmp/usb-$1.
shot() {
    mkdir -p "/tmp/usb-$1"
    touch "/tmp/usb-$1/log"
    if PSPI_ROOT=/tmp/usb-$1 $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png" > "/out/$1.log"; then
        echo "rendered /out/$1.png"
    else
        echo "FAIL: $1 exited $?"
        failed=1
    fi
}

# Checks that the systemctl log of screen $1 has $2 exactly $3 times.
ran() {
    count=$(grep -cxF -- "$2" "/tmp/usb-$1/log" || true)
    if [ "$count" = "$3" ]; then
        echo "ok: $1 ran $2 $3 times"
    else
        echo "FAIL: $1 ran $2 $count times, not $3"
        failed=1
    fi
}

# Checks that the gadget of screen $1 is bound to $2, empty for unbound.
bound() {
    udc=$(cat "/tmp/usb-$1/sys/kernel/config/usb_gadget/pspi/UDC" 2> /dev/null || true)
    if [ "$udc" = "$2" ]; then
        echo "ok: $1 gadget bound to '$2'"
    else
        echo "FAIL: $1 gadget bound to '$udc', not '$2'"
        failed=1
    fi
}

usb=
wait=......
start="start pspi-usb-storage.service"
stop="stop pspi-usb-storage.service"

shot usb "$usb$wait"
ran usb "systemctl $start" 0
shot storage "${usb}a$wait"
ran storage "systemctl $start" 1
bound storage dummy_udc.0
USB_HOST=no shot waiting "${usb}a$wait"
shot blocked "${usb}a${wait}bblrrudb$wait"
ran blocked "systemctl $stop" 0
bound blocked dummy_udc.0
if grep -q mgba /out/blocked.log; then
    echo "FAIL: blocked launched a game"
    failed=1
fi
shot back "${usb}a${wait}a$wait"
shot right "r$wait"
ran right "systemctl $start" 0
ran back "systemctl $stop" 1
bound back ""
USB_FAIL=1 shot failed "${usb}a$wait"
bound failed ""

mkdir -p /tmp/usb-resumed
PSPI_ROOT=/tmp/usb-resumed systemctl start pspi-usb-storage.service
shot resumed "$wait"
bound resumed dummy_udc.0

mkdir -p /tmp/usb-ejected
touch /tmp/usb-ejected/log
PSPI_ROOT=/tmp/usb-ejected $bin --config /src/config.toml --month 7 --frames 300 --keys "${usb}a" --screenshot /out/ejected.png > /out/ejected.log &
sleep 3
bound ejected dummy_udc.0
echo > /tmp/usb-ejected/sys/kernel/config/usb_gadget/pspi/functions/mass_storage.0/lun.0/file
wait $!
echo "rendered /out/ejected.png, the computer ejected the drive while it was open"
ran ejected "systemctl $stop" 1
bound ejected ""

for log in /tmp/usb-*/log; do
    if grep -q UNHANDLED "$log"; then
        grep UNHANDLED "$log"
        failed=1
    fi
    cp "$log" "/out/systemctl-$(basename "$(dirname "$log")").log"
done
exit $failed
