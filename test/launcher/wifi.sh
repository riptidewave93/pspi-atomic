#!/bin/bash
# Renders the launcher's Wi-Fi screens against the fake nmcli in bin/ and checks the nmcli calls it made.
set -eu
export PATH=/test/bin:$PATH XDG_CONFIG_HOME=/tmp/config SDL_VIDEODRIVER=offscreen PSPI_ROOT=/tmp/root
bin=/src/target/container/release/pspi-launcher
letters=(1234567890 qwertyuiop asdfghjkl- zxcvbnm_.@)
digits=(123 456 789 .0/,)
failed=0

# Fake kernel files under $PSPI_ROOT: rfkill soft block $1, wlp1s0 operstate $2, link quality $3. "none" removes them.
# eth0 sorts first but is not wireless, so the launcher must pick wlp1s0. AC sorts first but is not a battery, so BAT1 is shown.
radio() {
    rm -rf "$PSPI_ROOT"
    mkdir -p "$PSPI_ROOT/usr/share/zoneinfo" "$PSPI_ROOT/usr/lib/firmware"
    cp /usr/share/zoneinfo/iso3166.tab "$PSPI_ROOT/usr/share/zoneinfo/"
    cp /test/regulatory.db "$PSPI_ROOT/usr/lib/firmware/"
    mkdir -p "$PSPI_ROOT/sys/class/power_supply/AC" "$PSPI_ROOT/sys/class/power_supply/BAT1"
    echo Mains > "$PSPI_ROOT/sys/class/power_supply/AC/type"
    echo Battery > "$PSPI_ROOT/sys/class/power_supply/BAT1/type"
    echo 64 > "$PSPI_ROOT/sys/class/power_supply/BAT1/capacity"
    echo Discharging > "$PSPI_ROOT/sys/class/power_supply/BAT1/status"
    if [ "$1" = none ]; then
        return
    fi
    mkdir -p "$PSPI_ROOT/sys/class/rfkill/rfkill0" "$PSPI_ROOT/sys/class/net/eth0" "$PSPI_ROOT/sys/class/net/wlp1s0/wireless" "$PSPI_ROOT/proc/net"
    echo up > "$PSPI_ROOT/sys/class/net/eth0/operstate"
    echo wlan > "$PSPI_ROOT/sys/class/rfkill/rfkill0/type"
    echo "$1" > "$PSPI_ROOT/sys/class/rfkill/rfkill0/soft"
    echo 0 > "$PSPI_ROOT/sys/class/rfkill/rfkill0/hard"
    echo "$2" > "$PSPI_ROOT/sys/class/net/wlp1s0/operstate"
    printf 'Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE\n' > "$PSPI_ROOT/proc/net/wireless"
    printf ' face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22\n' >> "$PSPI_ROOT/proc/net/wireless"
    printf ' wlp1s0: 0000   %s.  -56.  -256        0      0      0      0     20        0\n' "$3" >> "$PSPI_ROOT/proc/net/wireless"
}

