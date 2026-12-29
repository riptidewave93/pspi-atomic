# Launcher

The launcher of PSPi Atomic, for games, music, videos and settings. It shows a row of categories with a vertical list of items under the selected one, over an animated colour gradient or a picture, with a choice of procedural wave styles. Rust, SDL2, OpenGL ES 2.0.

## Build

Builds run in a Fedora 45 container from `Dockerfile`, with docker or podman. The Makefile uses docker when both exist, override with `CONTAINER_ENGINE`. Containers run as the invoking user, so outputs are not owned by root. The cargo registry is kept in `.cargo/` and build output in `target/container/`, so rebuilds are incremental.

```sh
make build   # target/container/release/pspi-launcher
make shot    # renders shots/*.png headless
make run     # Linux only: opens the launcher on the host's Wayland or X11 display
make run ARGS="--month 7 --fullscreen"
make clean
```

`make shot` needs no display. SDL uses its offscreen video driver and Mesa renders on the CPU with llvmpipe, so it works the same on Linux, macOS and Windows hosts.

`make run` passes the Wayland socket, the X11 socket and `/dev/dri` into the container. It does not work on macOS or Windows. There, use `make shot`, or install Rust and SDL2 natively and run `cargo run --release`, since both are cross platform.

On Fedora 45 `SDL2-devel` resolves to `sdl2-compat-devel`, which runs on SDL3.

## Font

The binary embeds `assets/fonts/NotoSans-Regular.ttf`, so it needs no system fonts. Text uses ASCII and Latin-1, other characters draw as `?`. It is the unhinted TTF from Noto Sans v2.015, https://github.com/notofonts/latin-greek-cyrillic/releases/tag/NotoSans-v2.015, under the SIL Open Font License 1.1 in `assets/fonts/OFL.txt`.

## Flags

| Flag | Effect |
|---|---|
| `--config <file>` | Config file. It replaces the default completely. Without it the launcher reads `/usr/share/pspi-launcher/config.toml`, then `config.toml` in the current directory. |
| `--fullscreen` | Fullscreen at desktop resolution. |
| `--month <1-12>` | Use that month's theme colour. |
| `--frames <n>` | Render n frames at a fixed 60 Hz time step, paced to 60 frames per second, then exit. |
| `--screenshot <file.png>` | With `--frames`, write the last frame to a PNG. A `%` in the name writes every frame, with the frame number in its place. |
| `--intro` | Play the intro with `--frames` too, which skips it otherwise. |
| `--keys <string>` | Feed one input every 10 frames: `l` `r` `u` `d` move, `a` confirm, `b` back. Any other character, such as `.`, waits. |

Example: `--frames 60 --keys rd --month 7 --screenshot systems.png`

## Controls

| Action | Keyboard | Controller |
|---|---|---|
| Move | Arrow keys | D-pad or left stick |
| Confirm | Enter | A (cross on a PS3 layout) |
| Back | Escape or Backspace | B (circle on a PS3 layout) |
| Power popup | Home | Home, held |

Left also goes back inside a submenu, and Right opens one.

The power popup lists the `[[power]]` items of `config.toml`, which take the same keys as menu items. `src/power.rs` draws them side by side in the style of the volume OSD.

A touch screen works too. A swipe moves like the D-pad, a tap on a row or a category opens it, and a tap above the list goes back inside a submenu. In dialogs, such as the keyboard, only swipes work and the buttons confirm.

## Config format

```toml
font = "/path/to/font.ttf"

[theme]
color = "#1679b0"
palette = ["#2f5d9e", "#8a3a6e", "#3f7f4a", "#c0607e", "#1f8a80", "#c8902a",
           "#1679b0", "#d0603e", "#7f8a2e", "#b4521e", "#5a4c94", "#a3243a"]
image = "dunes.png"
waves = "Silk"

[[categories]]
name = "Systems"
icon = "pad"

  [[categories.items]]
  name = "Handheld"
  info = "mGBA"
  icon = "handheld"

    [[categories.items.items]]
    name = "Lantern Run"
    icon = "cart"
    command = "mgba-qt /roms/gba/lantern-run.gba"
```

