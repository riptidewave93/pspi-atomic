#!/bin/bash
# Renders Settings > System against the fake systemctl and bootc in bin/ and checks the units it started.
# The searches run the real update script. Its automatic mode is checked on its own at the end.
set -eu
export PATH=/test/bin:$PATH SDL_VIDEODRIVER=offscreen XDG_CONFIG_HOME=/tmp/config
bin=/src/target/container/release/pspi-launcher
failed=0

# Renders screen $1 after keys $2, with sshd state $3 and the systemctl log in /tmp/system-$1.
shot() {
    mkdir -p "/tmp/system-$1"
    echo "$3" > "/tmp/system-$1/sshd"
    touch "/tmp/system-$1/log"
    mkdir -p "/tmp/system-$1/usr/lib"
    echo "IMAGE_VERSION=$old" > "/tmp/system-$1/usr/lib/os-release"
    echo "$old" > "/tmp/system-$1/booted"
    [ -e "/tmp/system-$1/remote" ] || echo "$old" > "/tmp/system-$1/remote"
    PSPI_ROOT=/tmp/system-$1 $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png" > "/out/$1.log"
    echo "rendered /out/$1.png"
}

# Checks that the systemctl log of screen $1 has $2 exactly $3 times.
ran() {
    count=$(grep -cxF -- "systemctl $2" "/tmp/system-$1/log" || true)
    if [ "$count" = "$3" ]; then
        echo "ok: $1 ran $2 $3 times"
    else
        echo "FAIL: $1 ran $2 $count times, not $3"
        failed=1
    fi
}

# Checks that sshd of screen $1 ended $2.
state() {
    if [ "$(cat "/tmp/system-$1/sshd")" = "$2" ]; then
        echo "ok: $1 left sshd $2"
    else
        echo "FAIL: $1 left sshd $(cat "/tmp/system-$1/sshd"), not $2"
        failed=1
    fi
}

# Prepares root $1 with remote version $2 before its shot.
root() {
    mkdir -p "/tmp/system-$1/run/pspi-update" "/tmp/system-$1/var/lib/pspi-update"
    echo "$old" > "/tmp/system-$1/booted"
    echo "$2" > "/tmp/system-$1/remote"
    touch "/tmp/system-$1/log"
}

# Checks that the status file of screen $1 has line $2.
status() {
    if grep -qxF -- "$2" "/tmp/system-$1/run/pspi-update/status"; then
        echo "ok: $1 status $2"
    else
        echo "FAIL: $1 status is not $2"
        cat "/tmp/system-$1/run/pspi-update/status" || true
        failed=1
    fi
}

# Runs the update script in automatic mode on root $1.
auto() {
    PSPI_ROOT=/tmp/system-$1 /usr/libexec/pspi/update auto >> "/tmp/system-$1/journal" 2>&1
}

# Checks that the log of root $1 has $2 bootc upgrade calls.
upgrades() {
    count=$(grep -c "^bootc upgrade" "/tmp/system-$1/log" || true)
    if [ "$count" = "$2" ]; then
        echo "ok: $1 ran bootc upgrade $2 times"
    else
        echo "FAIL: $1 ran bootc upgrade $count times, not $2"
        failed=1
    fi
}

system=ddddddda
wait=......
long=$wait$wait$wait$wait$wait
old=20261213.1405.1a2b3c4
new=20261220.0930.5d6e7f8

shot system "$system$wait" enabled
ran system "is-enabled sshd.service" 1
shot off "$system${wait}a$wait" enabled
ran off "start pspi-sshd@disable.service" 1
state off disabled
shot on "$system${wait}a$wait" disabled
ran on "start pspi-sshd@enable.service" 1
state on enabled
SSH_FAIL=1 shot failed "$system${wait}a$wait" enabled
state failed enabled
shot soon "$system${wait}da${wait}da$wait" enabled
ran soon "start pspi-sshd@enable.service" 0
ran soon "start pspi-sshd@disable.service" 0

