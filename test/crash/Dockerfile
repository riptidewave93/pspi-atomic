FROM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False systemd systemd-udev systemd-pam dbus-broker jq util-linux procps-ng && dnf clean all \
    && systemctl mask systemd-udevd.service systemd-udev-trigger.service systemd-sysctl.service systemd-modules-load.service systemd-resolved.service systemd-oomd.service systemd-oomd.socket console-getty.service dnf5-makecache.timer
