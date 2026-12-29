# Update channels

PSPi Atomic is a bootc image, so a system updates by pulling a new image from GHCR. The tag it follows is its channel.

| Tag | Channel | Built by |
|---|---|---|
| `stable` | Default. The newest release. | `release.yml`, on each `v*` tag |
| `latest` | The same image as `stable` | `release.yml` |
| `<tag>`, such as `v0.1.0` | One release, never moves | `release.yml` |
| `main` | Opt in. Development builds, which can break. | `main.yml`, on each push to `main` |
| `main-<date>-<commit>` | One development build, never moves | `main.yml` |

Disk images from a release track `stable`. Disk images from a `main` build track `main`.

## Updating

Connect the PSPi to Wi-Fi, then open Settings > System in the launcher.

* Search for Updates checks now. It downloads a newer image, stages it for the next boot, then asks whether to restart. Later is the default.
* Auto Update does the same in the background and never restarts the system. It is off by default.

A staged update applies the next time the system restarts or powers off, so the next start runs the new version. If the new version does not work, hold L and R at power on to start the previous one, see [Boot](boot.md#previous-version).

See [Session](session.md#updates) for how it works and when Auto Update waits.

### Over SSH

Turn on Settings > System > SSH Server first.

Log in as user `dev`:

```sh
ssh dev@<device-ip>
```

Warning: every image ships with the same default password, `pspi`. Change it with `passwd` the first time you log in, before anything else.

Then run:

```sh
sudo bootc upgrade
sudo systemctl --no-wall reboot
```

`bootc status` shows the channel and the OS version that is running.

## Switching channels

To follow development builds:

```sh
sudo bootc switch ghcr.io/riptidewave93/pspi-atomic:main
sudo systemctl --no-wall reboot
```

To go back to releases:

```sh
sudo bootc switch ghcr.io/riptidewave93/pspi-atomic:stable
sudo systemctl --no-wall reboot
```

`bootc switch` downloads the image and stages it for the next boot. Going back to `stable` can mean going to an older build than the `main` build that is running.

The boot partition follows about 90 seconds after the first good boot of a new version, and its files are used from the boot after that. See [Boot](boot.md#updates).
