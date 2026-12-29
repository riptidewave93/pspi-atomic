FROM --platform=$BUILDPLATFORM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False librsvg2-tools python3-pillow python3-numpy \
        sdl2-compat mesa-dri-drivers mesa-libEGL libglvnd-gles && dnf clean all
