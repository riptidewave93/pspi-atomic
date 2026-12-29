# Boot

## Boot chain

1. The Pi firmware reads `config.txt` from the boot partition.
2. It loads U-Boot, the device tree and the overlays from the `pspi/` folder.
3. U-Boot draws the splash and starts GRUB over EFI.
4. GRUB boots the bootc deployment with no menu and leaves U-Boot's frame on screen.
5. Plymouth draws the same frame on vc4 from the initramfs until labwc takes the display.
6. The launcher draws the same frame again and animates from it into the menu.

## Boot partition

The boot partition is partition 1 of the card. Its files come from `/usr/lib/pspi/esp/` in the image, and `disk/build.sh` copies them in when the disk image is made.

| File | Source | Purpose |
|---|---|---|
| `config.txt` | `image/esp/config.txt` | Firmware settings. It includes `lcd.txt` and `pspi.txt`. |
| `lcd.txt` | `image/esp/lcd.txt` | CM4 DPI panel settings and the `pspi-noeth` overlay |
| `pspi.txt` | upstream `scripts/config/config.txt` | Upstream's PSPi fragment, with `dtoverlay=dwc2,dr_mode=host` replaced by `dtoverlay=pspi-usb` |
| `start4*.elf`, `fixup4*.dat` | `bcm2711-firmware` | CM4 firmware |
| `pspi/rpi-u-boot.bin` | the `uboot` stage | U-Boot for `rpi_arm64` with the PSPi logo and environment built in |
| `pspi/*.dtb`, `pspi/overlays/` | `kernel-pspi` and the `pspi` stage | Device trees and overlays, the PSPi ones included |
| `EFI/` | bootc-image-builder | GRUB |

`os_prefix=pspi/` makes the firmware load U-Boot, the device trees and the overlays from `pspi/`. No device tree sits at the partition root, so U-Boot passes on the firmware's device tree with the PSPi overlays applied. The firmware's own rainbow splash is off.

### Updates

bootc never writes the boot partition. `pspi-esp-sync.service` brings it up to date with `/usr/libexec/pspi/esp-sync`, which copies changed files from `/usr/lib/pspi/esp/` of the running image. The script mounts the partition for itself. If it is already mounted, such as at `/boot/efi`, the script unmounts it first and mounts it again when done. If something is using it, the script waits for the next boot. `journalctl -u pspi-esp-sync` shows what changed.

When it runs:

* A timer starts it 90 seconds after boot, and only if the session has run without a restart. A new version that fails to start never touches the boot partition, so the old one still matches it.
* The new files are used from the next boot. The first boot of a new version runs with the old device tree and U-Boot.
* After an L and R boot, `pspi-prev` is on the partition and the script leaves everything alone. The default version is still the new one.
* After `bootc rollback` the older version is the default, so it puts its own files back.

This gives one rule for changes to the image. The kernel must boot with the boot files of the version before it, and with those of the version after it. If a change needs a new overlay and a new kernel at once, ship the overlay one release earlier.

How a file is replaced:

1. All changed files are copied to `pspi/overlays/pspi-sync/`, synced, read back from the card and compared.
2. The current files are copied to `pspi-backup/`, which replaces the last backup.
3. Each file is renamed into place: device trees, overlays and splash, then each firmware pair, then U-Boot, then the text files with `config.txt` last.

If the card is full or a copy fails before step 3, the work files are removed and nothing else changes.

FAT has no journal, and a rename over an existing file is two writes. The partition is mounted with `dirsync`, so the kernel first points the live name at the new data and only then removes the old name. A power cut between the two leaves both names on the same data. `/var/lib/pspi-esp/busy` marks an unfinished update, and the next run starts with `fsck.fat -a`. That empties the second name it reads. The work folder sits inside `pspi/overlays/`, below every folder that holds live files, so the second name is always the work copy. Then the update carries on and keeps the backup from before the interruption. No rename protects against a card that loses data it reported as written.

Files that are not in the image, such as `EFI/`, `uboot.env` or your own copies, are never touched. `pspi-backup/` belongs to the script.

Text files edited by hand are kept, and the log says so at each boot. A text file counts as unedited when it matches the version the script last installed, recorded in `/var/lib/pspi-esp/installed`, or the version in any installed deployment. On its first run the script also accepts `pspi.txt` when its only change is a `dtoverlay=dwc2,dr_mode=` line in place of `dtoverlay=pspi-usb`. To go back to updates for an edited file, copy the image's version over it. Every other file is always replaced when it differs, a hand copied U-Boot too. `systemctl mask pspi-esp-sync.timer` stops that.

If a PSPi does not boot after an update, put the card in a computer and copy the contents of `pspi-backup/` over the top of the boot partition.

## LCD

