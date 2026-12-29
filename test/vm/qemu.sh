#!/bin/bash
set -euo pipefail
audio=none
if [ -S "$XDG_RUNTIME_DIR/pipewire-0" ]; then
    audio=pipewire
fi
exec qemu-system-x86_64 -machine q35,accel=kvm -cpu host -smp 2 -m 2G \
    -kernel /out/vmlinuz -initrd /out/initramfs.img \
    -append "root=/dev/vda3 rw console=ttyS0 enforcing=0 systemd.firstboot=off rhgb plymouth.ignore-serial-consoles" \
    -drive file=/out/disk.raw,format=raw,if=virtio -snapshot \
    -vga none -device bochs-display,xres=800,yres=480,xmax=800,ymax=480 \
    -nic user,model=virtio-net-pci \
    -audiodev "$audio,id=snd" -device virtio-sound-pci,audiodev=snd \
    -monitor unix:/tmp/monitor.sock,server,nowait \
    "$@"
