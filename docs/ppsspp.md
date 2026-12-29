# PPSSPP

PPSSPP is the emulator for PSP games. This page covers how it is built, the defaults it ships with and how the launcher starts it. The image ships PPSSPP 2.0.2. The launcher lists games from `roms/psp/` under Systems > PSP and starts them.

## Packaging

PPSSPP is cross compiled from a pinned upstream release tarball. The other routes were weighed on 2026-12-14.

| Route | Version | Build time | Size in the image | Verdict |
|---|---|---|---|---|
| Release tarball, cross compiled | 2.0.2 | About 1 minute on a 32 core x86_64 host, no QEMU | 41 MB, plus `SDL3_ttf` | Chosen |
| RPM Fusion `ppsspp-sdl` | 1.20.4 | None | 108 MB download, 760 MB installed | `ppsspp-libs` ships 700 MB of static `.a` files. A third party repo in the image. |
| Flathub `org.ppsspp.PPSSPP` | 2.0 | None | A Freedesktop runtime and GL extension, several hundred MB by estimate | Updates outside bootc. Mesa from the runtime instead of the image. Needs `/var/mnt/data` exposed to the sandbox. |
| Upstream aarch64 AppImage | 2.0 | None | 61 MB | Bundles its own libraries and needs FUSE or extraction. |

The chosen route keeps PPSSPP inside the image, so it updates with `bootc upgrade` like the rest of the OS. It links Fedora's SDL3, Mesa and PipeWire, so fixes to v3d arrive with Fedora updates. PPSSPP is GPLv2+. The pinned tarball is the corresponding source and stays on GitHub with the release.

## Build

```sh
make ppsspp        # out/ppsspp/usr/bin/PPSSPPSDL and out/ppsspp/usr/share/ppsspp
make -C test ppsspp   # out/ppsspp-test: version, libraries, screenshot, audio stream, saved ppsspp.ini
make -C test ppsspp GAME=/path/to/game.iso
```

`PPSSPP_VERSION` and `PPSSPP_SHA256` in `emulators/ppsspp/Containerfile` pin the release tarball. That file installs an aarch64 Fedora sysroot with `dnf --forcearch=aarch64 --installroot`, then builds with clang and lld for `aarch64-redhat-linux`. On an arm64 host the same file builds natively. The build uses these options:

| Option | Why |
|---|---|
| `USING_GLES2=ON` | SDL asks for an OpenGL ES 3.2, 3.1, 3.0 or 2.0 context. v3d has GLES 3.1 and only desktop GL 2.1. |
| `PPSSPP_NO_X11=ON`, `USING_X11_VULKAN=OFF`, X11 not searched | Wayland only. The session has no Xwayland. |
| `USE_DISCORD=OFF`, `HEADLESS=OFF` | Not needed on the device. |

FFmpeg, zstd, libchdr and the other bundled libraries come from the tarball. The binary needs `SDL3`, `SDL3_ttf`, `fontconfig`, `fribidi`, `libpng`, `zlib`, EGL and GLES at run time. The image already has all of them except `SDL3_ttf`.

`make -C test ppsspp` runs the binary in an arm64 Fedora container under QEMU. It starts PipeWire with a null sink and a headless labwc at 800x480, then runs PPSSPP through its wrapper. It saves a screenshot and checks that PipeWire shows a PPSSPP stream. Finally it stops PPSSPP and checks that the saved `ppsspp.ini` kept the defaults. Mesa renders with llvmpipe there, so it says nothing about speed on v3d. The container gets a 512 MB `/dev/shm`, because Mesa's software buffers overflow the 64 MB default.

## Files on the device

`/usr/libexec/pspi/ppsspp` starts PPSSPP. It exits at once when the data partition is not mounted. Otherwise it copies the defaults into place if they are missing, then runs:

```sh
PPSSPPSDL --fullscreen --pause-menu-exit --memstick=/var/mnt/data/saves/ppsspp <game>
```

The memory stick folder holds everything PPSSPP writes:

| Path under `saves/ppsspp/PSP/` | Contents |
|---|---|
| `SAVEDATA/` | Game saves |
| `PPSSPP_STATE/` | Save states |
| `SYSTEM/ppsspp.ini` | Settings |
| `SYSTEM/controls.ini` | Button mapping |
| `SYSTEM/CACHE/` | Shader cache |

All of it is on the exFAT data partition, so it survives image updates and can be copied over USB storage mode.

## Defaults

The image ships `/usr/share/pspi/ppsspp/ppsspp.ini` and `controls.ini` read only. PPSSPP rewrites the whole `ppsspp.ini` with every setting when it saves. A sparse override file on top of image defaults is not possible. So the wrapper copies the image defaults once, and from then on the user's file wins. A user who wants the image defaults back deletes `ppsspp.ini` from `saves/ppsspp/PSP/SYSTEM/`.

