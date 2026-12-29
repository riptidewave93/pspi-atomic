FROM --platform=$BUILDPLATFORM registry.fedoraproject.org/fedora:45

RUN dnf install -y rust cargo SDL2-devel gcc \
        mesa-libGLES-devel mesa-dri-drivers mesa-libEGL jq \
    && dnf clean all

ENV CARGO_HOME=/src/.cargo CARGO_TARGET_DIR=/src/target/container HOME=/tmp
WORKDIR /src
