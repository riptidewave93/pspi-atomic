# Third party licenses

PSPi Atomic's own code is under the [GNU General Public License v3.0](../LICENSE). The image also contains software and firmware from other projects, each under its own license. The license texts are in the image under `/usr/share/licenses/`.

## Built from source

The build fetches these at a pinned version or commit and compiles them. The pinned upstream source plus the patches in this repo are the complete source of what the image ships.

| Component | Version pinned in | License | Texts in `/usr/share/licenses/` | Our changes |
|---|---|---|---|---|
| [Raspberry Pi kernel](https://github.com/raspberrypi/linux) | `KERNEL_COMMIT` in `engine.mk` | GPL-2.0 with syscall note | `kernel-pspi/` | `kernel/` |
| [U-Boot](https://git.u-boot-project.org/u-boot/u-boot) | `image/Containerfile` | GPL-2.0+ | `u-boot-pspi/` | `image/uboot/` |
| [labwc](https://github.com/labwc/labwc) | `image/Containerfile` | GPL-2.0 | `labwc/` | `image/patches/labwc-*.patch` |
| [PPSSPP](https://github.com/hrydgard/ppsspp) | `emulators/ppsspp/Containerfile` | GPL-2.0+ | `ppsspp/` | None |
| [mGBA](https://github.com/mgba-emu/mgba) | `emulators/mgba/Containerfile` | MPL-2.0 | `mgba/` | `emulators/mgba/` |
| [PCSX-ReARMed](https://github.com/notaz/pcsx_rearmed) | `emulators/pcsx/Containerfile` | GPL-2.0+ | `pcsx/` | `emulators/pcsx/` |
| [sdl12-compat](https://github.com/libsdl-org/sdl12-compat) | `emulators/pcsx/Containerfile` | Zlib | `pcsx/sdl12-compat/` | None |
| Rust crates in the launcher and `pspi-osd` | `launcher/Cargo.lock`, `osd/Cargo.lock` | Mostly MIT or Apache-2.0 | `pspi-launcher/`, `pspi-osd/` | None |

The emulator and U-Boot folders hold every license file in the source tree, so they also cover bundled libraries, and list some that the build does not use. The crates `lofty`, `lofty_attr` and `ogg_pager` publish no license file. They declare MIT or Apache-2.0.

The gamepad and battery programs are built from othermod's [PSPi-Version-6](https://github.com/othermod/PSPi-Version-6). That code belongs to othermod and is not covered by our license.

## Firmware

| Files | Source | License |
|---|---|---|
| `brcmfmac43455-sdio.bin` and `.clm_blob` | [RPi-Distro/firmware-nonfree](https://github.com/RPi-Distro/firmware-nonfree) | Cypress driver license, in `brcmfmac-firmware/LICENCE.cypress` |
| `BCM4345C0.hcd` | [RPi-Distro/bluez-firmware](https://github.com/RPi-Distro/bluez-firmware) | Cypress driver license, in `brcmfmac-firmware/LICENCE.cypress` |
| Raspberry Pi boot firmware | Fedora's `bcm2711-firmware`, `bcm2712-firmware` and `bcm283x-firmware` | Broadcom license, in the folder of each package |

The Cypress license allows the firmware to be passed on in binary form, only for use with Cypress chips such as the one on the CM4.

## Fonts

The launcher embeds Noto Sans, under the [SIL Open Font License](../launcher/assets/fonts/OFL.txt).

## Fedora and RPM Fusion packages

Everything else comes from Fedora 45 packages, plus `libavcodec-freeworld` from RPM Fusion. `rpm -qi <package>` on the device shows the license of each, and `dnf download --source <package>` fetches its source.

## In this repo

`test/launcher/regulatory.db` is a test copy of the [wireless-regdb](https://git.kernel.org/pub/scm/linux/kernel/git/wens/wireless-regdb.git) database, under the ISC license in `test/launcher/regulatory.db.LICENSE`.