| Setting | Value | Why |
|---|---|---|
| `GraphicsBackend` | `0 (OPENGL)` | GLES 3.1 on v3d. The image also has `mesa-vulkan-drivers`, so v3dv can be compared in PPSSPP's settings. |
| `InternalResolution` | `1` | 480x272. Auto picks 2x for an 800 pixel wide window, which costs fill rate the CM4 lacks. |
| `FrameSkip`, `AutoFrameSkip` | `0`, `False` | Frame skipping judders. Slow games can turn it on in their own game settings. |
| `AnisotropyLevel` | `0` | Off. The default 4x costs texture bandwidth on v3d. |
| `VerticalSync` | `True` | No tearing on the LCD. |
| `FirstRun`, `CheckForNewVersion`, `DiscordRichPresence` | `False` | No first run screens or network checks. Updates come with the image. |

Settings left at PPSSPP's defaults:

* Audio goes through SDL3, which uses PipeWire. The image needs no ALSA or PulseAudio setting.
* The window is fullscreen through `--fullscreen`, and the picture fits the width at 800x453 with thin bars.
* The CPU core is the ARM64 JIT.
* SDL picks Wayland, which PPSSPP 2.0 prefers.

## Controls

The gamepad daemon creates a uinput device named `PS3 Controller` with the USB id `054c:0268`. SDL3 knows that id, so it arrives as a standard gamepad. PPSSPP 2.0's built in pad mapping binds L and R to buttons 7 and 8. SDL reports the shoulder buttons as 6 and 5. So the image ships a full `controls.ini`. Device `10` is the first pad and device `1` is the keyboard, kept for the development VM.

| PSPi control | SDL gamepad | PPSSPP action |
|---|---|---|
| D-pad | D-pad | Up, Down, Left, Right |
| Cross, Circle, Square, Triangle | South, East, West, North | Cross, Circle, Square, Triangle |
| L, R | Left and right shoulder | L, R |
| Start, Select | Start, Back | Start, Select |
| Left stick | Left X and Y axes | Analog stick |
| Home | Guide | Pause menu |

The mapping comes from the PPSSPP and gamepad daemon sources. The container test has no uinput device, so check it on a PSPi after a change.

## Launcher integration

The [launcher README](../launcher/README.md#games) documents the config keys. `make test T=games` covers the list and the launch.

### Listing games

The PSP entry in `config.toml`:

```toml
  [[categories.items]]
  name = "PSP"
  info = "PPSSPP"
  icon = "handheld"
  games = "psp"
  extensions = ["iso", "cso", "chd", "pbp"]
  command = "/usr/libexec/pspi/ppsspp"
```

* When the item opens, the launcher reads `/var/mnt/data/roms/psp`. The list is read again each time it opens, like the backgrounds list.
* Files whose extension matches, in any case, become items named after the file without its extension.
* A folder holding `EBOOT.PBP` becomes an item named after the folder, for games installed as `PSP/GAME/<name>/EBOOT.PBP`.
* Items are sorted by name, ignoring case. With an empty or missing folder, the PSP system is greyed out with the subtext No games found and does not open.
* `data-setup` creates `roms/psp/` on new cards. On older cards, create it over USB storage mode.

### Starting a game

The launcher hides its window, runs `sh -c '<command> "$1"' sh <path>` and waits for it to exit. The game path is an argument, never part of the command, so names with spaces or quotes are safe.

### Getting back to the launcher

* Home opens PPSSPP's pause menu. It has save and load state, settings and Exit.
* With `--pause-menu-exit`, Exit quits PPSSPP instead of opening PPSSPP's own game browser. The launcher then shows its window again.
* PPSSPP also quits when the game ends, and the launcher comes back the same way.
* PPSSPP asks before exiting when the game has run for more than 5 minutes without a save, which is its default.
* A crash ends the command too, so the launcher returns. PPSSPP's output is in the session journal, so crash reports include it.

A direct exit combo is possible later. PPSSPP has an Exit App action that a button combo such as Home and Start could trigger. It asks the same unsaved progress question.

### While the game runs

* The launcher calls `window.hide()` when the item has a game path, so not for the browser, and labwc unmaps its window, so PPSSPP has focus and the screen to itself.
* The launcher's main loop blocks on the command, so it renders nothing and uses no GPU. Only its battery and Wi-Fi threads keep polling, once every few seconds.
* Controller events queue up while it waits. On return the launcher drains them and resets held keys and its frame timer, so nothing fires twice.
* Volume keys keep working in the game, because they are labwc keybindings.
* USB storage mode cannot start while a game runs, because its screen is in the launcher. The wrapper also refuses to start when the data partition is not mounted.

## On hardware

Checked on a CM4 on 2026-12-24 with PPSSPP 2.0.2: a game starts, and Exit in the pause menu returns to the launcher.
