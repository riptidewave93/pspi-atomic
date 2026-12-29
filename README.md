# PSPi Atomic

PSPi Atomic is an OS image for othermod's [PSPi 6](https://github.com/othermod/PSPi-Version-6), a board that puts a Raspberry Pi Compute Module in a PSP-1000 shell. It is a Fedora bootc image (`fedora-bootc` 45, aarch64) built only as an emulation handheld. It boots straight into its own launcher, with no desktop, and updates as one image.

![The PSPi Atomic launcher, open on the Systems menu](docs/images/launcher.png)

## Hardware

| Board | Support |
|---|---|
| Raspberry Pi CM4 | Main target. Every feature must work on it. |
| Raspberry Pi CM5 | Best effort, at the level upstream gives it. |
| Pi Zero and Zero 2 W | Not supported. 512 MB is too little for an ostree system. |

## Status

Early development, tested on a CM4 in a PSPi 6. Expect missing features and breaking changes.

What works today:

* PSP, PlayStation and Game Boy Advance games, with PPSSPP, PCSX-ReARMed and mGBA
* Music and videos, with H.264 decoded in hardware
* A web browser with a gamepad mouse and an on-screen keyboard
* Wi-Fi setup and USB storage mode
* Themes with colours, background pictures and animated waves
* Updates from the launcher, with the previous version one button hold away
* Crash reports on the data partition, ready to attach to an issue

Bluetooth controllers and headphones are in the menu, but pairing is not yet proven on hardware.

## Quick start

Every build runs in docker or podman through a make target. See [Building](docs/building.md) for what the host needs.

```sh
make help                 # list every target
make kernel               # out/rpms/kernel-pspi-*.aarch64.rpm
make image                # localhost/pspi-atomic:latest, arm64
make disk                 # out/disk/pspi-atomic.img (sudo)
make flash DEV=/dev/sdX   # write it to a card or to CM4 eMMC (no sudo with docker)
```

Prebuilt disk images are attached to each GitHub Release. [Flashing](docs/flashing.md) covers unpacking them, SD cards, CM4 eMMC and the first boot.

## Layout

| Path | What it holds |
|---|---|
| `kernel/` | Cross build of the Raspberry Pi kernel with the PSPi patches, packaged as an aarch64 RPM |
| `emulators/` | Cross builds of PPSSPP, mGBA and PCSX-ReARMed for aarch64 |
| `image/` | The bootc Containerfile, the boot partition files and the files added to the root filesystem |
| `disk/` | Turns the bootc image into a raw disk image and writes it to a card |
| `launcher/` | The launcher, see [its README](launcher/README.md) |
| `osd/` | The volume and brightness overlay, the gamepad mouse and the browser keyboard |
| `test/` | Headless tests of the session, the launcher and the whole OS in a VM |
| `docs/` | Detailed documentation |

## Documentation

* [Building](docs/building.md): host requirements, make targets, pinned sources and versions
* [Session](docs/session.md): the session, Wi-Fi switch, volume keys and crash reports
* [PPSSPP](docs/ppsspp.md): how the emulator is built and configured
* [mGBA](docs/mgba.md): the Game Boy Advance emulator, its build and controls
* [PCSX-ReARMed](docs/pcsx.md): the PlayStation emulator, its build and controls
* [Browser](docs/browser.md): Firefox, the gamepad mouse and the on-screen keyboard
* [Music and Videos](docs/media.md): formats, controls and hardware decoding
* [Storage](docs/storage.md): partitions, the data partition and USB storage mode
* [Boot](docs/boot.md): boot partition, boot chain, U-Boot, splash and kernel arguments
* [Flashing](docs/flashing.md): writing the image to a card or to CM4 eMMC
* [Update channels](docs/updates.md): stable releases, `main` development builds and how to switch
* [Development VM](docs/vm.md): the x86_64 VM and `make -C test vm-test`
* [Test board](docs/test-board.md): the CM4 IO Board setup with a serial console
* [Remote control](docs/remote.md): screenshots, button presses and a live view of a running PSPi over SSH
* [CI](docs/ci.md): what the GitHub Actions workflows build and test
* [Third party licenses](docs/licenses.md): what the image contains, under which license, and where the source is
* [Contributing](CONTRIBUTING.md)
* [Security](SECURITY.md)

## License

PSPi Atomic is licensed under the [GNU General Public License v3.0](LICENSE). The patches in `emulators/`, `image/patches/` and `kernel/` keep the license of the project they change. [Third party licenses](docs/licenses.md) lists what the image contains.

The build downloads code from othermod's [PSPi-Version-6](https://github.com/othermod/PSPi-Version-6). That code is not part of this repo, belongs to othermod and is not covered by our license. All rights to it stay with othermod. This includes the original lines quoted in the `gamepad-*.patch` files.
