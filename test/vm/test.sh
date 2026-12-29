#!/bin/bash
# Boots the VM headless, drives it through the monitor and the serial console, and saves screenshots to /out.
set -euo pipefail
rm -f /out/*.png /out/serial.log
/vm/qemu.sh -display none -chardev socket,id=serial,path=/tmp/serial.sock,server=on,wait=off,logfile=/out/serial.log -serial chardev:serial &
failed=0
n=0

mon() {
    printf '%s\n' "$*" | socat - unix-connect:/tmp/monitor.sock > /dev/null
}

keys() {
    for k in "$@"; do
        mon sendkey "$k"
        sleep 0.3
    done
}

shot() {
    mon screendump "/out/$1.png" -f png
    echo "rendered /out/$1.png"
}

wait_for() {
    for _ in $(seq 180); do
        if grep -qaF -- "$1" /out/serial.log 2> /dev/null; then
            return 0
        fi
        sleep 1
    done
    echo "FAIL: timed out waiting for $1"
    mon quit
    exit 1
}

# Runs $1 on the serial console and waits for it. The marker is printed as "stepN-$((6*7))" so the echoed command never matches.
step() {
    n=$((n + 1))
    printf '%s; echo "step%s-$((6*7))"\n' "$1" "$n" | socat - unix-connect:/tmp/serial.sock
    wait_for "step$n-42"
}

expect() {
    if grep -qaF -- "$1" /out/serial.log; then
        echo "ok: $1"
    else
        echo "FAIL: no $1"
        failed=1
    fi
}

wait_for "]# "
step 'until pidof pspi-launcher > /dev/null; do sleep 1; done'
sleep 5
shot launcher
step 'echo "failed units: $(systemctl --failed --no-legend | wc -l)"'
expect "failed units: 0"
step 'echo "splash $(systemctl is-active pspi-splash.service), plymouthd $(pidof plymouthd || echo gone)"'
expect "splash active, plymouthd gone"
step 'id pspi; echo "etc entries: $(grep -cE "^(pspi|video|audio|input|render):" /etc/group) $(grep -c ^pspi: /etc/passwd) $(grep -c ^pspi: /etc/shadow)"'
expect "etc entries: 0 0 0"
expect "(video)"
expect "(audio)"
expect "(input)"
expect "(render)"
step 'findmnt -no SOURCE,FSTYPE /var/mnt/data; ls /var/mnt/data'
expect "/dev/vda4 exfat"
step 'echo "root $(lsblk -bno SIZE /dev/vda3) fs $(findmnt -bno SIZE /sysroot)"'
expect "root 10737418240 fs 10"

keys left left left down ret
sleep 10
shot network
keys ret ret ret right ret right ret right ret right ret right ret right ret right ret
shot password
keys down down down down right right right right right right right right right ret
step 'timeout 60 sh -c "until nmcli -g GENERAL.STATE device show wlan0 | grep -q ^100; do sleep 1; done"; nmcli -g GENERAL.STATE device show wlan0'
expect "100 (connected)"
sleep 5
shot connected

keys f12
sleep 0.3
shot volume
step 'runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 wpctl get-volume @DEFAULT_AUDIO_SINK@'
expect "Volume: 0."

step 'rfkill block wifi'
sleep 4
shot off
step 'rfkill unblock wifi'

keys esc esc down down down down down down down ret
sleep 1
shot about
keys esc up up up up ret
sleep 2
shot sound
keys right right
sleep 2
shot louder
step 'grep --color=never IMAGE_VERSION /usr/lib/os-release; runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 wpctl get-volume @DEFAULT_AUDIO_SINK@'
expect "IMAGE_VERSION="

keys esc up up up up ret
step 'timeout 60 sh -c "until grep -q . /sys/kernel/config/usb_gadget/pspi/UDC 2> /dev/null; do sleep 1; done"; echo "gadget on $(cat /sys/kernel/config/usb_gadget/pspi/UDC)"'
expect "gadget on dummy_udc.0"
step 'timeout 30 sh -c "until [ -b /dev/sda ]; do sleep 1; done"; udevadm settle; echo "data $(findmnt -no FSTYPE /var/mnt/data || echo unmounted), usb disk $(blkid -s LABEL -o value /dev/sda) $(lsblk -dno TRAN /dev/sda), $(cat /sys/class/udc/dummy_udc.0/state)"'
expect "data unmounted, usb disk PSPI usb, configured"
sleep 2
shot storage
step 'eject /dev/sda; timeout 60 sh -c "until mountpoint -q /var/mnt/data; do sleep 1; done"; sleep 2; echo "after eject: $(findmnt -no SOURCE,FSTYPE /var/mnt/data), gadget [$(cat /sys/kernel/config/usb_gadget/pspi/UDC)], $(systemctl is-active pspi-usb-storage.service), $(ls /var/mnt/data | tr "\n" " ")"'
expect "after eject: /dev/vda4 exfat, gadget [], inactive, apps backgrounds bios music roms saves videos"
step 'journalctl -b -u pspi-usb-storage.service --no-pager | grep -o "clean\. directories.*"'
expect "clean. directories"
shot ejected
keys ret
step 'timeout 60 sh -c "until grep -q . /sys/kernel/config/usb_gadget/pspi/UDC; do sleep 1; done"; echo "bound $(cat /sys/kernel/config/usb_gadget/pspi/UDC), data $(findmnt -no FSTYPE /var/mnt/data || echo unmounted)"'
expect "bound dummy_udc.0, data unmounted"
sleep 2
keys ret
step 'timeout 60 sh -c "until mountpoint -q /var/mnt/data; do sleep 1; done"; sleep 2; echo "after A: $(findmnt -no SOURCE,FSTYPE /var/mnt/data), gadget [$(cat /sys/kernel/config/usb_gadget/pspi/UDC)], $(systemctl is-active pspi-usb-storage.service)"'
expect "after A: /dev/vda4 exfat, gadget [], inactive"
keys ret
step 'timeout 60 sh -c "until grep -q . /sys/kernel/config/usb_gadget/pspi/UDC; do sleep 1; done"; echo "rebinding $(cat /sys/kernel/config/usb_gadget/pspi/UDC) before reboot"'
expect "rebinding dummy_udc.0 before reboot"
step 'runuser -u pspi -- systemctl --no-ask-password start pspi-autoupdate@enable.service; echo "auto update $(systemctl is-enabled pspi-update.timer) $(systemctl is-active pspi-update.timer)"'
expect "auto update enabled active"
step 'runuser -u pspi -- systemctl --no-ask-password start pspi-autoupdate@disable.service; echo "auto update $(systemctl is-enabled pspi-update.timer) $(systemctl is-active pspi-update.timer)"'
expect "auto update disabled inactive"
step 'runuser -u pspi -- systemctl --no-ask-password start pspi-update@now.service; echo "search start $?"; runuser -u pspi -- systemctl --no-ask-password start pspi-update@auto.service; echo "background start $?"'
expect "search start 0"
expect "background start 1"
step 'timedatectl set-timezone Europe/Berlin; sleep 3; echo "zone gives $(iw reg get | grep -m 1 -o "country ..")"'
expect "zone gives country DE"
step 'runuser -u pspi -- systemctl start pspi-country@JP.service; echo "picked $? $(iw reg get | grep -m 1 -o "country ..") $(cat /etc/sysconfig/regdomain)"'
expect "picked 0 country JP COUNTRY=JP"
step 'for u in country-zone country@jp; do runuser -u pspi -- systemctl --no-ask-password start pspi-$u.service || echo "refused $u"; done'
expect "refused country-zone"
expect "refused country@jp"
step 'runuser -u pspi -- systemctl start pspi-country@auto.service; echo "automatic $? $(iw reg get | grep -m 1 -o "country ..")"; runuser -u pspi -- systemctl start pspi-country@JP.service'
expect "automatic 0 country DE"
step 'sfdisk -q --no-reread --part-type /dev/vda 1 C12A7328-F81F-11D2-BA4B-00A0C93EC93B; partx -u -n 1 /dev/vda; mkfs.fat /dev/vda1 > /dev/null; udevadm trigger --settle /dev/vda1; mkdir -p /usr/lib/pspi/esp/pspi/overlays; cd /usr/lib/pspi/esp; for f in start4.elf fixup4.dat pspi/rpi-u-boot.bin pspi/overlays/a.dtbo; do head -c 20000 /dev/urandom > $f; done; echo new > config.txt; restorecon -R /usr/lib/pspi; mount /dev/vda1 /mnt; cp -r . /mnt/; echo old > /mnt/pspi/rpi-u-boot.bin; echo old > /mnt/start4.elf; umount /mnt; cd /'
step 'systemctl start pspi-esp-sync.service; echo "esp sync $?"; fsck.fat -n /dev/vda1; echo "fat check $?"; mount /dev/vda1 /mnt; echo "esp backup $(cat /mnt/pspi-backup/pspi/rpi-u-boot.bin), $(ls -A /var/lib/pspi-esp), $(diff -rq /usr/lib/pspi/esp /mnt | grep -c differ) differ"'
expect "esp sync 0"
expect "fat check 0"
expect "esp backup old, installed, 0 differ"
step 'echo old > /mnt/start4.elf; cd /mnt; systemctl start pspi-esp-sync.service; cd /; echo "in use: $(cat /mnt/start4.elf)"; systemctl start pspi-esp-sync.service; echo "mounted: $(findmnt -no SOURCE,OPTIONS /mnt | cut -c1-12), $(diff -rq /usr/lib/pspi/esp /mnt | grep -c differ) differ"; umount /mnt; echo stage > /var/lib/pspi-esp/busy; systemctl start pspi-esp-sync.service; journalctl -b --no-pager -o cat -u pspi-esp-sync.service; mount /dev/vda1 /mnt; echo "after an interruption: $(ls -A /var/lib/pspi-esp), $(diff -rq /usr/lib/pspi/esp /mnt | grep -c differ) differ, $(findmnt -n /run/pspi-esp | wc -l) mounts"; umount /mnt'
expect "boot partition is in use at /var/mnt"
expect "in use: old"
expect "mounted: /dev/vda1 rw, 0 differ"
expect "the last update was interrupted, checking the boot partition"
expect "after an interruption: installed, 0 differ, 0 mounts"
step 'user() { runuser -u pspi -- env XDG_RUNTIME_DIR=/run/user/1000 "$@"; }; reports() { ls "$1" | sed -n "s/^crash-[0-9]*-[0-9]*-//p" | sort | tr "\n" " "; }'
step 'systemctl restart NetworkManager wpa_supplicant polkit systemd-logind systemd-journald systemd-udevd systemd-resolved pspi-session; user systemctl --user restart pipewire wireplumber; sleep 12; echo "after clean restarts: [$(reports /var/lib/pspi-crash)]"'
expect "after clean restarts: []"
step 'until pidof pspi-launcher pspi-osd > /dev/null; do sleep 1; done; sleep 3; kill -ABRT $(pidof pspi-launcher); systemctl kill -s KILL NetworkManager systemd-logind systemd-journald; user systemctl --user kill -s KILL wireplumber; sleep 20; echo "while shared: $(findmnt -no FSTYPE /var/mnt/data || echo unmounted) [$(ls -A /var/mnt/data)] [$(reports /var/lib/pspi-crash)]"'
expect "while shared: unmounted [] [NetworkManager.service.txt pspi-launcher.txt systemd-journald.service.txt systemd-logind.service.txt wireplumber.service.txt ]"
step 'systemctl stop pspi-usb-storage; sleep 3; echo "saved: [$(reports /var/mnt/data/logs)], waiting: [$(reports /var/lib/pspi-crash)]"'
expect "saved: [NetworkManager.service.txt pspi-launcher.txt systemd-journald.service.txt systemd-logind.service.txt wireplumber.service.txt ], waiting: []"
step 'cd /var/mnt/data/logs; cat *; echo "trace: $(grep -c "^#0 .*pspi-launcher\|__libc_start_main" *pspi-launcher.txt) $(grep -h ^Unit: *pspi-launcher.txt) $(sed "/^== Last lines of the/,\$d" *pspi-launcher.txt | grep -m 1 -o "\] labwc"), passwords: $(cat * | grep -c 12345678), commands: $(cat * | grep -c "audit: type=13"), cores: $(ls -A /var/lib/systemd/coredump | wc -l)"; cd /'
expect "trace: 1 Unit:      pspi-session.service ] labwc, passwords: 0, commands: 0, cores: 0"
step 'setenforce 1; kill -ABRT $(pidof pspi-osd); systemctl kill -s KILL NetworkManager polkit; sleep 12; setenforce 0; echo "enforcing: [$(reports /var/mnt/data/logs)]"'
expect "enforcing: [NetworkManager.service.txt polkit.service.txt pspi-launcher.txt pspi-osd.txt systemd-journald.service.txt systemd-logind.service.txt wireplumber.service.txt ]"
step 'systemctl start pspi-usb-storage; systemctl kill -s KILL systemd-resolved; sleep 8; echo "for the next boot: [$(reports /var/lib/pspi-crash)]"'
expect "for the next boot: [systemd-resolved.service.txt ]"
step 'getenforce; ls -Z /usr/bin/bash'
expect "Permissive"
expect "object_r:shell_exec_t:s0"
step 'journalctl -b --no-pager | grep "avc:  denied" | sed "s/.*avc:/avc:/; s/ pid=[0-9]*//; s/ ino=[0-9]*//" | sort -u; echo "avc denials: $(journalctl -b --no-pager | grep -c "avc:  denied")"'
expect "avc denials: 0"

