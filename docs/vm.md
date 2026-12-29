# Development VM

`make -C test vm` builds the `vm` stage of `image/Containerfile` as `localhost/pspi-atomic:vm`. It is an x86_64 image that shares every step with the Pi image except the kernel and the boot files. The target turns the image into `out/vm/disk.raw` and boots it with KVM in an 800x480 window. qemu, mkfs and sfdisk run in the `localhost/pspi-vm-tools` container, nothing runs as root on the host, and the disk is rebuilt only when the image changes.

`make -C test vm-test` boots the same disk headless and checks the session, storage, Wi-Fi, the Wi-Fi country, volume, the Sound and About pages, USB storage, crash reports, and the boot partition update service on a FAT partition. It saves screenshots to `out/vm/`.

## Disk

* The disk is GPT like the real card: two 1 MiB placeholders, then the root as partition 3, so `pspi-data-setup` adds the exFAT data partition 4 on boot.
* `/sysroot` is mounted from `/etc/fstab`, as on a bootc system.
* Every boot starts from the clean disk, because qemu runs with `-snapshot`.
* The disk build labels every file with the image's own SELinux file contexts. It uses `setfiles -n` to compute them and `debugfs` to write them, so no root or loop device is needed.
* The VM runs SELinux permissive, and `make -C test vm-test` fails on any AVC denial.

## Using the VM

* The terminal running `make -C test vm` is the serial console, logged in as root. `Ctrl-a x` quits.
* Arrow keys, Enter, Escape and Backspace drive the launcher.
* F10, F11 and F12 are remapped in the VM to mute, volume down and volume up, so they reach the labwc volume keybindings.
* Sound plays through the host's PipeWire with virtio sound.

## Wi-Fi

* `mac80211_hwsim` adds two Wi-Fi radios.
* `wlan1` runs a WPA2 test access point named `PSPi Test`, password `12345678`, with DHCP. NetworkManager leaves it alone.
* `wlan0` is the client the launcher uses.
* `rfkill block wifi` on the console stands in for the Wi-Fi switch.
* Wired networking is qemu user networking.

## USB storage

`dummy_hcd` adds a USB device controller wired to a host controller in the same VM. Settings > USB Storage shows the data partition to the VM itself as `/dev/sda`. `make -C test vm-test` checks the unmount, the drive, an eject from that side, switching back with A, and a reboot while in Storage.

## What the VM does not cover

* The Pi boot chain: firmware, U-Boot, GRUB and the `bootc` deployment
* The Pi kernel and its patches
* The DPI panel and backlight
* The gamepad and battery daemons and anything on I2C
* `brcmfmac` and the real audio hardware

The Fedora kernel has no wireless extensions, unlike the Pi kernel, so `/proc/net/wireless` is missing and the status icon shows one bar while connected. It also has no `test_power`, so there is no battery icon.
