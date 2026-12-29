ROOT := $(abspath $(CURDIR)/..)
OUT := $(ROOT)/out
include $(ROOT)/engine.mk

PPSSPP_DEPS := SDL3 SDL3_ttf fontconfig fribidi libpng mesa-libEGL libglvnd-gles
VM_IMAGE := localhost/pspi-atomic:vm
VM_TOOLS := localhost/pspi-vm-tools
MENUS := wifi theme games media sound usb system display
RUN := $(CONTAINER_ENGINE) run --rm $(USER_FLAGS)
SHARE := $(ROOT)/image/rootfs/usr/share
LIBEXEC := $(ROOT)/image/rootfs/usr/libexec/pspi
LAUNCHER := $(ROOT)/launcher/target/container/release/pspi-launcher
OSD := $(ROOT)/osd/target/container/release/pspi-osd
SOURCE := -v "$(ROOT)/launcher":/src:z -v "$(CURDIR)/launcher":/test:ro,z -v "$(LIBEXEC)":/usr/libexec/pspi:ro,z
VM_RUN := $(CONTAINER_ENGINE) run --rm $(USER_FLAGS) --device /dev/kvm --security-opt label=disable \
	-v "$(ROOT)/test/vm":/vm:ro -v "$(OUT)/vm":/out -e XDG_RUNTIME_DIR=/tmp -e HOME=/tmp \
	$(if $(wildcard $(XDG_RUNTIME_DIR)/pipewire-0),-v "$(XDG_RUNTIME_DIR)/pipewire-0":/tmp/pipewire-0)

.PHONY: help all launcher osd-build $(MENUS) datetime bt osd session intro reset gamepad esp crash ppsspp vm-disk vm vm-test

help: ## list the tests, results go to out/<name>
	@grep -E '^[$$()A-Za-z-]+:.*## ' Makefile | sed -E 's/^([^:]+):.*## /\1\t/; s/^\$$\(MENUS\)/$(MENUS)/' | expand -t 18

all: $(MENUS) datetime bt osd session intro reset gamepad esp crash ## every test except ppsspp and vm-test

launcher: ## build the launcher
	$(MAKE) -C $(ROOT)/launcher build

osd-build: ## build the OSD
	$(MAKE) -C $(ROOT) osd

sound: DISKS := --tmpfs /tmp/root:mode=1777 --tmpfs /tmp/root/var/mnt/data:size=128000000000 --tmpfs /tmp/root/sysroot:size=10737418240
$(MENUS): launcher ## launcher menus against fake services, with screenshots
	rm -rf $(OUT)/$@
	mkdir -p $(OUT)/$@
	$(RUN) $(SOURCE) -v "$(OUT)/$@":/out:z $(DISKS) localhost/pspi-launcher-build:latest /test/$@.sh

datetime: launcher ## clock formats, time zones and the date editor
	$(MAKE) -C $(ROOT)/launcher test
	rm -rf $(OUT)/datetime
	mkdir -p $(OUT)/datetime
	touch $(OUT)/datetime/localtime
	$(RUN) $(SOURCE) -v "$(OUT)/datetime/localtime":/etc/localtime:z -v "$(OUT)/datetime":/out:z localhost/pspi-launcher-build:latest /test/datetime.sh

bt: launcher ## Bluetooth menu against a fake BlueZ
	$(CONTAINER_ENGINE) build -t localhost/pspi-bluetooth-test bluetooth
	rm -rf $(OUT)/bt
	mkdir -p $(OUT)/bt
	$(RUN) -v "$(CURDIR)/bluetooth":/test:ro,z -v "$(CURDIR)/launcher/bin":/fakes:ro,z -v "$(ROOT)/launcher/config.toml":/config.toml:ro,z \
		-v "$(OUT)/bt":/out:z -v "$(LAUNCHER)":/usr/bin/pspi-launcher:ro,z localhost/pspi-bluetooth-test /test/run.sh