printf 'systemctl reboot\n' | socat - unix-connect:/tmp/serial.sock
for _ in $(seq 180); do
    if [ "$(grep -caF 'Linux version' /out/serial.log)" -ge 2 ]; then
        break
    fi
    sleep 1
done
prompts=$(grep -caF ']# ' /out/serial.log)
for _ in $(seq 180); do
    if [ "$(grep -caF ']# ' /out/serial.log)" -gt "$prompts" ]; then
        break
    fi
    sleep 1
done
if [ "$(grep -caF 'Linux version' /out/serial.log)" -lt 2 ]; then
    echo "FAIL: the VM did not reboot"
    failed=1
fi
step 'until pidof pspi-launcher > /dev/null; do sleep 1; done'
sleep 5
shot rebooted
step 'echo "after boot: $(findmnt -no SOURCE,FSTYPE /var/mnt/data), gadget [$(cat /sys/kernel/config/usb_gadget/pspi/UDC 2> /dev/null)], $(systemctl is-active pspi-usb-storage.service), failed $(systemctl --failed --no-legend | wc -l)"'
expect "after boot: /dev/vda4 exfat, gadget [], inactive, failed 0"
step 'sleep 8; echo "reports after boot: $(ls /var/mnt/data/logs | grep -c .) $(ls /var/mnt/data/logs | grep -c resolved), waiting $(ls /var/lib/pspi-crash | grep -c txt)"'
expect "reports after boot: 8 1, waiting 0"
step 'echo "country after boot: $(iw reg get | grep -m 1 -o "country ..")"'
expect "country after boot: country JP"
step 'journalctl -b -1 -u pspi-usb-storage.service --no-pager | tail -n 8; journalctl -b --no-pager | grep "avc:  denied"; echo "avc denials after reboot: $(journalctl -b --no-pager | grep -c "avc:  denied")"'
expect "avc denials after reboot: 0"

mon quit
wait
exit $failed
