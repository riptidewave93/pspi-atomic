# mGBA

The image ships the mGBA 0.10.5 SDL frontend for Game Boy Advance games. It is a standalone emulator with no menu, so the launcher quits it when Home is pressed. The image uses standalone emulators and no RetroArch.

## Build

`make mgba` cross compiles it for aarch64 into `out/mgba`, the same way as PPSSPP: an aarch64 Fedora sysroot inside an x86_64 container, then clang and lld. `MGBA_VERSION` and `MGBA_SHA256` in its Containerfile pin the release tarball. `make image` runs it too.

* It builds the SDL frontend only, with GLES2 and a static libmgba. Qt, Lua, FFmpeg, the debuggers and Discord are off.
* CMake 4 refuses the project's old minimum version, so the build passes `CMAKE_POLICY_VERSION_MINIMUM=3.5`.
* `emulators/mgba/gles-context.patch` makes the SDL frontend ask for a GLES 2 context. Without it SDL creates a desktop GL context, V3D reports GL 3.1, and mGBA picks its GLSL 1.50 shaders, which V3D cannot compile. The screen then stays black.
* The sysroot needs `gcc-c++`, because the project enables C++ even for the SDL build.
* At runtime it needs only libraries the image already has: `sdl2-compat`, Mesa GLES and EGL, libpng and zlib.

## Running

The launcher lists `.gba` files in `roms/gba/` under Systems > GBA and runs `/usr/libexec/pspi/mgba <file>`. The wrapper copies `/usr/share/pspi/mgba/config.ini` to `~/.config/mgba/` once, then runs `mgba -f`.

* Saves, save states and screenshots go to `saves/mgba/` on the data partition.
* Buttons map by SDL joystick index from the PSPi gamepad daemon: Circle is A, Cross is B, plus L, R, Select, Start and the D-pad. The left stick also moves, from mGBA's default axis binding.
* The GBA item sets `home_quits`. While the game runs, the launcher reads the gamepad in the background and sends SIGTERM to the emulator's process group on Home. SDL turns that into a normal quit, so the game's save file is written.
