#!/bin/bash
set -euo pipefail
mkdir /rootfs
tar -C /rootfs --numeric-owner -xpf -
rm -rf /rootfs/sysroot/ostree /rootfs/.dockerenv
(cd /rootfs && find . -type l -links +1 -print0 | tar --null -T - --hard-dereference -cf /tmp/links.tar && tar -xpf /tmp/links.tar --unlink-first)
cp /rootfs/usr/lib/modules/*/vmlinuz /out/vmlinuz
cp /rootfs/usr/lib/modules/*/initramfs.img /out/initramfs.img
rm -f /out/disk.raw
truncate -s 16G /out/disk.raw
printf 'label: gpt\nsize=1MiB, name=esp\nsize=1MiB, name=boot\nsize=6GiB, name=root\n' | sfdisk -q /out/disk.raw
offset=$(($(partx -g -o START -n 3 /out/disk.raw) * 512))
mkfs.ext4 -q -L root -d /rootfs -E offset=$offset /out/disk.raw 6G
setfiles -n -v -r /rootfs /rootfs/etc/selinux/targeted/contexts/files/file_contexts /rootfs \
    | sed -n -e 's|^Would relabel /rootfs from .* to \(.*\)$|ea_set / security.selinux \1|p' \
        -e 's|^Would relabel /rootfs\(/.*\) from .* to \(.*\)$|ea_set "\1" security.selinux \2|p' > /tmp/labels
debugfs -w -f /tmp/labels "/out/disk.raw?offset=$offset" > /dev/null 2> /tmp/debugfs.log
chown "$1" /out/vmlinuz /out/initramfs.img /out/disk.raw
