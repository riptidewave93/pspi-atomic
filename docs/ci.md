# CI

GitHub Actions runs the same make targets as a local build. The workflows are in `.github/workflows/`.

| Workflow | Runs on | What it does |
|---|---|---|
| `pr.yml` | Pull requests to `main` | All of `make test`, kernel package, OS image build with `bootc container lint`. Nothing is pushed. |
| `main.yml` | Pushes to `main` | Kernel package, OS image pushed to GHCR, disk image uploaded as an artifact |
| `release.yml` | Tags matching `v*` | Kernel package, OS image pushed to GHCR, disk image attached to a GitHub Release |
| `vm-test.yml` | Manual start only | `make -C test vm-test` |
| `kernel.yml` | Called by `pr.yml`, `main.yml` and `release.yml` | Builds or restores the kernel RPM |

## Kernel RPM

`make image` needs `out/rpms/kernel-pspi-*.aarch64.rpm`. `kernel.yml` makes it on an x86_64 runner, because `make kernel` cross compiles in any case. The RPM is cached with a key made from the contents of `kernel/` and the `FEDORA`, `KERNEL_COMMIT` and `PSPI_COMMIT` lines of the `Makefile` and `engine.mk`. On a cache hit the build is skipped. Otherwise `make kernel` runs, which takes the longest of any job, and the new RPM is cached. Pull requests can read the cache saved by `main`, so most pull requests skip the kernel build. The job then passes the RPM to the image job as the `kernel-rpm` artifact.

## Emulators

`make image` cross compiles PPSSPP, mGBA and PCSX-ReARMed inside the image job.

## OS image

The image and disk jobs run on `ubuntu-24.04-arm`, so the arm64 image builds natively without QEMU. `main.yml` pushes the image as `ghcr.io/riptidewave93/pspi-atomic` with two tags: `main` and `main-<date>-<commit>`, such as `main-20261213-1a2b3c4`. The date and commit come from the OS version. See [Update channels](updates.md) for what each tag is for. It sets the `org.opencontainers.image.source` label through `IMAGE_FLAGS`, so GHCR links the package to the repository.

The image jobs add 16 GB of swap first. Docker needs about 16 GB of memory to save the finished image, and the runner kills the build without it. Runners have 16 GB for public repositories and 8 GB for private ones.

A new GHCR package starts private, and it does not take on the repository's visibility. Make it public once in the package settings so anyone can pull it.

## Disk image

The disk job pulls the image it just pushed, tags it `main` and runs `make disk`, so the installed system tracks the `main` channel. It deletes the image archive, then streams the raw image through `tar --sparse` and `xz -T0`, so the runner never holds a second uncompressed copy. The result is uploaded as `pspi-atomic-main-<date>-<commit>.img.tar.xz`, such as `pspi-atomic-main-20261213-1a2b3c4.img.tar.xz`, and kept for 30 days.

A recent disk image was 6 GB and compressed to 1.16 GB. On a 4 vCPU runner the compression takes about 4 minutes. `actions/upload-artifact` documents no size limit for one artifact, only the account's storage quota. Actions storage is free for public repositories. Downloading an artifact needs a GitHub login, and artifacts expire after 90 days at most.

See [Flashing](flashing.md#ci-builds) for how to unpack and flash it.

## Releases

To make a release, push a tag that starts with `v` from a commit on `main`:

```sh
git tag v0.1.0
git push origin v0.1.0
```

`release.yml` then:

1. Restores or builds the kernel RPM with `kernel.yml`. Tag runs can read the cache saved by `main`.
2. Builds the OS image and pushes it to GHCR as `ghcr.io/riptidewave93/pspi-atomic:<tag>`, `:stable` and `:latest`. `latest` is the same image as `stable`, so a plain pull never lands on a development build.
3. Builds the disk image from `:stable`, so systems installed from a release track the `stable` channel.
4. Streams it through `tar --sparse` and `xz -T0` into `pspi-atomic-<tag>.img.tar.xz` and writes `SHA256SUMS` for it.
5. Creates a GitHub Release for the tag with notes generated from the merged pull requests, and attaches both files.

The release job has `contents: write` to create the release and `packages: read` to pull the image. The image job has `packages: write`. Release assets can be up to 2 GiB each, need no login to download and do not expire. A recent disk image compressed to 1.16 GB.

To check and unpack a download:

```sh
sha256sum -c SHA256SUMS
mkdir -p out/disk
tar -xf pspi-atomic-<tag>.img.tar.xz -C out/disk
make flash DEV=/dev/sdX
```

## VM test

`vm-test.yml` runs on `ubuntu-24.04`, an x86_64 runner, because the VM is x86_64 and needs KVM. Standard Linux runners expose `/dev/kvm`, and the workflow adds a udev rule so the runner user can open it. This has not been run on GitHub yet. The arm64 runners cannot run it.

## Caches

| Cache | Key |
|---|---|
| Kernel RPM | `kernel/` and the pinned commits |
| Launcher cargo registry and build output | `launcher/Cargo.lock` and `launcher/Dockerfile` |

Container layers are not cached. The OS image is about 3 GB, and caching its layers would fill most of the 10 GB cache allowance on every build.

## Disk space

Hosted runners have 14 GB of free disk. The kernel, image, disk and VM jobs delete preinstalled SDKs the build does not use before they start, and print the free space.
