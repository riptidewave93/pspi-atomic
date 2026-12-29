# Session

## Launcher session

`pspi-session.service` logs in user `pspi` on tty1 and starts labwc with the config in `/usr/share/pspi/labwc`. labwc runs the launcher fullscreen and exits with it, and systemd restarts the session. It never gives up. The wait between restarts grows from 1 to 10 seconds, so a launcher that always crashes does not flicker nonstop. Every window is maximized with no decorations. The `environment` file there hides the pointer and sets `WLR_SCENE_DISABLE_DIRECT_SCANOUT=1`. The HVS can only reach the first 1 GB of RAM, so putting a client's buffer straight on screen went through swiotlb bounce buffers, failed on every frame with "swiotlb buffer is full". labwc now always composites. The launcher itself is documented in [its README](../launcher/README.md).

On the first start after boot the launcher continues from the boot splash with a short intro. A restarted session goes straight to the menu. See [Handoff to the launcher](boot.md#handoff-to-the-launcher).

The launcher always reads its menu from the read only default in `/usr/share/pspi-launcher/config.toml`, so menu changes arrive with image updates. A `config.toml` in `~/.config/pspi-launcher/` is ignored.

Choices made in the launcher are overrides on top of it, saved in `~/.config/pspi-launcher/settings.toml`, which is `/var/home/pspi/.config` and survives updates: the theme color, background image, wave style, and the clock and date format. The other settings menus act on the system and are kept by it. The gamepad daemon keeps the brightness and the dim time in `/var/lib/pspi-gamepad`, WirePlumber keeps the volume, mute and output in `~/.local/state/wireplumber`, NetworkManager keeps Wi-Fi networks and their band choice, BlueZ keeps paired devices, systemd keeps the SSH server state, the timezone and the network time switch, and USB storage mode lasts until it is left.

## Wi-Fi switch

The left switch on the PSPi turns Wi-Fi off. The gamepad daemon, patched by `image/patches/gamepad-rfkill.patch`, soft blocks every WLAN radio through `/dev/rfkill`, and NetworkManager treats a blocked radio as disabled. `systemd-rfkill` is masked so a saved rfkill state cannot override the switch at boot. A polkit rule lets user `pspi` scan, connect and change system connection profiles.

## Bluetooth

The CM4 radio has its Bluetooth side on the PL011 UART, on GPIO 30 to 33 inside the module. The LCD uses GPIO 0 to 27 and U-Boot uses the mini UART, so nothing overlaps. The device tree enables the `brcm,bcm43438-bt` node by default, so `hci_uart` attaches by itself and no overlay or attach service is needed. `BCM4345C0.hcd` is not in Fedora's firmware packages. The image takes it from RPi-Distro/bluez-firmware at a pinned commit.

`bluetooth.service` starts when the kernel finds the adapter. `/etc/bluetooth/main.conf` sets `AutoEnable=false`, so the radio stays off until Settings > Bluetooth turns it on. The launcher keeps that choice in `settings.toml` and turns the radio on again at each start. BlueZ's own D-Bus policy lets any local user drive it, so user `pspi` needs no polkit rule.

The Wi-Fi switch does not touch Bluetooth. The gamepad daemon blocks only WLAN radios, so headphones and controllers keep working with Wi-Fi off.

* Sound: PipeWire has its Bluetooth plugin in `pipewire-libs`. WirePlumber gives a Bluetooth output priority 1010, above the built-in card at 1009 at most, so sound moves to headphones when they connect and back when they leave. An output picked by hand in Settings > Sound wins over that. Connecting headphones from the Bluetooth menu clears that pick with `wpctl clear-default`. Headphones that reconnect by themselves do not.
* Volume: `/usr/libexec/pspi/volume` acts on the default output, so the keys follow the headphones. It keeps their level apart from the speaker and jack levels, and the OSD shows the headphones icon. Plugging the jack while Bluetooth plays changes nothing.
* Controllers: the launcher and PPSSPP take input from every pad. mGBA also reads every pad, with the button numbers of the built-in one, which other pads may number differently. PCSX-ReARMed binds pads by name, so a new pad needs its buttons set once in its menu. SDL sorts pads by event number, so the built-in pad, created at boot, stays first unless `pspi-gamepad.service` restarts while another pad is connected.

## Wi-Fi country

Settings > Network > Country sets the regulatory country, which decides the channels and power the Wi-Fi may use.

* `iw reg set` reaches the firmware: cfg80211 calls `brcmfmac`, which sends the country to the chip. The `brcm,ccode-map-trivial` property from the `pspi-wifi` overlay makes that work, see [Boot](boot.md). NetworkManager and wpa_supplicant set no country.
* A udev rule from `wireless-regdb` runs `setregdomain` when the Wi-Fi device appears. It uses `COUNTRY` in `/etc/sysconfig/regdomain`, or else the country of the time zone. Automatic means that file does not exist.
* `pspi-country-zone.path` runs `setregdomain` again when the time zone changes.
* While connected, the kernel uses the country the access point announces, with Automatic and with a picked country. It returns to the setting after a disconnect.
* With no time zone and no access point the country stays unknown, `00`, and the chip keeps its own default.

The launcher starts `pspi-country@auto.service` or `pspi-country@<code>.service`, which writes or removes the file and applies the country. The polkit rule `50-pspi-country.rules` lets user `pspi` start only `auto` and two letter codes, and `/usr/libexec/pspi/country` refuses codes that are not countries.

## System settings

Settings > System > SSH Server turns `sshd.service` on and off, default off, because every image has the same development password. `00-pspi.preset` keeps it off. The state is the real `systemctl is-enabled` state in `/etc`, so it survives reboots and updates. polkit's `manage-unit-files` action carries no unit name in systemd 262, so it cannot be limited to sshd. Instead the launcher starts `pspi-sshd@enable.service` or `pspi-sshd@disable.service`, a oneshot template that runs `systemctl enable --now` or `disable --now` on `sshd.service` as root. The polkit rule `50-pspi-sshd.rules` lets user `pspi` start only those two units.

### Factory Reset

Settings > System > Factory Reset starts `pspi-reset.service`. It turns network time on and SSH and background updates off, their defaults, leaves the marker `/var/lib/pspi-reset` and restarts. On the next boot `pspi-reset-apply.service` runs `/usr/libexec/pspi/reset` before the session starts, and the marker goes last, so a power cut only makes it run again.

* Erased: the home folder of user `pspi` with launcher, emulator and browser settings and browser downloads, Wi-Fi networks, Bluetooth pairings, brightness and dimming, the time zone, the Wi-Fi country and the PPSSPP settings.
* Kept: everything else on the data partition, so games, saves, memory cards, music and videos, and also the OS version and user `dev`.

The polkit rule `50-pspi-reset.rules` lets user `pspi` start only that unit.

## Updates

Settings > System > Search for Updates and Auto Update both run `/usr/libexec/pspi/update` as root, through the template `pspi-update@.service`. It runs `bootc upgrade`, which downloads the image and stages it for the next boot. Without `--apply`, bootc never reboots. ostree finishes a staged update at shutdown, so it applies on a restart and on a power off.

* Search for Updates starts `pspi-update@now.service`.
* Auto Update turns `pspi-update.timer` on and off. The timer starts `pspi-update@auto.service` 5 to 15 minutes after boot, then about every 30 to 40 minutes. The launcher starts `pspi-autoupdate@enable.service` or `pspi-autoupdate@disable.service` to switch it, as for SSH. Both first stop a running background download, and the next one resumes at the last complete layer.
* The polkit rule `50-pspi-update.rules` lets user `pspi` start only `pspi-update@now.service` and the two `pspi-autoupdate@` units.
* Fedora's `bootc-fetch-apply-updates.timer` stays masked, because it reboots at once.

Auto Update is off by default. To ship it on, add `pspi-update.timer` to `systemctl enable` in `image/Containerfile`.

A background run ends at once, without a request to the registry, in these cases:

* The last check was less than 20 hours ago, or less than 2 hours ago if it failed. The time of the next check is in `/var/lib/pspi-update/next`. A search in the launcher sets it too.
* NetworkManager is not connected, or marks the network as metered, such as a phone hotspot.
* The battery is below 30% and not charging.
* A game is running, which means the launcher has a child in its own process group. A game started during a download does not stop it. The service runs with idle CPU and IO priority.

If the user went back to an older version, a background run does not stage the same newer version again. It waits for a different one. Search for Updates stages it anyway.

Both paths take a lock in `/run/pspi-update`. A search that finds a background download waits for it, shows its progress and uses its result.

The script writes its state to `/run/pspi-update/status`, which the launcher reads:

| State | Meaning |
|---|---|
| `checking` | Asking the registry |
| `downloading` | With `percent` and the download `size` in MB, from bootc's `--progress-fd` |
| `installing` | Importing and staging |
| `ready` | An update is staged, its version is in `staged` |
| `current` | No newer image |
| `held` | A newer image exists, but the user went back from it |
| `offline` | NetworkManager is not connected |
| `failed` | With a short `reason`. The full message is in `journalctl -u 'pspi-update@*'`. |

A failed check while an update is staged still reports `ready`. The file is gone after a reboot. A run that is killed removes it.

## Date and time

Settings > Date and Time goes through `systemd-timedated`. The polkit rule `40-pspi-datetime.rules` lets user `pspi` use `set-time`, `set-timezone` and `set-ntp` from `org.freedesktop.timedate1`. It leaves out `set-local-rtc`, so the RTC stays in UTC.

* Network time is `chronyd.service`, on by default. Turning it off disables and stops the unit, and the choice survives reboots and updates in `/etc`.
* The timezone is the `/etc/localtime` link. The image ships none, so the clock is in UTC until a timezone is picked. The picked zone also sets the Wi-Fi country on Automatic, by the city behind the row, such as Germany for `+1:00 CET`. Settings > Network > Country overrides it.
* Setting the time by hand also writes it to the RTC, which timedated does itself. With network time on, `rtcsync` in `chrony.conf` lets the kernel copy the synced time to the RTC about every 11 minutes.
* At boot the kernel sets the clock from the PCF8563, whose driver and I2C bus are built in (`CONFIG_RTC_HCTOSYS`). So the time is right without a network. If the RTC lost power, its driver refuses the stored time and logs `low voltage detected`. The clock then starts at a build date that systemd sets, until the network or the user sets it.

## Volume keys

The volume and mute keys from the PSPi gamepad daemon are labwc keybindings, so they work in the launcher and in games. They run `/usr/libexec/pspi/volume`, which sets the PipeWire volume with `wpctl` and shows the level on the volume OSD. PipeWire starts with the user session, so the first key press already finds a sink. Drop-ins set `ConditionUser=pspi` on PipeWire and WirePlumber, so an SSH login as another user does not start a second audio stack that competes for the sound card. Settings > Sound in the launcher runs the same script.

## Headphones

The ATmega reports the headphone jack in status bit 3 of byte 4 in `/dev/shm/my_shm`, which reads 0 while headphones are in. The board wires only one PWM audio pin, GPIO 45, to both the speaker amplifier and the jack, so the jack is mono. `snd_bcm2835.mono_mix` stays on for both outputs, or the other channel would be lost. This was checked on hardware with a tone in each channel (2026-12-15).

`image/patches/gamepad-headphones.patch` makes the gamepad daemon write `output` to the OSD FIFO on each plug or pull after its first poll. The OSD then runs `/usr/libexec/pspi/volume output`. The script keeps one level per output in `~/.local/state/pspi/volume-speaker` and `volume-phones`, and reads the status byte to tell which output is live. On a switch it saves the level of the output that was left and restores the saved level of the new one. The first plug keeps the current level. Mute is shared by both outputs. The OSD then shows the level with a headphones icon, and every volume change while headphones are in shows that icon too.

## Volume and brightness OSD

`pspi-osd` shows the volume and the display brightness over any window, games included. It is a small Rust Wayland client in `osd/`, drawn on the overlay layer with wlr-layer-shell. It shows a translucent dark pill with a speaker icon, a level bar and the percentage in Inter. The icon shows one wave below 50%, two from 50%, none at 0% and a cross when muted. For brightness it shows a sun, a bar of 8 steps and the level as `N/8`. The bar takes the launcher's theme color, read from the same `config.toml` and `settings.toml` on every change. The OSD fades in, stays 1.2 s after the last change and fades out.

The OSD never takes input. It asks for no keyboard focus and has an empty input region, so key presses and touches reach the window below. While hidden it has no surface at all.

labwc's `autostart` creates the FIFO `$XDG_RUNTIME_DIR/pspi-osd` and starts `pspi-osd` with the FIFO open on its standard input. The volume script writes one line per change: the level, then `muted` when muted and `phones` when headphones are in, such as `40 muted phones`. It writes only when the FIFO exists, and opens it for reading and writing. So it never blocks, even when the OSD is not running.

The display button is handled by the ATmega, which steps the backlight through 8 levels and reports the level to the gamepad daemon. `image/patches/gamepad-osd.patch` makes the daemon write `bright N` to `/run/user/1000/pspi-osd` when the level changes. The daemon runs as root, so it opens the FIFO with `O_NOFOLLOW` and writes only if it is a FIFO. It opens it nonblocking, so it skips the write when nothing reads the FIFO.

Auto dim changes the reported level too, so the daemon stays silent while the screen is dimmed and for 2 s after it wakes. It is also silent for 2 s after it starts, while it restores the saved level. Only changes made while the screen is awake reach the OSD.

`make test T=osd` runs the real autostart and volume script in a headless labwc against a fake `wpctl`. It saves screenshots at several levels, muted, at brightness 1, 4 and 8 and with a theme override in `out/osd`. It also checks that the OSD fades out and that the volume script returns when nothing reads the FIFO.

## Display

Only the gamepad daemon talks to the ATmega. `image/patches/gamepad-display.patch` gives it a control FIFO, `/run/pspi-gamepad/control`, that user `pspi` can write to and nobody else. The daemon makes it in a directory only root can write to, reads at most 63 bytes per poll and ignores any line that is not one of these:

| Line | Effect |
|---|---|
| `bright N` | Sets the backlight level, 1 to 8 |
| `dim N` | Dims after N seconds without input, 0 to 3600, 0 never dims |
| `off` | Turns the screen off |
| `wake` | Turns it back on |

The daemon saves the awake level in `/var/lib/pspi-gamepad/brightness` whenever it changes, from the launcher or the display button, and the dim time in `/var/lib/pspi-gamepad/dim`. It applies both on start, and the saved dim time replaces `--dim 300`. The ATmega saves only display button presses itself, so without this a level set in the launcher would be lost when the power is cut.

Settings > Display writes these lines. A brightness change shows on the OSD, as a display button press does. Dimming, Screen Off and waking stay silent.

### Screen Off

The CM4 and CM5 cannot suspend to RAM, so the power popup has Screen Off instead of a sleep mode. The ATmega takes levels 1 to 8 only, and level 1 is still lit, at step 1 of the 31 steps of the backlight driver. No command turns the backlight fully off. Only the Hold switch does: the ATmega then cuts the backlight and the sound and stops reading the buttons.

So Screen Off sets level 1, and the launcher draws a black screen and stops rendering. Turning the output off through the compositor was ruled out. The panel turns white when it gets no signal, which at level 1 is brighter than a black picture.

While the screen is off the daemon releases every button and the stick towards Linux, and `/run/pspi-gamepad/off` exists. Any button, volume and Home included, or the display button, wakes the screen at the old level. The stick does not, since it can drift. The daemon drops that press until every button is released, so neither the launcher nor labwc sees it. An input from another controller or a keyboard reaches the launcher, which swallows it and sends `wake`.

Screen Off is only in the launcher, and the launcher waits while a game runs, so no game is running when the screen goes off. Auto dim does apply in games. It never pauses them, and the press that ends the dim still reaches the game.

`make test T=gamepad` builds the daemon with every patch and runs it against a fake ATmega and uinput in `test/gamepad/shim.c`. It checks the FIFO, bad input, dimming, Screen Off, waking, lost I2C writes and what is restored after a crash, a stop and a power cut.

## Hardware daemons

`pspi-gamepad.service` runs the upstream gamepad daemon with `--dim 300` for the buttons, sticks and backlight. See [Display](#display) for how it keeps the brightness. The ATmega keeps the dimmed level across Pi reboots, so the daemon also restores the awake level on SIGTERM. `pspi-battery.service` runs the upstream battery monitor. Both are built from the pinned upstream sources when the image is built. `i2c-dev` and `pspi_battery` load at boot.

## Crash reports

When a core service or program crashes, a report goes to `logs/` on the data partition, where USB storage mode can read it. The newest 10 are kept. A report is named after the time and what crashed, such as `crash-20261223-184500-NetworkManager.service.txt`. It holds:

* what crashed, how it ended, how often since this boot, the image and kernel version and the time
* the stack trace, when the program dumped core
* the last 150 lines of its unit, the last 150 of the system journal and the last 50 kernel messages

### What is covered

* Every program that dies from a crash signal, such as a segfault or an abort: the launcher, the emulators, `pspi-osd`, labwc and any system service. The kernel hands these to `systemd-coredump`, which logs a stack trace. A drop-in on `systemd-coredump@.service` then starts the report.
* Every failure of a critical unit, such as an error exit, a kill, a timeout or running out of memory. These units have `OnFailure=crash-report@%n.service`: all `pspi-*` services, the data partition mount and its check, NetworkManager, wpa_supplicant, Bluetooth, D-Bus, polkit, the user manager, PipeWire, WirePlumber, and systemd's journal, login, udev and resolver services. systemd 262 also triggers `OnFailure=` before each automatic restart. The list for the stock units is in `image/Containerfile`.
* A session that ends by itself. labwc exits with success when the launcher dies, so an `ExecStopPost=` in `pspi-session.service` turns that into a failure unless systemd was asked to stop it. A launcher panic is reported this way, with its message.

These write no report: a stop, a restart, a shutdown, an update, quitting a game, and an emulator that exits with an error. A oneshot that fails is reported, because a failed storage setup or USB switch leaves the user stuck. A failed update check is not a crash. The update script reports it to the launcher and exits with success, so only a broken or killed update run gets a report. A panic in `pspi-osd` ends it without a signal and is only in the journal.

A crash that ends the session with it gives one report, for the program that dumped core.

### How it works

1. `/usr/libexec/pspi/crash-report` runs as user `pspi` in `crash-report@.service`, with idle CPU and IO priority. The failed unit restarts without waiting for it. It waits 5 s, so the report also shows the restart, then writes to `/var/lib/pspi-crash` on the root partition. User `pspi` is in the group `systemd-journal` to read the journal.
2. `crash-save.path` sees the file and starts `crash-save.service`, which moves it to `logs/`.

Both `crash-save` units have `Requisite=` on the data partition mount. They only run while the partition is mounted, never mount it, and systemd stops them before it unmounts the partition. So while a computer has the partition, or when the mount failed, reports wait in `/var/lib/pspi-crash`. The next mount starts `crash-save.path` again. If the partition is full or read only, it gives up after 20 tries in 10 s until the next mount.

The same crash of the same image version is reported once in 24 hours, so a crash loop does not push out older reports or wear out the card. The time of each one is in `/var/lib/pspi-crash/seen`. Core dumps are not kept. They are unpacked in a tmpfs of up to 256 MB and deleted after the stack trace is made, so a larger dump may have none. `coredump.conf.d/50-pspi.conf` and the drop-in on `systemd-coredump@.service` set this.

The two units are not named `pspi-*`, so a failure in them does not start another report.

A crash less than 5 s before a shutdown gets no report. Kernel panics and hard resets get none either. The journal is persistent, so `journalctl -b -1` shows what was logged before them.

### Private data

Read a report before you share it. It can contain Wi-Fi network names, MAC and IP addresses, Bluetooth device names, the time zone, user names and the file names of games.

It contains no Wi-Fi or SSH passwords. NetworkManager logs `<hidden>` in place of a Wi-Fi password. The report leaves out lines from `sudo`, `su`, `sshd` and the kernel audit log, which can contain typed commands. It also cuts any line after the words `psk`, `password`, `passphrase` or `passwd`. Core dumps, which can hold passwords in memory, are never copied to it.

### Tests

`make test T=crash` boots systemd in a container with these units and stand-in daemons. It checks each case above except the real core dumps, and leaves a sample in `out/crash/report.txt`. `make -C test vm-test` kills the real services in the VM, during USB storage mode, with SELinux enforcing, and before a reboot.

## SELinux

SELinux enforces, as in stock Fedora. The launcher session and the user services run as `unconfined_t` and the PSPi services, crash reports included, as `unconfined_service_t`, so only the stock system daemons are confined. `/usr/share/selinux/packages/pspi.cil` adds the two rules they still need on this board, and the image build installs it with `semodule`:

* `bootupd` runs `lsblk` at every boot, and the SD card is `removable_device_t`, which its policy cannot stat.
* systemd stats the kernel's uevent socket early in some boots.

A card that was set to permissive by hand keeps its own `/etc/selinux/config` across updates, since bootc merges `/etc`. Set `SELINUX=enforcing` there and reboot. To look for denials, run `journalctl -b -g 'avc:  denied'`.
