# Security

## Supported versions

Only the newest release, the `stable` channel, and the newest `main` build get fixes. See [Update channels](docs/updates.md).

## Report a problem

Please do not open a public issue for a security problem. Use Report a vulnerability on the repository's Security tab. Say which version you run, from Settings > About, and how to reproduce it.

Problems in Fedora packages, PPSSPP, mGBA, PCSX-ReARMed or the kernel are best reported to those projects. Tell us too when the image needs an update for it.

## Good to know

* Every image has the same development login, user `dev` with password `pspi`, and that user can use sudo. The SSH server is off by default. Change the password with `passwd` before you leave SSH on, see [Update channels](docs/updates.md#over-ssh).
* Anyone who holds the device can read the card. Nothing on it is encrypted, saved Wi-Fi passwords included.
