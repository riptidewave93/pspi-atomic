#!/bin/bash
set -euo pipefail

img=$1
dev=$2

if [ "$(lsblk -dno TYPE "$dev")" != disk ] || [ "$(lsblk -dno TRAN "$dev")" != usb ]; then
    echo "$dev is not a USB disk" >&2
    exit 1
fi
for p in $(lsblk -lnpo NAME "$dev"); do
    umount "$p" 2> /dev/null || true
done
dd if="$img" of="$dev" bs=4M conv=fsync status=progress
partx -u "$dev" || true
