FROM --platform=$BUILDPLATFORM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False dbus-daemon python3-dbus python3-gobject-base \
        sdl2-compat mesa-dri-drivers mesa-libEGL libglvnd-gles && dnf clean all && chmod 666 /etc/passwd
