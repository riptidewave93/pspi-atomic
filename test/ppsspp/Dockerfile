ARG FEDORA=45
FROM registry.fedoraproject.org/fedora:${FEDORA}
ARG DEPS
RUN dnf -y install --setopt=install_weak_deps=False labwc grim wlr-randr pipewire wireplumber pipewire-utils \
        mesa-dri-drivers util-linux-core procps-ng ${DEPS} && dnf clean all
