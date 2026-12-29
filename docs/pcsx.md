# PCSX-ReARMed

The image ships the PCSX-ReARMed r26 standalone frontend for PlayStation games. It has an ARM64 dynarec and a NEON GPU, and runs without a Sony BIOS through its built-in HLE BIOS. The image uses standalone emulators and no RetroArch.

## Build

`make pcsx` cross compiles it for aarch64 into `out/pcsx`. `PCSX_VERSION` and `PCSX_COMMIT` in its Containerfile pin the tag, and the build fails if the tag moved. The dependencies are git submodules, so the build clones with `--recurse-submodules` instead of using a tarball.

* It uses the project's own `configure` with `--platform=generic`, which is the SDL 1.2 frontend. Fedora's SDL 1.2 is `sdl12-compat`, so it runs on SDL 3 and Wayland. The image installs `sdl12-compat` for it.
* `CC` is clang with `--target=aarch64-redhat-linux --sysroot=/sysroot`. Fedora's `sdl-config` ignores `--prefix`, so a wrapper runs `pkg-config sdl` with the sysroot set instead.
* The sysroot needs `gcc-c++` for the optional GPU plugins. The image ships only the `pcsx` binary, with the built-in NEON GPU.
* `emulators/pcsx/menu-dpad.patch` adds the PSPi D-pad buttons (SDL joystick b13 to b16) to the menu key map. Without it the menu moves only with the analog stick.
* The build also makes `libSDL-1.2.so.0` from the `sdl12-compat` commit in `SDL12_COMMIT`. Fedora's 1.2.76 keeps the old, smaller texture when the resolution changes and writes past its end, which crashed PCSX at start or on Exit. Upstream fixed it on 2026-12-15. The copy goes in `/usr/lib64/pspi`, and only the PCSX wrapper loads it. Drop it once Fedora ships the fix.

## Running

The launcher lists games in `roms/psx/` under Systems > PS1, by the extensions `cue`, `chd`, `pbp`, `m3u`, `iso` and `img`. It runs `/usr/libexec/pspi/pcsx <file>`, which runs `pcsx -cdfile`.

* The wrapper keeps the config in `~/.pcsx/pcsx.cfg`, copied once from `/usr/share/pspi/pcsx/pcsx.cfg`. It links `~/.pcsx/memcards` and `~/.pcsx/sstates` to `saves/pcsx/` on the data partition, and `~/.pcsx/bios` to `bios/`.
* A real BIOS in `bios/` gives better compatibility than HLE. Pick it in the menu under Options, BIOS/Plugins.
* The defaults turn on fullscreen and bind the pad by name, `sdl:PS3 Controller`, which is how SDL names the PSPi gamepad daemon's pad. Home opens the menu, which has Exit. Cross confirms and Circle goes back in the menu.
