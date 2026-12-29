#!/bin/bash
set -euo pipefail

dev=$1
shift
if [ "$(lsblk -dno TRAN "$dev")" != usb ]; then
    echo "$dev is not a USB disk" >&2
    exit 1
fi
mkdir -p /card/esp /card/root
mount "${dev}1" /card/esp
mount "${dev}3" /card/root
export ETC=$(ls -dt /card/root/ostree/deploy/default/deploy/*.0 | head -n 1)/etc
export JOURNAL=$(ls -d /card/root/ostree/deploy/default/var/log/journal/*)
set +e
bash -c "$*"
rc=$?
umount /card/esp /card/root
sync
exit $rc
