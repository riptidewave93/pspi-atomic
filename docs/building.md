# Building

Every build step runs in a container through a make target. Nothing is compiled on the host.

## Requirements

* docker or podman. The Makefile uses docker when both exist. Set `CONTAINER_ENGINE` to override it.
* On an x86_64 host, qemu-user-static with binfmt for aarch64, for `make image` and `make disk`. An arm64 host builds them natively.
* podman and sudo for `make disk`, because bootc-image-builder needs rootful podman.
* `mtools` and `util-linux` on the host, for `make disk`.
* `/dev/kvm` for `make -C test vm` and `make -C test vm-test`, which need no sudo.

## Targets

`make help` lists every target. It is the default goal.

```sh
make kernel             # out/rpms/kernel-pspi-*.aarch64.rpm
make ppsspp             # out/ppsspp, PPSSPP for aarch64
make mgba               # out/mgba, the mGBA SDL frontend for aarch64
make pcsx               # out/pcsx, the PCSX-ReARMed frontend for aarch64
make image              # localhost/pspi-atomic:latest, arm64
make disk               # out/disk/pspi-atomic.img
make flash DEV=/dev/sdX # writes it to a USB card reader or rpiboot eMMC, RIG=1 for the test board
make test               # every test, results and screenshots in out/<name>
make test T="wifi usb"  # only some of them
make -C test help       # lists the tests
make -C test vm         # boots the x86_64 development image in a window
make -C test vm-test    # out/vm/*.png, boots it headless and runs its checks
make clean              # removes out/ and the kernel build volume
```

`make image` needs the kernel RPM in `out/rpms/` from `make kernel`. It builds the three emulators first, which takes seconds when nothing changed. `make disk` needs the image from `make image`.

## Tests

| Path | What it tests |
|---|---|
| `test/session/` | The session headless: labwc, the volume OSD, PipeWire and the launcher |
| `test/osd/` | The OSD in a headless labwc, driven by the real autostart and volume script against a fake `wpctl`, and by `bright` lines as the gamepad daemon sends them |
| `test/launcher/` | The launcher headless: the Wi-Fi menu, country picker and status icon against a fake `nmcli`, `iw`, `systemctl` and fake kernel files, the Theme menu against fake background images, the games list against fake files in `roms/psp`, the Sound and About pages against a fake `wpctl`, a fake `os-release` and tmpfs mounts, the USB menu against a fake `systemctl` and a fake configfs gadget, and the Date and Time menu against a fake `timedatectl` |
| `test/intro/` | The launcher intro frame by frame against the splash and the normal launcher |
| `test/bluetooth/` | The Bluetooth menu against a fake BlueZ |
| `test/gamepad/` | The patched gamepad daemon against a fake ATmega and uinput |
| `test/ppsspp/` | PPSSPP in an arm64 headless session, not part of `make test` |
| `test/esp/` | The boot partition update script on plain directories, a small tmpfs and a FAT image made with mtools |
| `test/crash/` | The crash reports: systemd in a container with the image's units and stand-in daemons that are killed, stopped and restarted, with and without the data partition |
| `test/vm/` | The x86_64 development VM: qemu tools image, disk builder, boot script, headless test, and the files only the VM image adds |

## Kernel

`make kernel` cross compiles the Raspberry Pi kernel (`rpi-6.18.y`) for arm64 in a Fedora container. `kernel/build.sh` applies the PSPi audio patches and `kernel/dwc2-role-switch.patch`, adds the `pspi_battery` driver and merges `kernel/pspi.config` into `bcm2711_defconfig`. It builds the PSPi device tree overlays from upstream sources and packages the kernel, modules, device trees and overlays as `kernel-pspi`. The sources and build tree live in the `pspi-kernel-build` volume, so rebuilds are incremental.

## PPSSPP

`make ppsspp` cross compiles PPSSPP for aarch64 in about a minute, with no QEMU. See [PPSSPP](ppsspp.md) for the build options and defaults. `emulators/ppsspp/Containerfile` installs an aarch64 Fedora sysroot into the x86_64 build container, then builds with clang and lld. Two details make that work:

* `dnf --forcearch=aarch64 --installroot=/sysroot` installs `filesystem` in its own transaction first. In one transaction with the rest, the `/lib64` symlink fails to unpack, because the directory already exists.
* CMake gets `CMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER`. With only `CMAKE_SYSROOT`, it finds the sysroot's aarch64 `ar`, which cannot run on the build host.

## OS image

`image/Containerfile` has these stages:

| Stage | What it does |
|---|---|
| `pspi` | Builds the upstream gamepad and battery daemons, the `pspi-usb`, `pspi-noeth`, `pspi-wifi` and `pspi-uboot-i2c` overlays, `pspi.txt` and the test board U-Boot environment |
| `splash` | Renders `image/splash/splash.svg` to the Plymouth PNG and the U-Boot bitmaps |
| `uboot` | Cross-compiles U-Boot with the PSPi logo and environment, see [Boot](boot.md#u-boot) |
| `launcher` | Builds the launcher |
| `osd` | Builds the volume OSD |
| `labwc` | Builds labwc with the splash patch, see [Handoff to the launcher](boot.md#handoff-to-the-launcher) |
| `base` | `fedora-bootc` with labwc, PipeWire, NetworkManager, the launcher, the volume OSD and `image/rootfs/` |
| `vm` | The x86_64 development VM image, see [Development VM](vm.md) |
| final | Replaces the Fedora kernel with `kernel-pspi`, adds the Pi firmware, U-Boot, the boot partition files and PPSSPP, and runs `bootc container lint` |

## Pinned sources

`KERNEL_COMMIT` in the `Makefile` and `PSPI_COMMIT` in `engine.mk` pin the raspberrypi/linux and othermod/PSPi-Version-6 commits. `FEDORA` in `engine.mk` sets the Fedora release. The PSPi sources are fetched at build time and never copied into this repo. The `uboot` stage pins the U-Boot release tarball by its SHA-256. Each emulator pins its own version at the `ARG` lines in `emulators/<name>/Containerfile`.

## Versions

`make image` sets the OS version to its build time in UTC and the commit, such as `20261213.1405.1a2b3c4`. Without git, `nogit` takes the place of the commit. The version goes in `IMAGE_VERSION` in `/usr/lib/os-release` and in the `org.opencontainers.image.version` label, which `bootc status` shows. The VM image has `IMAGE_VERSION=dev`. The launcher shows the version on its About page.

## Users

The development login is user `dev`, password `pspi`, in group `wheel`. `disk/config.toml` sets it when the disk image is made.

User `pspi` runs the session. It lives in `/usr/lib/passwd` with no password and is a member of `video`, `audio`, `input` and `render` in `/usr/lib/group`, so both update with the image.

## Password prompts

`make disk` runs sudo. `make card` and `make flash` run it only with a rootless engine, such as podman run as a user. `SUDO="sudo -A"` with `SUDO_ASKPASS` set gives a password popup in place of a terminal prompt.
