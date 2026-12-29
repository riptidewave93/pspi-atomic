FROM --platform=$BUILDPLATFORM registry.fedoraproject.org/fedora:45

RUN dnf install -y --setopt=install_weak_deps=False rust cargo gcc labwc grim wlr-randr swaybg rsms-inter-fonts diffutils ImageMagick \
    && dnf clean all

ENV CARGO_HOME=/src/.cargo CARGO_TARGET_DIR=/src/target/container HOME=/tmp
WORKDIR /src