shot auto-off "$system${wait}d$wait" enabled
shot auto-on "$system${wait}da$wait" enabled
ran auto-on "start pspi-autoupdate@enable.service" 1
AUTO_FAIL=1 shot auto-failed "$system${wait}da$wait" enabled
shot idle "$system${wait}dd$wait" enabled
shot current "$system${wait}dda$long" enabled
ran current "start pspi-update@now.service" 1
status current 'state = "current"'
root ready $new
shot ready "$system${wait}dda$long" enabled
status ready 'state = "ready"'
status ready "staged = \"$new\""
ran ready "--no-wall reboot" 0
root later $new
shot later "$system${wait}dda${long}a$wait" enabled
ran later "--no-wall reboot" 0
root restart $new
shot restart "$system${wait}dda${long}da$wait" enabled
ran restart "--no-wall reboot" 1
root away $new
shot away "$system${wait}ddau$long" enabled
status away 'state = "ready"'
root checking $new
BOOTC_DELAY=5 shot checking "$system${wait}dda$wait" enabled
root downloading $new
BOOTC_DELAY=0.6 shot downloading "$system${wait}dda$wait......" enabled
root installing $new
BOOTC_DELAY=0.3 shot installing "$system${wait}dda$wait......" enabled
root offline $new
NM_STATE=disconnected shot offline "$system${wait}dda$long" enabled
status offline 'state = "offline"'
upgrades offline 0
root unreachable $new
BOOTC_FAIL='Upgrading: Preparing import: Fetching manifest: failed to invoke method OpenImage: pinging container registry ghcr.io: Get "https://ghcr.io/v2/": dial tcp: lookup ghcr.io: no such host' \
    shot unreachable "$system${wait}dda$long" enabled
status unreachable 'reason = "could not reach the update server"'
root full $new
BOOTC_FAIL='Upgrading: Insufficient free space for ghcr.io/example/pspi-atomic:stable (available: 100 MB required: 310 MB)' \
    shot full "$system${wait}dda$long" enabled
status full 'reason = "not enough free space"'
SEARCH_FAIL=1 shot denied "$system${wait}dda$long" enabled

shot reset "$system${wait}ddda$wait" enabled
ran reset "start pspi-reset.service" 0
shot reset-cancel "$system${wait}dddaa$wait" enabled
ran reset-cancel "start pspi-reset.service" 0
shot reset-right "$system${wait}dddadr$wait" enabled
ran reset-right "start pspi-reset.service" 0
shot reset-erase "$system${wait}dddada$wait" enabled
ran reset-erase "start pspi-reset.service" 1

root auto $new
auto auto
status auto 'state = "ready"'
auto auto
upgrades auto 1
root auto-offline $new
NM_STATE=disconnected auto auto-offline
upgrades auto-offline 0
root auto-metered $new
METERED="u 3" auto auto-metered
upgrades auto-metered 0
root auto-game $new
GAME=1 auto auto-game
upgrades auto-game 0
root auto-battery $new
mkdir -p /tmp/system-auto-battery/sys/class/power_supply/pspi
cd /tmp/system-auto-battery/sys/class/power_supply/pspi
echo Battery > type
echo Discharging > status
echo 20 > capacity
auto auto-battery
upgrades auto-battery 0
echo Charging > status
auto auto-battery
upgrades auto-battery 1
cd /
root auto-failing $new
BOOTC_FAIL="unauthorized: access denied" auto auto-failing
status auto-failing 'reason = "update image not found"'
auto auto-failing
upgrades auto-failing 1
root auto-held $new
echo $new > /tmp/system-auto-held/rollback
echo $new > /tmp/system-auto-held/pulled
auto auto-held
status auto-held 'state = "held"'
status auto-held 'staged = ""'
mkdir -p /tmp/system-held
cp -r /tmp/system-auto-held/run /tmp/system-held/
shot held "$system${wait}dd$wait" enabled
root both $new
BOOTC_DELAY=0.3 auto both &
sleep 0.2
PSPI_ROOT=/tmp/system-both /usr/libexec/pspi/update now >> /tmp/system-both/journal 2>&1
wait
status both 'state = "ready"'
upgrades both 1

for log in /tmp/system-*/log; do
    if grep -q UNHANDLED "$log"; then
        grep UNHANDLED "$log"
        failed=1
    fi
    cp "$log" "/out/systemctl-$(basename "$(dirname "$log")").log"
done
exit $failed