osd: osd-build ## volume and brightness OSD in a headless labwc
	rm -rf $(OUT)/osd
	mkdir -p $(OUT)/osd
	$(RUN) -v "$(OUT)/osd":/out:z -v "$(CURDIR)/osd/run.sh":/run.sh:ro,z -v "$(CURDIR)/launcher/bin":/test/bin:ro,z \
		-v "$(CURDIR)/launcher/backgrounds":/bg:ro,z -v "$(SHARE)/pspi":/usr/share/pspi:ro,z -v "$(SHARE)/pspi-launcher":/usr/share/pspi-launcher:ro,z \
		-v "$(LIBEXEC)/volume":/usr/libexec/pspi/volume:ro,z -v "$(OSD)":/usr/bin/pspi-osd:ro,z localhost/pspi-osd-build /run.sh

session: launcher osd-build ## the whole session in a headless labwc
	$(CONTAINER_ENGINE) build -t localhost/pspi-session-test session
	rm -rf $(OUT)/session
	mkdir -p $(OUT)/session
	$(RUN) -v "$(OUT)/session":/out:z -v "$(CURDIR)/session/run.sh":/run.sh:ro,z -v "$(SHARE)/pspi":/usr/share/pspi:ro,z \
		-v "$(LIBEXEC)/volume":/usr/libexec/pspi/volume:ro,z -v "$(SHARE)/pspi-launcher":/usr/share/pspi-launcher:ro,z \
		-v "$(LAUNCHER)":/usr/bin/pspi-launcher:ro,z -v "$(OSD)":/usr/bin/pspi-osd:ro,z localhost/pspi-session-test /run.sh

intro: launcher ## launcher intro, frame by frame
	$(CONTAINER_ENGINE) build -t localhost/pspi-intro-test intro
	rm -rf $(OUT)/intro
	mkdir -p $(OUT)/intro
	$(RUN) -v "$(ROOT)/launcher":/src:ro,z -v "$(CURDIR)/intro":/test:ro,z -v "$(ROOT)/image/splash/splash.svg":/splash.svg:ro,z \
		-v "$(OUT)/intro":/out:z localhost/pspi-intro-test /test/run.sh

reset: launcher ## factory reset script, erases only inside its container
	$(CONTAINER_ENGINE) run --rm -v "$(CURDIR)/launcher":/test:ro,z -v "$(LIBEXEC)/reset":/usr/libexec/pspi/reset:ro,z localhost/pspi-launcher-build:latest /test/reset.sh

gamepad: ## the patched gamepad daemon against a fake ATmega
	$(CONTAINER_ENGINE) build -t localhost/pspi-gamepad-build --target pspi -f $(ROOT)/image/Containerfile \
		--build-arg FEDORA=$(FEDORA) --build-arg PSPI_COMMIT=$(PSPI_COMMIT) $(ROOT)
	$(CONTAINER_ENGINE) run --rm -v "$(CURDIR)/gamepad":/test:ro,z localhost/pspi-gamepad-build /test/run.sh

esp: ## boot partition updates with power cuts at every step
	$(CONTAINER_ENGINE) build -q -t localhost/pspi-esp-test esp
	$(RUN) --tmpfs /tmp:mode=1777 --tmpfs /small:mode=1777,size=512k -v "$(CURDIR)/esp":/test:ro,z \
		-v "$(LIBEXEC)/esp-sync":/esp-sync:ro,z localhost/pspi-esp-test /test/run.sh

crash: ## crash reports in a container that boots systemd
	$(CONTAINER_ENGINE) build -q -t localhost/pspi-crash-test crash
	rm -rf $(OUT)/crash
	mkdir -p $(OUT)/crash
	$(CONTAINER_ENGINE) run --rm --cap-add SYS_ADMIN --security-opt label=disable --security-opt apparmor=unconfined --cgroupns private -t \
		--tmpfs /run --tmpfs /tmp -e container=docker -v "$(ROOT)/image/rootfs":/rootfs:ro -v "$(CURDIR)/crash":/test:ro \
		-v "$(OUT)/crash":/out localhost/pspi-crash-test /test/init.sh

