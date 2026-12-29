#!/bin/bash
# Runs the patched gamepad daemon against the fake ATmega and uinput in shim.c and checks brightness, dimming and Screen Off.
set -u
gcc -shared -fPIC -O2 -o /shim.so /test/shim.c || exit 1
mkdir -p /fake /run/user/1000 /run/pspi-gamepad /var/lib/pspi-gamepad
mkfifo /run/user/1000/pspi-osd
cat <> /run/user/1000/pspi-osd > /fake/osd &
fifo=/run/pspi-gamepad/control
off=/run/pspi-gamepad/off
saved=/var/lib/pspi-gamepad/brightness
a=8
failed=0

start() {
    rm -f /run/pspi-gamepad/control /run/pspi-gamepad/off
    LD_PRELOAD=/shim.so /out/gamepad --dim "$1" > /fake/log 2>&1 &
    daemon=$!
    sleep 0.5
}
stop() {
    kill "-$1" $daemon
    wait $daemon 2> /dev/null
}
send() {
    printf "$1" > $fifo
    sleep 0.2
}
press() {
    echo "$1" > /fake/buttons.new
    mv /fake/buttons.new /fake/buttons
    sleep 0.2
}
clear_logs() {
    truncate -s 0 /fake/events /fake/osd
}
is() {
    if [ "$2" = "$3" ]; then
        echo "ok: $1"
    else
        echo "FAIL: $1: got '$2', not '$3'"
        failed=1
    fi
}
level() { cat /fake/level; }
osd() { tr -d '\0' < /fake/osd; }
events() { paste -sd, /fake/events; }
exists() { [ -e "$1" ] && echo yes || echo no; }

press 0
echo 3 > /fake/eeprom
start 300
is "control FIFO owner and mode" "$(stat -c '%u %g %a %F' $fifo)" "1000 1000 600 fifo"
chroot --userspec=1000:1000 / sh -c "echo 'bright 6' > $fifo"
sleep 0.2
is "user pspi sets the brightness" "$(level)" 6
is "another user cannot" "$(chroot --userspec=1001:1001 / sh -c "id -u; [ -w $fifo ] || echo refused" | paste -sd ' ')" "1001 refused"

for bad in 'bright 0\n' 'bright 9\n' 'bright 5x\n' 'bright\n' 'bright -1\n' 'dim 3601\n' 'dim -5\n' 'dim\n' '\n\n' '\0off\n' 'offf\n'; do
    send "$bad"
done
head -c 6000 /dev/urandom | tr -d '\n' > $fifo
sleep 2
is "bad input changes nothing" "$(level) $(exists $off) $(exists /var/lib/pspi-gamepad/dim)" "6 no no"
is "the daemon still runs" "$(kill -0 $daemon && echo yes)" yes
send '\n'
is "the level is saved" "$(cat $saved)" 6

clear_logs
send 'bright 7\n'
is "a new level shows on the OSD" "$(osd)" "bright 7"
sleep 0.2
is "and is saved" "$(cat $saved)" 7

clear_logs
press $a
echo c8 > /fake/stick
sleep 0.1
send 'off\n'
is "off drops to the lowest level" "$(level) $(exists $off)" "1 yes"
is "held inputs are released" "$(events)" "1 304 1,3 0 200,1 304 0,3 0 127"
sleep 0.5
is "the button that chose Screen Off does not wake it" "$(level)" 1
echo 7f > /fake/stick
press 0
clear_logs
echo 20 > /fake/stick
sleep 0.3
echo 7f > /fake/stick
sleep 0.2
is "the stick does not wake it" "$(level) $(events)" "1 "
is "the saved level is kept" "$(cat $saved)" 7
press $a
is "a button wakes it" "$(level) $(exists $off)" "7 no"
press 0
is "and does not reach Linux" "$(events)" ""
press $a
press 0
is "the next press does" "$(events)" "1 304 1,1 304 0"
sleep 2.2
is "no OSD from off or wake" "$(osd)" ""

send 'off\n'
echo 1 > /fake/display-button
sleep 0.3
is "the display button wakes it at the old level" "$(level) $(exists $off)" "7 no"
send 'off\n'
send 'wake\n'
is "the wake command wakes it" "$(level) $(exists $off)" "7 no"
touch /fake/lose
send 'off\n'
is "a lost off write is sent again" "$(level)" 1
touch /fake/lose
press $a
press 0
is "a lost wake write is sent again" "$(level)" 7

sleep 2.2
clear_logs
send 'dim 1\n'
is "the dim time is saved" "$(cat /var/lib/pspi-gamepad/dim)" 1
sleep 2.5
is "auto dim" "$(level) $(exists $off)" "1 no"
send 'dim 0\n'
press $a
is "a press restores it with dimming now off" "$(level)" 7
press 0
sleep 3
is "dim 0 never dims" "$(level)" 7
is "no OSD from dimming or waking" "$(osd)" ""

send 'dim 2\n'
send 'off\n'
sleep 3
press $a
press 0
sleep 0.5
is "waking after a long time off does not dim at once" "$(level)" 7
sleep 2.8
is "it dims after the full time" "$(level)" 1
send 'off\n'
is "off works while dimmed" "$(exists $off)" yes
press $a
press 0
is "and wakes at the awake level" "$(level)" 7

send 'off\n'
stop KILL
echo 0 > /fake/eeprom
start 300
is "a crash while off restores the level" "$(level)" 7
sleep 3
is "the saved dim time beats --dim" "$(level)" 1
stop TERM
is "a stop while dimmed restores the level" "$(level)" 7
echo 4 > /fake/eeprom
start 300
is "a power cut restores the launcher's level" "$(level)" 7
stop TERM
exit $failed