* `font` is optional and replaces the built in Noto Sans with a TTF or OTF file.
* `start` names the category the launcher opens on, else the first one.
* `theme.color` is the default background colour. Without it the colour follows the month, from `theme.palette` or the built in palette of 12. A colour picked in the launcher overrides it.
* `theme.image` is the default background picture: a file name in the backgrounds folder, or an absolute path. Empty or missing means none.
* `theme.waves` is the default wave style: `Off`, `Silk`, `Wisp`, `Dune`, `Ribbon`, `Veil`, `Neon` or `Dust`. Without it, or with an unknown name, `Silk`.
* Each category and item has `name`, and optional `info` (a second line under the selected item) and `icon`.
* An item with `setting = "color"` becomes the Theme menu, see Theme below.
* A category with `folder = "videos"` lists that folder of the data partition with its subfolders, for the files in `extensions`, and runs `command` with the file.
* Items with `setting = "playing"`, `"artists"`, `"albums"`, `"songs"`, `"folders"` and `"search"` open the music player. See [Music and Videos](../docs/media.md).
* An item with `setting = "cancel"` goes back, and `setting = "reset"` starts its command only on Cross, not on Right.
* An item with `setting = "wifi"` becomes the Wi-Fi menu, see Wi-Fi below.
* An item with `setting = "bluetooth"` becomes the Bluetooth menu, see Bluetooth below.
* An item with `setting = "sound"` becomes the Sound menu, and one with `setting = "about"` the About page, see Sound and About below.
* An item with `setting = "usb"` becomes the USB menu, see USB below.
* An item with `setting = "system"` reads the SSH server state when it opens, and an item under it with `setting = "ssh"` shows and toggles it. Items under it with `setting = "autoupdate"` and `setting = "update"` switch background updates and search for one, see System below.
* An item with `setting = "datetime"` becomes the Date and Time menu, see Date and Time below.
* An item with `setting = "display"` becomes the Display menu, and one with `setting = "screenoff"` turns the screen off, see Display below.
* An item with `items` opens a submenu. An item with `command` runs it with `sh -c`. With `home_quits = true` the launcher shows "Opening" and the name until the program's window takes the focus. Without it the picture stands still. Either way it takes no input until the command exits.
* An item with `games` becomes a games list, see Games below.
* Icons: `gear` `pad` `clock` `power` `disc` `cart` `screen` `sound` `wifi` `bluetooth` `headphones` `signal1` `signal2` `signal3` `wifioff` `close` `globe` `info` `folder` `moon` `restart` `battery` `handheld` `palette` `swatch` `picture` `wave` `plug` `note` `film` `play` `pause` `cross` `circle` `square` `triangle`. Unknown names fall back to `folder`.

## Games

An item with `games` lists the games in `/var/mnt/data/roms/<games>`. The launcher creates that folder when `roms/` exists. `PSPI_ROOT` prefixes the folder, as for Wi-Fi below.

```toml
  [[categories.items]]
  name = "PSP"
  info = "PPSSPP"
  icon = "handheld"
  games = "psp"
  extensions = ["iso", "cso", "chd", "pbp"]
  command = "/usr/libexec/pspi/ppsspp"
```

* Each file whose extension, in lower case, is in `extensions` becomes a game named after the file without its extension. The file name shows under it.
* When `extensions` has `pbp`, each folder holding `EBOOT.PBP` also becomes a game, named after the folder.
* Games are sorted by name, ignoring case. The launcher rescans every system folder at start and on each category switch. A system with no games is greyed out with the subtext No games found, and A does nothing on it.
* With `home_quits = true`, Home sends SIGTERM to the running game's process group, for emulators with no menu of their own. The launcher sets `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS`, so it still sees the gamepad behind the game.
* A runs `command` with the game's path as `$1`, through `sh -c '<command> "$1"' sh <path>`, so any file name is safe. The launcher shows "Opening" and the name until the game's window takes the focus, then stops drawing until the command exits.

`make test T=games` in the repo root renders the list from fake files, and the greyed system with no games, into `out/games/`. It checks the path each game launches with.

## Settings