$(OUT)/ppsspp/usr/bin/PPSSPPSDL:
	$(MAKE) -C $(ROOT) ppsspp

ppsspp: $(OUT)/ppsspp/usr/bin/PPSSPPSDL ## out/ppsspp in an arm64 headless session, results in out/ppsspp-test, GAME=file boots a game
	$(CONTAINER_ENGINE) build --platform linux/arm64 -t localhost/pspi-ppsspp-test --build-arg FEDORA=$(FEDORA) \
		--build-arg DEPS="$(PPSSPP_DEPS)" ppsspp
	rm -rf $(OUT)/ppsspp-test
	mkdir -p $(OUT)/ppsspp-test
	$(CONTAINER_ENGINE) run --rm --platform linux/arm64 $(USER_FLAGS) --shm-size 512m --tmpfs /var/mnt/data:mode=1777 \
		-v "$(OUT)/ppsspp/usr/bin/PPSSPPSDL":/usr/bin/PPSSPPSDL:ro,z \
		-v "$(OUT)/ppsspp/usr/share/ppsspp":/usr/share/ppsspp:ro,z \
		-v "$(ROOT)/image/rootfs/usr/share/pspi":/usr/share/pspi:ro,z \
		-v "$(ROOT)/image/rootfs/usr/libexec/pspi/ppsspp":/usr/libexec/pspi/ppsspp:ro,z \
		-v "$(ROOT)/test/ppsspp/run.sh":/run.sh:ro,z -v "$(OUT)/ppsspp-test":/out:z \
		$(if $(GAME),-v "$(abspath $(GAME))":/game/$(notdir $(GAME)):ro) localhost/pspi-ppsspp-test /run.sh

vm-disk: ## build the x86_64 VM disk in out/vm
	$(CONTAINER_ENGINE) build -t $(VM_IMAGE) --target vm -f $(ROOT)/image/Containerfile --build-arg FEDORA=$(FEDORA) $(ROOT)
	$(CONTAINER_ENGINE) build -t $(VM_TOOLS) -f vm/Containerfile vm
	mkdir -p $(OUT)/vm
	$(CONTAINER_ENGINE) image inspect --format '{{.Id}}' $(VM_IMAGE) > $(OUT)/vm/image-id.new
	cmp -s $(OUT)/vm/image-id.new $(OUT)/vm/image-id || { \
		cid=$$($(CONTAINER_ENGINE) create $(VM_IMAGE)) && \
		$(CONTAINER_ENGINE) export $$cid | $(CONTAINER_ENGINE) run --rm -i --security-opt label=disable \
			-v "$(ROOT)/test/vm":/vm:ro -v "$(OUT)/vm":/out $(VM_TOOLS) /vm/disk.sh $(if $(filter true,$(ROOTLESS)),0:0,$(shell id -u):$(shell id -g)) && \
		$(CONTAINER_ENGINE) rm $$cid > /dev/null && \
		mv $(OUT)/vm/image-id.new $(OUT)/vm/image-id; }

vm: vm-disk ## boot the VM in a window
	$(VM_RUN) -i $(shell [ -t 0 ] && echo -t) -e WAYLAND_DISPLAY -e DISPLAY \
		$(if $(WAYLAND_DISPLAY),-v "$(XDG_RUNTIME_DIR)/$(WAYLAND_DISPLAY)":/tmp/$(WAYLAND_DISPLAY)) \
		$(if $(wildcard /tmp/.X11-unix),-v /tmp/.X11-unix:/tmp/.X11-unix) \
		$(VM_TOOLS) /vm/qemu.sh -display gtk -serial mon:stdio

vm-test: vm-disk ## boot the VM headless and run its checks
	$(VM_RUN) $(VM_TOOLS) /vm/test.sh