On the CM4, `lcd.txt` makes the firmware drive the LCD over DPI with the panel's timings, so U-Boot gets an 800x480 framebuffer. `dpi_output_format=0x00137` is 24-bit RGB888 in GRB order, with neither sync inverted. The panel wires the top 6 bits of each colour. The firmware's 18-bit format puts the 6 bits at the bottom of each byte and left the panel dim, while 888 puts the top bits on the wired pins. GPIO 14 and 15 carry the two low bits of red, but start on the UART, whose idle level is high. That gave black a red tint. So `lcdpins` in `image/uboot.txt` drives both low as soon as U-Boot runs its `preboot` commands. Red misses its two low bits until vc4 takes over. The test board needs the UART and skips `lcdpins`.

The firmware leaves DPI alone when `config.txt` loads `vc4-kms-v3d`, so `config.txt` does not load it. U-Boot applies `vc4-kms-v3d-pi4` to Linux's device tree instead.

## U-Boot

The `uboot` stage builds U-Boot 2026.10, the release Fedora ships, from `rpi_arm64_defconfig` and `image/uboot/pspi.config`. It cross-compiles on the build host, so it takes seconds and stays cached until its inputs change.

* `image/splash/splash.svg` is the 800x480 splash. The `splash` stage renders it with `rsvg-convert` to `splash.png` for Plymouth, and with ImageMagick to 8-bit RLE bitmaps: the U-Boot logo, and `pspi/splash-prev.bmp` with "Starting previous version…" on the status line. U-Boot draws the logo when it starts the video device.
* `image/uboot/pspi.patch` centres the logo, so the full frame lands where a full-screen render would, and asks the firmware for BGR pixel order. That is the XRGB8888 layout U-Boot, EFI GOP and the simplefb node for Linux all assume, so red and blue are no longer swapped.
* `image/uboot.txt` is the default environment, with each `\e` replaced by the escape character. The boot partition has no `uboot.env`, so U-Boot uses it. The test board image adds its own `uboot.env`.

The environment:

