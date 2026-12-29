IMAGE ?= localhost/pspi-launcher-build:latest
BIN := target/container/release/pspi-launcher
BUILD_COMMIT ?= $(shell git rev-parse --short HEAD 2>/dev/null || echo nogit)

include ../engine.mk
RUN := $(CONTAINER_ENGINE) run --rm $(USER_FLAGS) -v "$(CURDIR)":/src:z

.PHONY: image build test shot run clean

image:
	$(CONTAINER_ENGINE) build -t $(IMAGE) .

build: image
	$(RUN) -e BUILD_COMMIT=$(BUILD_COMMIT) $(IMAGE) cargo build --release

test: image
	$(RUN) -e BUILD_COMMIT=$(BUILD_COMMIT) $(IMAGE) cargo test --release

shot: build
	mkdir -p shots
	$(RUN) -e SDL_VIDEODRIVER=offscreen $(IMAGE) sh -c '\
		$(BIN) --frames 60 --screenshot shots/default.png && \
		$(BIN) --frames 60 --keys rd --month 7 --screenshot shots/systems.png && \
		$(BIN) --frames 90 --keys rddadd --month 3 --screenshot shots/games.png && \
		$(BIN) --frames 60 --keys h --month 11 --screenshot shots/power.png'

run: build
	$(RUN) --security-opt label=disable $(if $(wildcard /dev/dri),--device /dev/dri) \
		-e XDG_RUNTIME_DIR=/tmp -e WAYLAND_DISPLAY -e DISPLAY -v /etc/localtime:/etc/localtime:ro \
		$(if $(WAYLAND_DISPLAY),-v "$(XDG_RUNTIME_DIR)/$(WAYLAND_DISPLAY)":/tmp/$(WAYLAND_DISPLAY)) \
		$(if $(wildcard /tmp/.X11-unix),-v /tmp/.X11-unix:/tmp/.X11-unix) \
		$(IMAGE) $(BIN) $(ARGS)

clean:
	rm -rf target shots .cargo
