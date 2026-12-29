#!/bin/bash
# Renders Settings > Bluetooth against the fake BlueZ in bluez.py on a private bus and checks the calls it got.
set -eu
export PATH=/fakes:$PATH SDL_VIDEODRIVER=offscreen PSPI_ROOT=/tmp/root
bin=/usr/bin/pspi-launcher
failed=0
echo "test:x:$(id -u):$(id -g)::/tmp:/bin/bash" >> /etc/passwd

# Renders screen $1 after keys $2, with the BlueZ log in /tmp/bt-$1/log and settings.toml holding $3.
render() {
    export BT_STATE=/tmp/bt-$1 XDG_CONFIG_HOME=/tmp/bt-$1 WPCTL_STATE=/tmp/bt-$1/wpctl DBUS_SYSTEM_BUS_ADDRESS=unix:path=/tmp/bt-$1/bus
    mkdir -p "$BT_STATE/pspi-launcher" "$WPCTL_STATE"
    touch "$BT_STATE/log" "$WPCTL_STATE/log"
    printf '%s' "${3:-}" > "$BT_STATE/pspi-launcher/settings.toml"
    dbus-daemon --session --nofork --address="$DBUS_SYSTEM_BUS_ADDRESS" &
    timeout 10 sh -c 'until [ -S "$BT_STATE/bus" ]; do sleep 0.05; done'
    python3 /test/bluez.py &
    timeout 10 sh -c 'until [ -e "$BT_STATE/ready" ]; do sleep 0.05; done'
    timeout 60 $bin --config /config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png" 2> "/out/$1.err" || echo "FAIL: $1 exited $?"
    kill $(jobs -p)
    cp "$BT_STATE/log" "/out/$1.log"
}

# Runs render in the background, at most eight at a time.
shot() {
    while [ "$(jobs -rp | wc -l)" -ge 8 ]; do wait -n || true; done
    render "$@" &
}

# Checks that file $2 of screen $1 has line $3, or lacks it when $4 is "no".
expect() {
    local found=yes
    grep -qxF -- "$3" "/tmp/bt-$1/$2" || found=no
    if [ "$found" = "${4:-yes}" ]; then
        echo "ok: $1 $2 has $3: $found"
    else
        echo "FAIL: $1 $2 has $3: $found"
        failed=1
    fi
}

# Checks that the calls $2 of screen $1 came in that order.
order() {
    if [ "$(grep -xF -- "$2" "/tmp/bt-$1/log")" = "$2" ]; then
        echo "ok: $1 made its calls in order"
    else
        echo "FAIL: $1 made other calls"
        cat "/tmp/bt-$1/log"
        failed=1
    fi
}

hci=/org/bluez/hci0
phones=$hci/dev_AA_BB_CC_00_00_00
menu=dda...............
wait=..............................

shot off "$menu"
BT_ADAPTER=none shot none "$menu"
BT_BLOCKED=1 shot blocked "$menu"

shot on "${menu}a$wait"
BT_POWERED=1 shot turnoff "${menu}a$wait"
shot boot "$wait" "bluetooth = true"
shot stayoff "$wait" "bluetooth = false"

export BT_POWERED=1
shot list "${menu}$wait"
shot leave "${menu}${wait}b......"
shot device "${menu}${wait}da$wait"
shot pair "${menu}${wait}da...a$wait$wait"
BT_DELAY=30 shot pairing "${menu}${wait}da...a$wait"
shot pin "${menu}${wait}dda...a$wait"
shot pinned "${menu}${wait}dda...a${wait}dddrauulauradddladrrrrrra$wait$wait"
shot unpinned "${menu}${wait}dda...a${wait}b$wait"
shot confirm "${menu}${wait}ddddda...a$wait"
shot confirmed "${menu}${wait}ddddda...a${wait}a$wait$wait"
shot refused "${menu}${wait}ddddda...a${wait}b$wait"
shot show "${menu}${wait}ddda...a$wait"
shot cancel "${menu}${wait}ddda...a${wait}b$wait"
shot silent "${menu}${wait}dddda...a$wait$wait"

export BT_PAIRED=1
shot connect "${menu}${wait}da...a$wait$wait"
BT_CONNECT=fail shot unanswered "${menu}${wait}da...a$wait$wait"
export BT_CONNECTED=1
shot connected "${menu}${wait}da$wait"
shot disconnect "${menu}${wait}da...a$wait"
shot forget "${menu}${wait}da...da$wait"
wait

for name in $(ls /tmp | sed -n 's/^bt-//p'); do
    if [ ! -s "/out/$name.png" ]; then
        echo "FAIL: $name did not render"
        failed=1
    fi
done
expect off log StartDiscovery no
expect on log "set $hci Powered True"
expect on log StartDiscovery
expect on pspi-launcher/settings.toml "bluetooth = true"
expect turnoff log "set $hci Powered False"
expect turnoff pspi-launcher/settings.toml "bluetooth = false"
expect boot log "set $hci Powered True"
expect stayoff log "set $hci Powered True" no
expect leave log StopDiscovery
order pair "RegisterAgent KeyboardDisplay
Pair Cloud Phones
set $phones Trusted True
Connect Cloud Phones"
expect pair log StopDiscovery
expect pair wpctl/log "wpctl clear-default"
expect pinned log "Connect Old Speaker"
expect unpinned log "Connect Old Speaker" no
expect confirmed log "Connect Tilt Pad"
expect confirmed wpctl/log "wpctl clear-default" no
expect refused log "Connect Tilt Pad" no
expect cancel log CancelPairing
expect silent log "Connect Quiet Box" no
expect connect log "Connect Cloud Phones"
expect connect log "Pair Cloud Phones" no
expect disconnect log "Disconnect Cloud Phones"
expect forget log "RemoveDevice $phones"
exit $failed
