#!/bin/bash
# Runs inside the container as crash-test.service.
set -uo pipefail
logs=/var/mnt/data/logs
wait=/var/lib/pspi-crash
failed=0

check() {
    if "${@:2}"; then
        echo "ok: $1"
    else
        echo "FAIL: $1"
        failed=1
    fi
}

settle() {
    sleep 1
    while systemctl list-units --all --no-legend 'crash-report@*' 'crash-save.service' | grep -q activating \
        || runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user list-units --all --no-legend 'crash-report@*' | grep -q activating; do
        sleep 0.5
    done
    sleep 1
}

count() {
    ls "$1" 2> /dev/null | grep -c "$2"
}

is() {
    [ "$1" = "$2" ] || { echo "got $1, want $2"; false; }
}

dump() {
    printf 'MESSAGE_ID=fc2e22bc6ee647b6b90729ab34a250b1\nPRIORITY=2\nMESSAGE=Process 1 (%s) of user 1000 dumped core. Stack trace: main\nCOREDUMP_COMM=%s\nCOREDUMP_SIGNAL_NAME=SIGSEGV\nCOREDUMP_PID=1\nCOREDUMP_UID=1000\n%s\n' "$1" "$1" "$2" > /run/core
    echo 'logger --journald=/run/core' > /run/core.sh
    systemctl start "systemd-coredump@$3.service"
}

settle
check "a clean boot writes nothing" is "$(count $logs .)$(count $wait txt)" 00

systemctl start user@1000.service pspi-session.service
runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user start pipewire.service
systemctl restart pspi-gamepad.service pspi-session.service
systemctl stop pspi-battery.service pspi-session.service
systemctl start pspi-battery.service pspi-session.service
runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user restart pipewire.service
settle
check "clean stops and restarts write nothing" is "$(count $logs .)$(count $wait txt)" 00

start=$(date +%s%N)
systemctl kill -s KILL --kill-whom=main pspi-gamepad.service
while [ "$(systemctl show -P NRestarts pspi-gamepad.service)" = 0 ] || ! systemctl is-active -q pspi-gamepad.service; do sleep 0.1; done
took=$((($(date +%s%N) - start) / 1000000))
check "the report does not delay the restart, ${took} ms" [ "$took" -lt 3500 ]
systemctl kill -s USR1 --kill-whom=main pspi-session.service
runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user kill -s KILL pipewire.service
settle
check "a killed unit is reported" is "$(count $logs pspi-gamepad.service)" 1
check "a session that ends by itself is reported" is "$(count $logs pspi-session.service)" 1
check "a killed user unit is reported" is "$(count $logs pipewire.service)" 1
check "nothing is left waiting" is "$(count $wait txt)" 0
report=$(ls $logs/*pspi-gamepad*)
cat "$report" > /out/report.txt
check "the report names the result" grep -q '^Result:    signal, 1 since this boot' "$report"
check "the report names the image" grep -q '^Image:     test' "$report"
check "the report shows how the process ended" grep -q 'code=killed, status=9/KILL' "$report"
check "the report has the unit's output" grep -q 'Joining PSPi Test' "$report"
check "the report has no passwords" is "$(cat $logs/* | grep -cE '12345678|hunter')" 0
check "the journal lines have no logged commands" is "$(sed '1,/^== Last lines of the system/d' "$report" | grep -c type=1123)" 0

for _ in 1 2 3; do
    systemctl kill -s KILL --kill-whom=main pspi-gamepad.service
    sleep 3
done
settle
check "the same crash is reported once" is "$(count $logs pspi-gamepad.service)" 1
touch -d '25 hours ago' $wait/seen/test-pspi-gamepad.service-signal
systemctl kill -s KILL --kill-whom=main pspi-gamepad.service
settle
check "it is reported again after a day" is "$(count $logs pspi-gamepad.service)" 2
check "with the number of crashes" grep -q '^Result:    signal, 5 since' "$(ls $logs/*pspi-gamepad* | tail -n 1)"

systemctl stop var-mnt-data.mount
touch /run/broken
systemctl restart pspi-battery.service
settle
check "without the partition the report waits" is "$(count $wait pspi-battery.service)" 1
check "nothing goes to the bare mount point" is "$(ls -A /var/mnt/data)" ""
check "a report never mounts the partition" is "$(systemctl is-active var-mnt-data.mount)" inactive
rm /run/broken
systemctl start var-mnt-data.mount
settle
check "it moves over at the next mount" is "$(count $logs pspi-battery.service)$(count $wait txt)" 10

systemctl stop var-mnt-data.mount
mv /data /data.away
touch /data
systemctl start var-mnt-data.mount 2> /dev/null
settle
check "a failed mount is reported" is "$(count $wait var-mnt-data.mount)" 1
rm /data
mv /data.away /data
systemctl start var-mnt-data.mount
settle
check "and saved later" is "$(count $logs var-mnt-data.mount)" 1

dump pspi-launcher $'COREDUMP_UNIT=session-1.scope\nCOREDUMP_SESSION=1' 1
systemctl kill -s USR1 --kill-whom=main pspi-session.service
settle
check "a core dump is reported" is "$(count $logs pspi-launcher)" 1
check "under the session unit" grep -q '^Unit:      pspi-session.service' $logs/*pspi-launcher*
check "with its stack trace" grep -q 'Stack trace: main' $logs/*pspi-launcher*
rm $wait/seen/test-pspi-session*
systemctl kill -s USR1 --kill-whom=main pspi-session.service
settle
check "the session that ended with it is not reported twice" is "$(count $logs pspi-session.service)" 1
dump journalctl COREDUMP_UNIT=crash-report@x.service 2
settle
check "a crash in the reporter is not reported" is "$(count $logs journalctl)" 0

systemctl reset-failed
for i in 1 2 3 4 5 6; do
    dump "burst$i" COREDUMP_UNIT=pspi-session.service "$((i + 50))"
    sleep 0.3
done
settle
check "reports that arrive together are all saved" is "$(count $logs burst)$(count $wait txt)" 60
mount -o remount,bind,ro /var/mnt/data
dump full COREDUMP_UNIT=pspi-session.service 60
settle
check "a report that cannot be saved waits" is "$(count $wait full)" 1
systemctl stop var-mnt-data.mount
sleep 10
systemctl start var-mnt-data.mount
settle
check "and is saved at the next mount" is "$(count $logs full)$(count $wait txt)" 10
systemctl reset-failed

for i in $(seq 12); do
    dump "game$i" COREDUMP_UNIT=pspi-session.service "$((i + 10))"
    settle
done
check "10 reports are kept" is "$(ls $logs | wc -l)" 10
check "the newest are kept" is "$(count $logs game12.txt)$(count $logs game2.txt)" 10
check "nothing failed on the way" is "$(systemctl --failed --no-legend | grep -c crash-)" 0

journalctl -b --no-pager > /out/journal.txt
journalctl -b -o verbose MESSAGE_ID=fc2e22bc6ee647b6b90729ab34a250b1 > /out/cores.txt
systemctl exit $failed