# Keys that type $1 on a fresh keyboard showing layout $2, then press Done.
typed() {
    local text=$1 r=0 c=0 out="" i ch tr tc rest
    local -n rows=$2
    for ((i = 0; i < ${#text}; i++)); do
        ch=${text:i:1}
        for tr in 0 1 2 3; do
            rest=${rows[tr]%%"$ch"*}
            if [ ${#rest} -lt ${#rows[tr]} ]; then
                tc=${#rest}
                break
            fi
        done
        while [ "$r" -lt "$tr" ]; do c=$(((2 * c + 1) * ${#rows[r + 1]} / (2 * ${#rows[r]}))); out+=d; r=$((r + 1)); done
        while [ "$r" -gt "$tr" ]; do c=$(((2 * c + 1) * ${#rows[r - 1]} / (2 * ${#rows[r]}))); out+=u; r=$((r - 1)); done
        while [ "$c" -lt "$tc" ]; do out+=r; c=$((c + 1)); done
        while [ "$c" -gt "$tc" ]; do out+=l; c=$((c - 1)); done
        out+=a
    done
    while [ "$r" -lt 4 ]; do out+=d; r=$((r + 1)); done
    printf '%srrrrrrrrra' "$out"
}

# Renders screen $1 after keys $2, with state from earlier calls in /tmp/nmcli-$1.
shot() {
    if [ -d "$PSPI_ROOT/sys/class/net/wlp1s0" ] && [ ! -f "/tmp/nmcli-$1/active" ] && [[ $1 != bar-* ]]; then
        echo down > "$PSPI_ROOT/sys/class/net/wlp1s0/operstate"
    fi
    NMCLI_STATE=/tmp/nmcli-$1 $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png"
    echo "rendered /out/$1.png"
}

# Starts screen $1 connected to Lantern Cafe, which is saved. Without $2 it also has the 5 GHz profile the launcher adds.
home() {
    mkdir -p "/tmp/nmcli-$1"
    NMCLI_STATE=/tmp/nmcli-$1 NMCLI_DELAY=0 nmcli -w 45 device wifi connect "Lantern Cafe" password letmein1 > /dev/null
    if [ -z "${2:-}" ]; then
        NMCLI_STATE=/tmp/nmcli-$1 nmcli connection clone id "Lantern Cafe" "Lantern Cafe 5 GHz" > /dev/null
        NMCLI_STATE=/tmp/nmcli-$1 nmcli connection modify id "Lantern Cafe 5 GHz" 802-11-wireless.band a connection.autoconnect-priority 10
    fi
    : > "/tmp/nmcli-$1/log"
}

uuid() {
    printf '%08x-0000-4000-8000-000000000000' "$(printf '%s' "$1" | cksum | cut -d' ' -f1)"
}

expect() {
    if grep -qF -- "$2" "/tmp/nmcli-$1/log"; then
        echo "ok: $1 ran $2"
    else
        echo "FAIL: $1 did not run $2"
        failed=1
    fi
}

open=da..........
wait=..........

radio none
shot bar-none ""
radio 1 down 0
shot bar-off ""
radio 0 down 0
shot bar-idle ""
radio 0 up 15
shot bar-weak ""
radio 0 up 40
shot bar-mid ""
radio 0 up 62
shot bar-strong ""

radio 1 down 0
mkdir -p /tmp/nmcli-off
touch /tmp/nmcli-off/off
shot off "$open"
if grep -q "rescan yes" /tmp/nmcli-off/log; then
    echo "FAIL: off scanned while the switch was off"
    failed=1
fi

radio 0 down 0
shot list "${open}ddd"
expect list "nmcli -t -f IN-USE,SSID,SECURITY,SIGNAL,FREQ device wifi list --rescan yes"

home connected
shot connected "$open"

home network
shot network "${open}a$wait"
expect network "nmcli -t -f ipv4.method,ipv4.addresses,ipv4.gateway,ipv4.dns,802-11-wireless.band connection show uuid"

shot keyboard "${open}ddda${wait}a$(typed abc letters | sed 's/d*rrrrrrrrra$//')"

shot symbols "${open}dddaa$(typed ab letters | sed 's/d*rrrrrrrrra$//')dllarrrau"

shot wrong "${open}dddaa$(typed abc letters)$wait$wait"
expect wrong "nmcli -w 45 device wifi connect Café Ünïcode ☕ password abc"

NMCLI_DELAY=20 shot connecting "${open}dddaa$(typed letmein1 letters)$wait"

shot joined "${open}dddaa$(typed letmein1 letters)$wait$wait"
expect joined "nmcli -w 45 device wifi connect Café Ünïcode ☕ password letmein1"
expect joined "nmcli connection clone id Café Ünïcode ☕ Café Ünïcode ☕ 5 GHz"
expect joined "nmcli connection modify id Café Ünïcode ☕ 5 GHz 802-11-wireless.band a connection.autoconnect-priority 10"

shot open "${open}da${wait}a$wait$wait"
expect open "nmcli -w 45 device wifi connect Guest: Lobby"

home static
shot static "${open}a${wait}da$(typed 192.168.1.50/24 digits)${wait}da$(typed 192.168.1.1 digits)$wait"
expect static "nmcli connection modify uuid"
expect static "ipv4.method manual ipv4.addresses 192.168.1.50/24"
expect static "ipv4.gateway 192.168.1.1"
expect static "nmcli device reapply wlan0"
expect static "nmcli connection modify uuid $(uuid "Lantern Cafe 5 GHz") ipv4.method manual ipv4.addresses 192.168.1.50/24"

home band
shot band "${open}a${wait}ddda$wait"

home only
shot only "${open}a${wait}ddda${wait}da$wait$wait"
expect only "nmcli connection delete uuid $(uuid "Lantern Cafe 5 GHz")"
expect only "nmcli connection modify uuid $(uuid "Lantern Cafe") 802-11-wireless.band a"

home legacy old
shot legacy "${open}a$wait$wait$wait"
expect legacy "nmcli connection clone uuid $(uuid "Lantern Cafe") Lantern Cafe 5 GHz"
expect legacy "nmcli connection modify id Lantern Cafe 5 GHz 802-11-wireless.band a connection.autoconnect-priority 10"
expect legacy "nmcli -w 45 connection up id Lantern Cafe 5 GHz"

home fast
NMCLI_STATE=/tmp/nmcli-fast nmcli device disconnect wlan0 > /dev/null
shot fast "${open}a${wait}a$wait$wait"
expect fast "nmcli -w 45 connection up uuid $(uuid "Lantern Cafe 5 GHz")"

home digits
shot digits "${open}a${wait}da$(typed 192.168.1 digits | sed 's/d*rrrrrrrrra$//')"

home badip
shot badip "${open}a${wait}da$(typed 300.1.1.1 digits)$wait"
expect badip "ipv4.addresses 300.1.1.1/24"

home forget
shot forget "${open}a${wait}dddda$wait$wait"
expect forget "nmcli connection delete uuid $(uuid "Lantern Cafe") uuid $(uuid "Lantern Cafe 5 GHz")"

home disconnect
shot disconnect "${open}a${wait}a$wait$wait"
expect disconnect "nmcli device disconnect wlan0"

shot hidden "${open}dddddddda$(typed attic letters)$(typed letmein1 letters)$wait$wait"
expect hidden "nmcli -w 45 device wifi connect attic password letmein1 hidden yes"

# Checks that the last country shot asked systemd for unit $2 and nothing else.
country() {
    if [ "$(cat "$PSPI_ROOT/log" 2> /dev/null)" = "$2" ]; then
        echo "ok: $1 ran ${2:-nothing}"
    else
        echo "FAIL: $1 ran $(cat "$PSPI_ROOT/log"), not ${2:-nothing}"
        failed=1
    fi
}
menu=${open}ddddddddd
radio 0 down 0
shot country "$menu"
echo US > "$PSPI_ROOT/country"
shot country-auto "$menu$wait"
shot country-groups "$menu${wait}ad"
shot country-list "$menu${wait}addaddd"
country country-list ""
shot country-right "$menu${wait}addar$wait"
country country-right ""
shot country-pick "$menu${wait}addadda$wait$wait"
country country-pick "systemctl start pspi-country@BD.service"
shot country-used "$menu${wait}aa"
rm "$PSPI_ROOT/log"
shot country-back "$menu${wait}auua$wait$wait"
country country-back "systemctl start pspi-country@auto.service"
rm "$PSPI_ROOT/log"
COUNTRY_FAIL=1 shot country-fail "$menu${wait}ada${wait}a$wait$wait"
country country-fail "systemctl start pspi-country@AF.service"
radio 1 down 0
mkdir -p /tmp/nmcli-country-off
touch /tmp/nmcli-country-off/off
shot country-off "${open}d"

for log in /tmp/nmcli-*/log; do
    if grep -q UNHANDLED "$log"; then
        grep UNHANDLED "$log"
        failed=1
    fi
    cp "$log" "/out/$(basename "$(dirname "$log")").log"
done
exit $failed