Choices made in the launcher are saved to `$XDG_CONFIG_HOME/pspi-launcher/settings.toml`, by default `~/.config/pspi-launcher/settings.toml`. The launcher owns this file and rewrites it on every change. `config.toml` stays read only.

```toml
color = "#3f7f4a"
image = "dunes.png"
waves = "Ribbon"
clock_12h = true
date_numeric = true
date_order = "mdy"
date_year = true
bluetooth = true
```

* `color` is the picked background colour. An empty string means follow the month.
* `image` is the picked background picture, as in `theme.image`. An empty string means none.
* `waves` is the picked wave style.
* `clock_12h` shows the clock as `3:05 PM` instead of `15:05`.
* `date_numeric` shows the month as a number, `date_order` is `dmy`, `mdy` or `ymd`, and `date_year` adds the year. Without them the date reads `Wed 23 Dec`.
* `bluetooth` is whether the launcher turns the Bluetooth radio on when it starts. Missing means off.

A missing theme field falls back to the `[theme]` default, so an older file with only `color` still loads.

## Theme

The Theme menu has three entries. In each list, moving previews the choice, A keeps it, B cancels.

* Color: Monthly, one swatch per palette colour, and Custom. Custom opens a picker with red, green and blue bars over the live background. Up and down pick the channel, left and right change it by 5, holding repeats. The Hex row opens the keyboard on its hex layout for a six digit code. Done applies a valid code to the bars, A on a bar keeps the colour, B cancels.
* Image: None plus every `.png`, `.jpg` and `.jpeg` in `/var/mnt/data/backgrounds`, the `backgrounds` folder on the data partition. The list is read again each time it opens. The picture is decoded on a thread, scaled to cover 800x480 and drawn behind the waves. A file that cannot be decoded falls back to the colour and logs `cannot load background`. `PSPI_ROOT` prefixes the folder, as for Wi-Fi below.
* Waves: every style tints from the background colour and draws over a picture too. All styles are one fragment shader in `src/gfx.rs` with a `style` uniform, and Off skips the wave work.
  * Off: the gradient or picture alone.
  * Silk: a sheet edged with bright lines.
  * Wisp: thin white wisps drifting across the lower third, over a gradient that lightens toward the top.
  * Dune: one broad, solid wave across the lower half, with a lighter edge.
  * Ribbon: a bundle of fine strands that twists, with twinkling sparkles.
  * Veil: wide, translucent, overlapping bands of light on a lifted background.
  * Neon: a few bright glowing curves on a darkened background.
  * Dust: dust drifting over the plain gradient, with motes that briefly flare.

`make test T=theme` in the repo root renders the picker, hex entry, each image and style into `out/theme/` and checks `settings.toml`.

## Sound

`src/sound.rs` holds the Sound menu. While it is open the launcher runs `wpctl status` every half second on its own thread, so volume changes made with the hardware keys show up while the menu is open. It reads the sinks from the Audio section, the default one marked `*`, and the default sink's volume and mute state.

* Volume shows a bar and the level. Left and right run `/usr/libexec/pspi/volume down` and `up`, the same script the volume keys run: steps of 5%, at most 100%, and up also unmutes. The volume OSD shows each step.
* Mute toggles with A, through `volume mute`.
* With more than one sink, each is listed as an output, and A makes it the default with `wpctl set-default`.
* Without PipeWire or a sink the menu shows No sound output.

## About

The About page is read each time it opens:

* Launcher: the Cargo version, then the build time in UTC and the commit, such as `0.1.0+20261213.1405.1a2b3c4`. `build.rs` embeds them at compile time and reruns when `src` or `BUILD_COMMIT` changes. `make build` passes `BUILD_COMMIT` from `git rev-parse --short HEAD`, or `nogit` without git.
* OS: `IMAGE_VERSION` from `/usr/lib/os-release`, which `make image` sets to its build time in UTC and the commit. Then the Fedora `PRETTY_NAME` from the same file.
* Storage: free and total space on the data partition at `/var/mnt/data`, from `statvfs`. When that directory is not a mount point the page says Storage not mounted, rather than reporting the root filesystem underneath. System shows the same for `/sysroot`.