* `bootdelay=0` and `stdin=nulldev`, so nothing waits for input.
* `stdout` and `stderr` are serial only, so U-Boot's own messages stay off the LCD.
* `preboot` runs `splash`. With `stdout` set to serial, U-Boot does not start the video device until EFI, so `splash` sets `stdout` to `serial,vidconsole` and back, which starts it and draws the logo.
* `preboot` then runs `pspiprev`, see [Previous version](#previous-version).
* `preboot` then runs `linuxdt`. It hands Linux a copy of the device tree with `vc4-kms-v3d-pi4` applied and the mini UART disabled, so vc4 drives the LCD, `/dev/console` is the LCD and an emergency shell shows there. It also removes the `i2c-pspi` node, which is for U-Boot only.
* `bootcmd` runs `bootflow scan` on the MMC. If no system boots, it prints `No bootable system found` in red.

The `pspi-noeth` overlay disables the CM4 Ethernet, which the PSPi lacks, so U-Boot and GRUB do not wait for its PHY.

## GRUB

GRUB boots without a menu, set by `configs.d/05_pspi.cfg` in `/usr/lib/bootupd/grub2-static`. It stays on the EFI text console, which U-Boot sends to serial only, so U-Boot's frame stays on the LCD. Fedora's signed GRUB has no `background_image`, and `gfxterm` alone clears the screen.

## Previous version

Holding L and R at power on boots the previous deployment.

* The ATmega reports the buttons only over I2C on GPIO 2 and 3, and U-Boot has no driver for the Pi's I2C controller. The `pspi-uboot-i2c` overlay adds a bit-banged `i2c-gpio` bus on those pins as bus 20.
* `pspiprev` reads the button word from the ATmega at 0x10. With L (bit 8) and R (bit 7) both down, it shows `splash-prev.bmp` and writes the marker `pspi-prev` to the boot partition. Otherwise it removes a marker left from the last boot, so the boot partition is only written after a fallback boot.
* `05_pspi.cfg` finds the marker with `search --file` and sets `default=ostree-1`. GRUB names each menu entry after its BLS file, and ostree numbers the files from the oldest deployment, so with two deployments `ostree-1` is the previous one. On a card with only one deployment, `ostree-1` is the current one, so it boots that.

## Plymouth

The `pspi` script theme in `/usr/share/plymouth/themes/pspi` draws `splash.png` centred and one status line, Inter 15 px in `#6b7078` centred at y 430, for `plymouth display-message`. `pspi-data-setup` shows "Setting up storage…" while it creates the data partition. At shutdown and reboot the theme shows "Shutting down…" or "Restarting…", from `Plymouth.GetMode()`. `/usr/lib/systemd/logind.conf.d/50-pspi.conf` sets `EnableWallMessages=no`, so no "going down" wall text flashes on the console before the splash. The launcher also passes `--no-wall`. As root, a plain `systemctl reboot` turns the wall messages back on, so use `systemctl --no-wall reboot` over SSH.

* `/usr/lib/dracut/dracut.conf.d/50-pspi.conf` loads `vc4` in the initramfs with `force_drivers`, so Plymouth runs on KMS from the start. With udev loading it, the switch to the real root came first and vc4 bound 8 s later. It also loads `i2c-brcmstb` and `panel-simple`, which vc4 waits for: the HDMI DDC bus and the DPI panel. `simpledrm` loads first and drives the firmware framebuffer as a DRM device until vc4 takes over, so Plymouth never falls back to text. `initrd-cleanup.service.d/50-pspi.conf` keeps the initramfs from ending until udev has announced vc4's card. Without it udev can stop a few milliseconds too early. Plymouth then misses the card, and the screen stays black for 5 s, until udev announces it again in the real root. The kernel has `simpledrm` instead of `simplefb` for this, set in `kernel/pspi.config`.
* `/etc/fonts/local.conf` makes Inter the default sans font. Plymouth's initramfs label plugin uses the default font.
* `pspi-session.service` conflicts with `plymouth-quit.service`, see [Handoff to the launcher](#handoff-to-the-launcher). It does not set `TTYReset` or `TTYVTDisallocate`. Both switch tty1 back to text mode, which shows a black console with a cursor between the splash and labwc. It is ordered before Plymouth's poweroff, reboot, halt and kexec units, so at shutdown labwc releases the display before Plymouth takes it.

## Handoff to the launcher

* During a boot the theme shows moving waves under the logo. They are 150 frames of 300x40 in one 3000x600 sheet, `wave.png`, which the `splash` stage draws from `image/splash/wave.awk`. They keep moving until labwc takes the display.
* labwc first loads the pictures and starts a throwaway renderer, which reads Mesa from the card and takes seconds on a cold boot. Then it creates `/run/pspi/labwc-ready` and waits up to 3 s for `/run/pspi/wave`. `pspi-handoff.path` sees the first file and starts `pspi-handoff.service`, which runs `plymouth deactivate` and writes the wave frame Plymouth stopped at to the second. Plymouth picks its frame from the time since plymouthd started, so the script works out the frame from the process start time. labwc continues from that frame. Plymouth then drops DRM master but keeps its device and framebuffer open, so the splash stays on the LCD while labwc loads. `plymouth quit --retain-splash` at this point would blank it: when Plymouth closes the device, the kernel removes its framebuffer and turns the plane off.
* Stock labwc commits a black frame when it takes the display, before it starts the launcher, so the screen stays black until the launcher's first frame. `image/patches/labwc-splash.patch` adds the image named in `LABWC_SPLASH` to labwc's first frame, centred, and removes it when the first window opens. It plays the waves from `LABWC_SPLASH_WAVE` under the logo, and fades them out over that first window in 0.4 s. The launcher opens its window only when its background is loaded, so the waves run until its own animation starts. Both are set to Plymouth's files in `/usr/share/pspi/labwc/environment`. The sizes and the position of the waves are in the patch, `pspi.script` and `wave.awk`, so change all three together. A missing file leaves labwc as it was.
* At shutdown there is about a second between labwc and Plymouth, in which the kernel shows its own framebuffer. `ExecStop` runs `/usr/libexec/pspi/cover-console`, which writes the "Restarting…" or "Shutting down…" picture to `/dev/fb0` before labwc stops, and turns every console colour black so text printed in that second stays invisible. `session-.scope.d/50-pspi.conf` orders login sessions before `pspi-session.service`, so at shutdown systemd leaves labwc running until the picture is written. Without it the screen was black for about 0.6 s. The `splash` stage renders both pictures as raw 16-bit frames, the format of the PSPi's `/dev/fb0`. Other formats are left alone.
* The `labwc` stage in `image/Containerfile` builds the patched labwc, in the version Fedora ships and without Xwayland. The build fails when Fedora moves to another wlroots release. Raise the labwc version and check the patch then.
* The launcher draws the splash as soon as it has a GL context. It opens gamepads, scans for games and builds its fonts after that. It then plays its intro, see the [launcher README](../launcher/README.md#intro).
* After its first menu frame the launcher writes `/run/pspi/launcher-up`. `pspi-splash.path` sees the file and starts `pspi-splash.service`, which quits Plymouth. The file also stops the intro from playing again when the session restarts. `/run` is empty after a reboot.
* `ExecStopPost` quits Plymouth too. It covers a session that ends before the launcher's first menu frame, so a new Plymouth can start for the shutdown splash.

## Kernel arguments

`/usr/lib/bootc/kargs.d/10-pspi.toml` sets the kernel arguments. Boot is quiet: `quiet loglevel=3 systemd.show_status=error vt.global_cursor_default=0`. `rhgb` starts Plymouth, and `plymouth.ignore-serial-consoles` keeps it graphical on the test board, which has a serial console. Panics, oopses, failed units and emergency shells still print. With `console=ttyS0,115200 console=tty1` the last one, tty1 on the LCD, becomes `/dev/console`. `ttyS0` is the mini UART, which only the test board keeps.

The last argument, `$pspi_debug`, is a GRUB variable that is empty on the PSPi. The [test board](test-board.md) image sets it for verbose logs.

The other arguments enable the headphone output and mono mix of `snd_bcm2835`, limit the 8250 driver to one UART, and set `coherent_pool=1M` and `cma=256M`, which the video decoder needs.
