#!/bin/bash
# Renders Settings > Date and Time against the fake timedatectl in bin/ and checks its calls and settings.toml.
# A preloaded time() holds the launcher's clock at $now.
set -eu
export PATH=/test/bin:$PATH SDL_VIDEODRIVER=offscreen
bin=/src/target/container/release/pspi-launcher
failed=0
echo '#include <stdlib.h>
long time(long *t) { long now = atol(getenv("FAKE_TIME")); if (t) *t = now; return now; }' | gcc -shared -fPIC -w -x c -o /tmp/time.so -

# Renders screen $1 after keys $2 with network time $3 and zone $4 at $now, with state and settings in /tmp/datetime-$1.
shot() {
    mkdir -p "/tmp/datetime-$1/pspi-launcher"
    echo "$3" > "/tmp/datetime-$1/ntp"
    echo "$4" > "/tmp/datetime-$1/zone"
    cat "/usr/share/zoneinfo/$4" > /etc/localtime
    touch -d 2020-01-01 /etc/localtime
    TIMEDATE_STATE=/tmp/datetime-$1 XDG_CONFIG_HOME=/tmp/datetime-$1 FAKE_TIME=$(date -u -d "$now" +%s) LD_PRELOAD=/tmp/time.so \
        $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png"
    echo "rendered /out/$1.png"
}

# Checks that screen $1 ran timedatectl $2 exactly $3 times.
ran() {
    count=$(grep -cxF -- "timedatectl --no-ask-password $2" "/tmp/datetime-$1/log" || true)
    if [ "$count" = "$3" ]; then
        echo "ok: $1 ran $2 $3 times"
    else
        echo "FAIL: $1 ran $2 $count times, not $3"
        failed=1
    fi
}

# Checks that settings.toml of screen $1 is the lines $2.
saved() {
    if [ "$(cat "/tmp/datetime-$1/pspi-launcher/settings.toml")" = "$2" ]; then
        echo "ok: $1 saved ${2//$'\n'/, }"
    else
        echo "FAIL: $1 saved $(cat "/tmp/datetime-$1/pspi-launcher/settings.toml"), not $2"
        failed=1
    fi
}

menu=dddddda
wait=............
now="2026-12-23 15:05"

shot bar "" yes UTC
shot menu "$menu$wait" yes UTC
if [ -e /tmp/datetime-bar/log ]; then
    echo "FAIL: the closed menu polled timedatectl"
    failed=1
fi
shot blocked "$menu${wait}da$wait" yes UTC
if grep -q set- /tmp/datetime-blocked/log; then
    echo "FAIL: blocked set the clock while network time was on"
    failed=1
fi
shot ntp-off "$menu${wait}a$wait" yes UTC
ran ntp-off "set-ntp false" 1
shot ntp-on "$menu${wait}a$wait" no UTC
ran ntp-on "set-ntp true" 1
TIMEDATE_FAIL=1 shot ntp-failed "$menu${wait}a$wait" yes UTC
ran ntp-failed "set-ntp false" 1

shot editor "$menu${wait}da$wait" no UTC
shot cancel "$menu${wait}dauuub$wait" no UTC
ran cancel "set-time 2026-12-23 15:05:00" 0
shot fields "$menu${wait}da..drurururu.a$wait" no UTC
ran fields "set-time 2027-01-22 16:06:00" 1
TIMEDATE_FAIL=1 shot time-failed "$menu${wait}daa$wait" no UTC
ran time-failed "set-time 2026-12-23 15:05:00" 1

now="2028-02-28 23:59"
shot leap "$menu${wait}dau.a$wait" no UTC
ran leap "set-time 2028-02-29 23:59:00" 1
shot leap-wrap "$menu${wait}dauu.a$wait" no UTC
ran leap-wrap "set-time 2028-02-01 23:59:00" 1
now="2027-02-28 12:00"
shot common "$menu${wait}dau.a$wait" no UTC
ran common "set-time 2027-02-01 12:00:00" 1
now="2028-02-29 12:00"
shot leap-year "$menu${wait}darru.a$wait" no UTC
ran leap-year "set-time 2029-02-28 12:00:00" 1
now="2027-03-31 12:00"
shot short "$menu${wait}daru.a$wait" no UTC
ran short "set-time 2027-04-30 12:00:00" 1

now="2026-12-23 15:05"
shot clock-12 "$menu${wait}ddda$wait" no UTC
saved clock-12 "clock_12h = true"
shot editor-12 "$menu${wait}dddauuarrrrru$wait" no UTC
shot set-12 "$menu${wait}dddauuarrrrru.a$wait" no UTC
ran set-12 "set-time 2026-12-23 03:05:00" 1

format=$menu${wait}dddda.
shot format "$format$wait" no UTC
shot number "${format}a$wait" no UTC
saved number "date_numeric = true"
shot number-year "${format}adda$wait" no UTC
saved number-year $'date_numeric = true\ndate_year = true'
shot mdy "${format}dada$wait" no UTC
saved mdy $'date_order = "mdy"\ndate_year = true'
shot ymd "${format}adaada$wait" no UTC
saved ymd $'date_numeric = true\ndate_order = "ymd"\ndate_year = true'
shot dmy "${format}daaa$wait" no UTC
saved dmy 'date_order = "dmy"'

shot zones "$menu${wait}dda$wait" yes America/Chicago
shot unlisted "$menu${wait}dd$wait" yes America/Argentina/Ushuaia
shot utc "$menu${wait}dda$wait" yes UTC
shot zone "$menu${wait}dda.u.a$wait" yes America/Chicago
ran zone "set-timezone America/Phoenix" 1
shot zone-same "$menu${wait}dda.a$wait" yes Asia/Tokyo
ran zone-same "set-timezone Asia/Tokyo" 1
TIMEDATE_FAIL=1 shot zone-failed "$menu${wait}dda.u.a$wait" yes America/Chicago
ran zone-failed "set-timezone America/Phoenix" 1
now="2026-07-15 12:00"
shot live "$menu${wait}dda.d.d.a${wait}uua$wait" no America/Denver
ran live "set-timezone America/Chicago" 1

for log in /tmp/datetime-*/log; do
    if grep -q UNHANDLED "$log"; then
        grep UNHANDLED "$log"
        failed=1
    fi
    cp "$log" "/out/$(basename "$(dirname "$log")").log"
done
exit $failed
