FROM --platform=$BUILDPLATFORM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False labwc rsms-inter-fonts wtype grim wlr-randr pipewire wireplumber pipewire-utils \
        sdl2-compat mesa-dri-drivers mesa-libEGL libglvnd-gles dbus-daemon procps-ng gawk && dnf clean all