`PSPI_ROOT` prefixes these paths, as for Wi-Fi below. `make test T=sound` in the repo root renders both against a fake `wpctl`, the real volume script, a fake `os-release` and tmpfs mounts, into `out/sound/`, and checks the `wpctl` calls and volume state.

## USB

`src/usb.rs` holds Settings > USB Storage. A on it runs `systemctl start pspi-usb-storage.service` on its own thread, see [USB storage mode](../docs/storage.md#usb-storage-mode). Every second the launcher reads the gadget's `UDC` file under `/sys/kernel/config/usb_gadget/pspi`, so it also notices storage started before it was.

* While the gadget is bound, a card covers the dimmed menu, in the style of the volume OSD with the theme colour as accent. It shows Preparing the drive, Connect to a computer, Connected to a computer once the computer has configured the drive, Transferring files while the partition's `stat` counters move, then Drive ejected or Stopping USB storage. It takes every input, so nothing can be launched. A runs `systemctl stop pspi-usb-storage.service`.
* When the computer ejects the drive, the gadget's `lun.0/file` empties and the launcher stops sharing by itself.
* The card is quads plus quarters of the `round` icon for its corners. Its solid parts sample one texel in the middle of `round`, because the edge texels of any icon blend into the atlas padding and leave seams.
* After switching back the background picture is loaded again, since the computer may have changed it.
* A failed switch shows under USB Storage.

`PSPI_ROOT` prefixes these paths. `make test T=usb` in the repo root renders the menu and the storage screen against a fake `systemctl` that writes a fake gadget, into `out/usb/`, and checks the `systemctl` calls.

## Display

`src/display.rs` holds Settings > Display and Screen Off in the power popup. It writes one line per change to the gamepad daemon's FIFO, `/run/pspi-gamepad/control`. The open never blocks, so it needs no thread. The daemon keeps the settings, not `settings.toml`. See [Session](../docs/session.md#display).

* Brightness shows a bar and the level, 1 to 8. Left and right change it. The level comes from the status byte in `/dev/shm/my_shm`, read every frame while the menu is open, so the display button shows up too.
* Auto Dim is Off, 1, 2, 5 or 10 minutes, 5 by default. A keeps the choice.
* Screen Off draws a black screen and stops rendering for as long as `/run/pspi-gamepad/off` exists. A press that still reaches the launcher, such as from a keyboard, is swallowed and wakes the screen.
* Without the daemon the menu shows No display control.

`PSPI_ROOT` prefixes these paths. `make test T=display` in the repo root renders the menu and the black screen against a fake daemon into `out/display/`, and checks the lines it was sent.

## System

`src/system.rs` holds the SSH Server entry of Settings > System. The menu itself is in `config.toml`. Opening System runs `systemctl is-enabled sshd.service` on its own thread, and the entry shows On or Off from it. A runs `systemctl start pspi-sshd@disable.service` or `pspi-sshd@enable.service`, then reads the state again. A failed switch shows under the entry. See [Session](../docs/session.md#system-settings) for the units and the polkit rule. `make test T=system` in the repo root renders the menu against a fake `systemctl` into `out/system/` and checks the units it started.

### Updates

`src/update.rs` holds the other two entries. See [Session](../docs/session.md#updates) for the units and the update script.

* Auto Update shows and switches `pspi-update.timer` through `pspi-autoupdate@enable.service` and `pspi-autoupdate@disable.service`.
* A on Search for Updates runs `systemctl start pspi-update@now.service` on its own thread. Twice a second the launcher reads `/run/pspi-update/status`, so a background download shows too. The entry shows the state, the running version and a bar during a download.
* Once an update is staged, the entry opens a submenu with Later, Restart Now, the new version and the current one. It opens by itself when a search ends and the entry is still selected. Later is selected first.

`make test T=system` also runs the real update script, against a fake `bootc`.

## Date and Time

`src/datetime.rs` holds Settings > Date and Time and formats the clock and date in the top bar. It talks to `systemd-timedated` through `timedatectl --no-ask-password`, each call on its own thread. While the menu is open it runs `timedatectl show` every 3 seconds. See [Session](../docs/session.md#date-and-time) for the polkit rule and the RTC.

* Network Time turns NTP on and off with `set-ntp`. It shows whether the clock is in sync.
* Set Date and Time opens an editor, only while Network Time is off, since timedated refuses `set-time` while it is on. Until then the entry says so. Left and right pick a field, up and down change it, and holding repeats. The fields follow the chosen date order, and a 12 hour clock adds an AM and PM field. The day stays valid for the month and year. A runs `set-time` with the seconds at zero, B cancels. Years run from 2026 to 2099, the end of the PCF8563's range.
* Timezone is one list of standard offsets with their short names, such as `-6:00 CST`, from the `ZONES` table in `src/datetime.rs`. Each row is a real timezone, so daylight saving changes the clock on its own, while the label keeps the standard offset. Places without daylight saving have their own row. The list opens on the zone in use. A zone set over SSH that is not in the list shows by its full name. A runs `set-timezone` and returns to the menu.
* Clock switches between 24 and 12 hours. Date Format sets the month as a name or number, the order and the year. The top bar follows at once, and the choices go to `settings.toml`.

A failed call shows under its entry. The launcher calls `tzset` before each `localtime_r`, because glibc otherwise reads `/etc/localtime` only once, so a new timezone reaches the running clock.

`make test T=datetime` in the repo root runs the unit tests for every clock and date format and for every offset against tzdata, then renders the menu against a fake `timedatectl` and a fixed clock into `out/datetime/`. It checks the calls, leap days, the Network Time case, `settings.toml` and a timezone change in a running launcher.

## Intro

`src/intro.rs` continues from the boot splash. It loads `/usr/share/plymouth/themes/pspi/splash.png`, the image Plymouth shows, and draws it at the same place as the first frame, before the slower start work. The animation starts once the menu is ready to draw and the background picture is loaded, at most 2 s later.

It takes 1.6 s: the logo fades out, then the colour, the waves, and the icons and text fade in.

* A key press during the intro does its normal action, and the rest of the intro runs at 8 times the speed.
* The launcher writes `/run/pspi/launcher-up` after its first menu frame. While that file exists there is no intro, so a restart after a crash goes straight to the menu. Returning from a game does not restart the launcher.
* Without the splash image there is no intro.

`PSPI_ROOT` prefixes both paths. `make test T=intro` in the repo root renders it frame by frame. It checks that the intro starts on the splash, ends on the normal launcher and has no jump or stall, and that a key press and a restart behave as above. It writes a contact sheet to `out/intro/`.

## Top bar

The clock and date are on the left, Wi-Fi and battery on the right. Inside a menu, a second line shows the menu path on the left. In the Network and Bluetooth menus its right side shows the connection and any error.

## Battery

The status bar shows the first entry in `/sys/class/power_supply` whose `type` is `Battery`, read every 5 seconds: the fill follows `capacity`, a `+` shows while `status` is `Charging`, and the fill turns red at 15% or below. With no battery the icon is hidden. `PSPI_ROOT` prefixes the path, as for Wi-Fi below.

## Wi-Fi

The status bar shows a Wi-Fi icon next to the battery, read every second from kernel files only: the WLAN entries in `/sys/class/rfkill`, the `operstate` of the first interface with a `wireless` directory in `/sys/class/net`, and that interface's link quality in `/proc/net/wireless`, out of 70. A crossed icon means the switch is off, a faint icon means on but not connected, and one to three lit bars show the signal while connected. With no wireless interface and no WLAN rfkill entry the icon is hidden. `PSPI_ROOT` prefixes these paths, which the test uses to supply fake files.

`src/wifi.rs` holds the indicator and the Wi-Fi menu. The menu talks to NetworkManager through `nmcli` in terse mode. Every call runs on its own thread, so the menu never waits on it. While the menu is open the launcher reads the device, the scan list and the saved profiles every 3 seconds, and starts a fresh scan when the menu opens.

* The line under the path shows the state: connected network, signal and address, connecting, or off.
* The Wi-Fi switch soft blocks WLAN through rfkill. The launcher reads `/sys/class/rfkill`, and while any WLAN radio is blocked it shows "Wi-Fi is off" and offers no networks.
* Networks are listed connected first, then saved, then by signal. A network opens a submenu: Connect or Disconnect, then for saved networks IP address, Gateway, DNS, Band and Forget.
* Connect uses the saved profile, or asks for the password of a new secured network. A wrong password opens the keyboard again.
* IP address takes an address with an optional prefix, `/24` when none is given. Empty means DHCP. Gateway appears once the address is manual. DNS takes one or more servers separated by commas. Changes to the connected network are applied at once with `nmcli device reapply`.
* Band picks Auto (prefer 5 GHz), 5 GHz only or 2.4 GHz only, Auto by default. wpa_supplicant picks the stronger signal, which is usually 2.4 GHz, so Auto keeps two profiles: `<ssid>` on any band with autoconnect priority 0, and `<ssid> 5 GHz` with `802-11-wireless.band a` and priority 10, a clone with the same password. NetworkManager tries profiles by priority and only uses one whose band matches a BSS in the scan, so it joins on 5 GHz when the network has a 5 GHz access point in range, and on any band otherwise. Connect does the same, from the `FREQ` column of the scan. The single band choices keep only `<ssid>` with `band` set to `a` or `bg`, and apply the next time the network connects.
* Joining a new network adds the 5 GHz profile. So does opening a saved network that has only an any band profile, such as one saved before the band choice existed. When the network is connected and a 5 GHz access point is in range, the launcher then switches to the 5 GHz profile. IP address, Gateway and DNS change both profiles, and Forget deletes both.
* Hidden network asks for the name, then the password, empty for an open network.
* Country is the last row, held by `src/country.rs`. Automatic follows the time zone and the network, and the row shows the country in use from `iw reg get`. The countries come from `/usr/share/zoneinfo/iso3166.tab`, grouped by first letter, without those that `/usr/lib/firmware/regulatory.db` has no rules for. A on one starts `pspi-country@<code>.service`, see [Wi-Fi country](../docs/session.md#wi-fi-country).
* Enterprise (802.1X) networks are listed but cannot be joined from the launcher.

Passwords and names use the letters layout. IP address, Gateway and DNS open on the digits layout. The custom colour opens on the hex layout.

## Bluetooth

`src/bt.rs` holds Settings > Bluetooth. It talks to BlueZ over the system D-Bus with `zbus`, because `bluetoothctl` ignores pairing prompts when it runs without a terminal. Every call runs on its own thread. While the menu is open the launcher reads all BlueZ objects every 2 seconds.

* The first entry turns the radio on and off.
* Opening the menu searches for 30 seconds, and Search again starts another search. Leaving the menu or connecting stops it.
* The list shows connected devices first, then paired ones, then new ones by name. New devices show only when they have a name and are audio or input devices, or do not say what they are.
* A new device offers Pair, which pairs, trusts and connects it. A paired one offers Connect or Disconnect, and Forget.
* The launcher is the pairing agent. Most pads and headphones pair with no question. Otherwise it opens the keyboard for a PIN, shows a code to compare, or shows a code to type on the device.
* Errors show in red next to the state under the path. The full BlueZ error goes to the journal.

`make test T=bt` in the repo root runs the menu against `test/bluetooth/bluez.py`, a fake BlueZ on a private bus, into `out/bt/`. It checks the calls BlueZ got and the saved setting.

## Keyboard

`src/keyboard.rs` is the on-screen keyboard, shared by every text field. `Keyboard::new(title, text, secret, layout)` opens it with a prompt, a starting value, password masking with a Show key, and the layouts it may use, first one shown: `LETTERS` (letters, symbols, digits), `DIGITS` (digits, letters, symbols) or `HEX` (hex only). Each input goes to `key(c)`, which returns `Outcome::Typing`, `Done` or `Cancelled`. The typed text is in `text`. `draw` draws it over the menu.

Layouts are data in `LAYOUTS`: a name and rows of characters. The bottom row adds Shift, a key that switches to the next of the caller's layouts and Space when the caller gives more than one layout, then Delete, Show for passwords, Cancel and Done. A new layout is one more entry. Square deletes, Triangle types a space, L is Shift, R switches the layout, Start is Done and Circle cancels, as on the browser's keyboard. Shift changes one letter, and a second press turns on caps lock.

`config.toml` in this directory is an example with fake games. Its commands only `echo`.
