#!/bin/bash
# Renders Settings > Display and Screen Off in the power popup against the fake gamepad daemon in bin/ and checks the commands it got.
set -eu
export PATH=/test/bin:$PATH SDL_VIDEODRIVER=offscreen XDG_CONFIG_HOME=/tmp/config
bin=/src/target/container/release/pspi-launcher
failed=0

# Makes the state for screen $1 at brightness $2 and starts the fake daemon.
state() {
    export PSPI_ROOT=/tmp/display-$1
    mkdir -p "$PSPI_ROOT/run/pspi-gamepad" "$PSPI_ROOT/var/lib/pspi-gamepad" "$PSPI_ROOT/dev/shm"
    mkfifo "$PSPI_ROOT/run/pspi-gamepad/control"
    printf "\\x00\\x00\\xc8\\xc8\\x0$(($2 - 1))" > "$PSPI_ROOT/dev/shm/my_shm"
    touch "$PSPI_ROOT/log"
    gamepad &
    daemon=$!
}

# Renders screen $1 after keys $2, starting at brightness $3.
shot() {
    state "$1" "$3"
    $bin --config /src/config.toml --month 7 --frames $((${#2} * 10 + 60)) --keys "$2" --screenshot "/out/$1.png"
    kill "$daemon"
    echo "rendered /out/$1.png"
}

# Checks that the commands of screen $1 were $2.
sent() {
    local got
    got=$(paste -sd, "/tmp/display-$1/log")
    if [ "$got" = "$2" ]; then
        echo "ok: $1 sent '$2'"
    else
        echo "FAIL: $1 sent '$got', not '$2'"
        failed=1
    fi
}

# Checks whether the screenshot of screen $1 is all black, $2 is yes or no. A black 800x480 PNG is tiny.
black() {
    local size answer=no
    size=$(stat -c %s "/out/$1.png")
    if [ "$size" -lt 10000 ]; then
        answer=yes
    fi
    if [ "$answer" = "$2" ]; then
        echo "ok: $1 black is $2"
    else
        echo "FAIL: $1 is $size bytes, black should be $2"
        failed=1
    fi
}

display=ddda..
wait=......

shot display "$display$wait" 5
sent display ""
shot brighter "${display}r..r..$wait" 5
sent brighter "bright 6,bright 7"
shot lowest "${display}l..l..l..$wait" 2
sent lowest "bright 1,bright 1,bright 1"
shot highest "${display}r..r..$wait" 7
sent highest "bright 8,bright 8"
shot dim "${display}da$wait" 5
sent dim ""
shot dim-off "${display}dauuua$wait" 5
sent dim-off "dim 0"
shot dim-choices "${display}dauuua..a$wait" 5
sent dim-choices "dim 0"
shot power "h$wait" 5
sent power ""
shot off "ha" 5
sent off "off"
black off yes
shot woken "had" 5
sent woken "off,wake"
black woken no

PSPI_ROOT=/tmp/display-missing $bin --config /src/config.toml --month 7 --frames 170 --keys "${display}rda.." --screenshot /out/missing.png
echo "rendered /out/missing.png"

state button 5
(sleep 2.5; unlink "$PSPI_ROOT/run/pspi-gamepad/off") &
$bin --config /src/config.toml --month 7 --frames 300 --keys "ha" --screenshot /out/button.png
kill "$daemon"
sent button "off"
black button no
exit $failed
