# Test board

The PSPi LCD overlay drives GPIO 14 and 15, so the PSPi has no serial console. A CM4 on a CM4 IO Board is the test board.

## Test board image

`make flash RIG=1 DEV=/dev/sdX` runs `make rig`, then writes `out/disk/pspi-atomic-rig.img`. That is a copy of the disk image with these changes on its boot partition:

* `pspi.txt` drops the LCD overlay and adds `enable_uart=1` and `uart_2ndstage=1`.
* `lcd.txt` is empty, which also drops the `pspi-noeth` overlay.
* `uboot.env` is the test board environment. It reads input from serial, applies `vc4-kms-v3d-pi4` like the PSPi one and leaves the mini UART on for Linux.
* `EFI/fedora/grub.cfg` sets `pspi_debug` to `loglevel=7 systemd.show_status=1`, so the kernel and systemd log in full.

Firmware, U-Boot, GRUB and the kernel then log to the UART on GPIO 14 and 15 at 115200 baud, and HDMI shows the splash.

## Serial console

`make serial` attaches the USB serial adapter set by `SERIAL`, by default `/dev/ttyACM0`, such as a Raspberry Pi Debug Probe. It appends everything the board prints to `out/rig/serial.log` and passes what is written to `out/rig/serial.sock` to the board.
