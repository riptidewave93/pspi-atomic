# Remote control

`make remote` drives a running PSPi over SSH, for tests from a computer. Nothing for it is in the image, and it leaves nothing on the device. It needs Settings > System > SSH Server on and the development login, see [building.md](building.md).

```
make remote CMD="shot"                    # screenshot to out/remote/shot.png
make remote CMD="press down down cross"   # press buttons in order
make remote CMD="press l+r:2 1.5 home"    # hold L and R for 2 s, wait 1.5 s, press Home
make -s remote CMD="stream" | vlc --demux=mjpeg -   # live view
```

The buttons are `cross`, `circle`, `square`, `triangle`, `up`, `down`, `left`, `right`, `l`, `r`, `l2`, `r2`, `select`, `start` and `home`. They go through the real gamepad device, so the launcher and games see them as normal presses.

`PSPI_HOST` sets the login, by default `dev@pspi.local`, and `PSPI_PASSWORD` the password. Screenshots use `grim`, which the image already carries as a dependency of the screen sharing portal.

The presses enter after the gamepad daemon, so they do not reset auto dim or end it. Screen Off wakes on them, because the launcher handles that.
