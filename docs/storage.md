# Storage

## Partitions

The disk image has three GPT partitions. `disk/build.sh` shrinks the root filesystem and its partition to the minimum size, so the image stays small. A recent image was 6 GB, with about 3.4 GB of it in use.

| Partition | Size | Contents |
|---|---|---|
| 1 | 501 MiB | Boot partition (EFI system partition, FAT), see [Boot](boot.md) |
| 2 | 1 GiB | `/boot`, the bootc kernels and boot entries |
| 3 | minimum, then 10 GiB | Root, ext4, the ostree repository and deployments |
| 4 | rest of the card | Data partition, exFAT, made on first boot |

## First boot

On first boot `pspi-data-setup.service` finds fewer than four partitions and:

1. Moves the backup GPT to the end of the card.
2. Grows the root partition and its filesystem to 10 GiB.
3. Makes partition 4 from the rest of the card, named `pspi-data`.
4. Formats it exFAT with the label `PSPI`.
5. Creates `roms/` with `roms/psp/`, `bios/`, `saves/`, `apps/`, `backgrounds/`, `music/` and `videos/` on it.

On later boots it finds four partitions and does nothing.

## Data partition

`var-mnt-data.mount` mounts the data partition at `/var/mnt/data` for user `pspi`, after `systemd-fsck` checks it at every boot. It mounts with `errors=remount-ro`. The launcher reads backgrounds from `backgrounds/` and games from `roms/psp/`, `roms/gba/` and `roms/psx/`. PPSSPP keeps its saves and settings in `saves/ppsspp/`, see [PPSSPP](ppsspp.md). mGBA keeps its saves in `saves/mgba/`, see [mGBA](mgba.md). PCSX-ReARMed keeps memory cards and save states in `saves/pcsx/` and reads a BIOS from `bios/`, see [PCSX-ReARMed](pcsx.md). Crash reports go in `logs/`, see [Session](session.md#crash-reports).

## USB storage mode

Settings > USB Storage shares the data partition with a computer. Without it the port only charges, which is the default.

Storage starts `pspi-usb-storage.service`, which a polkit rule lets user `pspi` start and stop. Its script `/usr/libexec/pspi/usb-storage`:

1. Unmounts the data partition.
2. Switches the dwc2 controller to device mode through `/sys/class/usb_role`.
3. Shares the partition as a USB mass storage gadget through configfs.

Stopping it, or the computer ejecting the drive, unbinds the gadget and switches back to host mode. Then it runs `fsck.exfat -a` and mounts the partition again. The service is never enabled and configfs is empty at boot, so every boot starts with the port only charging and the partition mounted.

The `pspi-usb` overlay replaces upstream's `dtoverlay=dwc2,dr_mode=host` in `pspi.txt` for the CM4 and CM5. It sets `dr_mode` to `otg`, adds a `usb-role-switch` that defaults to host, and keeps the gadget FIFO sizes of the stock `dwc2` overlay. The port stays a host until Storage is picked.

`kernel/dwc2-role-switch.patch` fixes the switch to device mode while a computer powers the port. The computer's VBUS already makes the B session valid, so stock dwc2 skips the mode change and the core stays forced into host mode, with `FORCEHOSTMODE` set in `GUSBCFG` and the gadget `not attached`. The patch always forces the mode that matches the role, as dwc2 already does on resume. Mainline has the same bug (checked 2026-12-15).
