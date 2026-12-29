# Contributing

## Building

Every build goes through a make target, and every make target runs its tools in docker or podman. The Makefile uses docker when both exist. Set `CONTAINER_ENGINE` to pick one. Do not install compilers, Rust, cross toolchains or other build tools on the host. If a build needs a new tool, add it to the Dockerfile or Containerfile that the target uses.

`make help` lists every target. See [Building](docs/building.md) for the host requirements and what each target produces.

## Testing

Run `make test` before a pull request. It runs every suite in containers, several at a time, writes results and screenshots to `out/<name>`, and fails on a wrong result. While you work, run only the suites you touch:

```sh
make test T="wifi usb"
make -C test help       # what each suite covers
```

Run `make -C test vm-test` when a change touches the first boot, partitions, SELinux, systemd units or the USB gadget. It needs `/dev/kvm` and takes a while, so it is not needed for every change. See [Development VM](docs/vm.md).

Real hardware is the final check. The VM does not cover the Pi boot chain, the Pi kernel, the panel, the gamepad or the audio hardware.

## Code style

* No comments.
* Write the least code that does the job, in the style of the file you touch.
* No helper functions with a single caller. Keep that code inline.
* Control flow is plain sequential `if` blocks with named booleans. No else-if chains, no switch dispatchers and no packed conditions.
* No renames, reformatting or other cosmetic changes outside the lines you need to change.
* Every Makefile target gets a `## description` on its line, so `make help` lists it.

## Original design only

This project uses no Sony assets: no logos, fonts, icons, sounds or artwork. Do not use PSP, PS3 or XMB names for features. The launcher's layout is a nod to the menus of that era. Its code, icons, waves and themes are original.

## Upstream code

othermod's [PSPi-Version-6](https://github.com/othermod/PSPi-Version-6) is the hardware reference. The build fetches it at the commit pinned by `PSPI_COMMIT` in `engine.mk`. Its code has no license, so never copy it into this repo. Patch it at build time instead, as `image/patches/` does.

## Pull requests

* Keep each pull request to one change. Split unrelated fixes into their own pull requests.
* Describe what changed, why, and how you tested it. Say whether it ran on hardware.
* CI runs on every pull request to `main`: `make test`, the kernel package and the OS image build, which includes `bootc container lint`. See [CI](docs/ci.md).
* Run `make -C test vm-test` yourself when your change needs it, because CI does not run it on pull requests.

## License

PSPi Atomic is licensed under the [GNU General Public License v3.0](LICENSE), and so is what you contribute. A patch to another project keeps that project's license. When a change adds a program, library or firmware to the image, add it to [Third party licenses](docs/licenses.md).
