# Flashing

## SD card or USB card reader

```sh
make flash DEV=/dev/sdX
```

`make flash` writes `out/disk/pspi-atomic.img` with `disk/flash.sh`. The script refuses anything but a whole USB disk and unmounts its partitions first. Check the device name with `lsblk` before writing, because everything on it is lost.

## CI builds

Each release has a disk image attached, with a `SHA256SUMS` file, see [Releases](ci.md#releases). Every push to `main` also uploads a development build as a workflow artifact, see [CI](ci.md#disk-image). Release images follow the `stable` channel and `main` builds follow `main`, see [Update channels](updates.md). Download the `.img.tar.xz` file, then unpack it into `out/disk/`. GNU tar detects the xz compression and restores the image as a sparse file.

```sh
mkdir -p out/disk
tar -xf pspi-atomic-main-<date>-<commit>.img.tar.xz -C out/disk
make flash DEV=/dev/sdX
```

## CM4 eMMC

A CM4 with eMMC needs `make rpiboot` first:

1. Disable the CM4's eMMC boot. On the CM4 IO Board that is jumper J2.
2. Connect the board's USB port to the computer.
3. Run `make rpiboot`. It builds raspberrypi/usbboot in a container and runs it, and the eMMC shows up as a USB disk.
4. Run `make flash DEV=/dev/sdX` with that disk.
5. Remove the jumper and power the board again.

## First boot

The first boot makes the data partition from the rest of the card, see [Storage](storage.md). The development login is user `dev`, password `pspi`, over SSH once the PSPi is on Wi-Fi and Settings > System > SSH Server is on. Change that password with `passwd` on the first login, because every image ships with it.

## Test board image

`make flash RIG=1 DEV=/dev/sdX` writes the image for the CM4 test board in place of the PSPi one, see [Test board](test-board.md).
