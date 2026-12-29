include engine.mk

KERNEL_COMMIT ?= ffa063910ce57d4d61d31097eb8e5bf2439d336c
BUILD_COMMIT ?= $(shell git rev-parse --short HEAD 2>/dev/null || echo nogit)
IMAGE ?= localhost/pspi-atomic:latest
BUILDER := localhost/pspi-kernel-builder:$(FEDORA)
OUT := out
EMULATORS := ppsspp mgba pcsx
SUDO ?= sudo
SERIAL ?= /dev/ttyACM0
DISK_IMG := $(OUT)/disk/pspi-atomic.img
CARD_TOOLS := localhost/pspi-card-tools
OSD_BUILD := localhost/pspi-osd-build

ROOT_RUN := $(if $(filter true,$(ROOTLESS)),$(SUDO) )$(CONTAINER_ENGINE) run --rm --privileged \
	-v /dev:/dev -v /run/udev:/run/udev:ro -v "$(CURDIR)":/src -w /src $(CARD_TOOLS)

.PHONY: help all kernel $(EMULATORS) image disk rig card-tools card flash rpiboot serial osd test remote clean

help: ## list the targets
	@grep -hE '^[$$()A-Za-z-]+:.*## ' Makefile | sed -E 's/^([^:]+):.*## /\1\t/; s/^\$$\(EMULATORS\)/$(EMULATORS)/' | expand -t 18

all: kernel image ## kernel, then image
kernel: ## build the PSPi kernel RPMs into out/rpms
	$(CONTAINER_ENGINE) build -t $(BUILDER) --build-arg FEDORA=$(FEDORA) -f kernel/Containerfile kernel
	$(CONTAINER_ENGINE) run --rm -v pspi-kernel-build:/build -v "$(CURDIR)":/src:z \
		-e KERNEL_COMMIT=$(KERNEL_COMMIT) -e PSPI_COMMIT=$(PSPI_COMMIT) \
		$(BUILDER) /src/kernel/build.sh

$(EMULATORS): ## cross build one emulator for arm64 into out/<name>
	$(CONTAINER_ENGINE) build -f emulators/$@/Containerfile --build-arg FEDORA=$(FEDORA) -o $(OUT)/$@ emulators/$@

image: $(EMULATORS) ## build the arm64 OS image localhost/pspi-atomic:latest
	$(CONTAINER_ENGINE) build --platform linux/arm64 -t $(IMAGE) -f image/Containerfile $(IMAGE_FLAGS) \
		--build-arg FEDORA=$(FEDORA) --build-arg PSPI_COMMIT=$(PSPI_COMMIT) --build-arg BUILD_COMMIT=$(BUILD_COMMIT) \
		--build-arg IMAGE_VERSION=$$(date -u +%Y%m%d.%H%M).$(BUILD_COMMIT) .

disk: ## turn the image into out/disk/pspi-atomic.img (sudo)
	rm -f $(OUT)/image.tar
	$(CONTAINER_ENGINE) save -o $(OUT)/image.tar $(IMAGE)
	$(SUDO) disk/build.sh $(IMAGE) "$(CURDIR)/$(OUT)/image.tar" "$(CURDIR)/$(OUT)/disk" $(shell id -u):$(shell id -g)

rig: ## copy the disk image for the CM4 test board: no LCD, UART console and input, verbose kernel
	cp --reflink=auto --sparse=always $(DISK_IMG) $(OUT)/disk/pspi-atomic-rig.img
	off=$$(($$(partx -g -o START -n 1 $(OUT)/disk/pspi-atomic-rig.img) * 512)) && \
		{ MTOOLS_SKIP_CHECK=1 mtype -i $(OUT)/disk/pspi-atomic-rig.img@@$$off ::pspi.txt | sed '/pspi-lcd-overlay/d' && \
		printf '[all]\nenable_uart=1\nuart_2ndstage=1\n'; } > $(OUT)/disk/rig.txt && \
		$(CONTAINER_ENGINE) run --rm $(IMAGE) cat /usr/lib/pspi/uboot-rig.env > $(OUT)/disk/rig.env && \
		MTOOLS_SKIP_CHECK=1 mcopy -o -i $(OUT)/disk/pspi-atomic-rig.img@@$$off $(OUT)/disk/rig.txt ::pspi.txt && \
		MTOOLS_SKIP_CHECK=1 mcopy -o -i $(OUT)/disk/pspi-atomic-rig.img@@$$off $(OUT)/disk/rig.env ::uboot.env && \
		: > $(OUT)/disk/lcd.txt && \
		MTOOLS_SKIP_CHECK=1 mcopy -o -i $(OUT)/disk/pspi-atomic-rig.img@@$$off $(OUT)/disk/lcd.txt ::lcd.txt && \
		{ printf 'set pspi_debug="loglevel=7 systemd.show_status=1"\nexport pspi_debug\n' && \
		MTOOLS_SKIP_CHECK=1 mtype -i $(OUT)/disk/pspi-atomic-rig.img@@$$off ::EFI/fedora/grub.cfg; } > $(OUT)/disk/rig-grub.cfg && \
		MTOOLS_SKIP_CHECK=1 mcopy -o -i $(OUT)/disk/pspi-atomic-rig.img@@$$off $(OUT)/disk/rig-grub.cfg ::EFI/fedora/grub.cfg

card-tools: ## build the small root tools image used by card, flash and serial
	printf 'FROM registry.fedoraproject.org/fedora:$(FEDORA)\nRUN dnf -y install util-linux systemd e2fsprogs exfatprogs uboot-tools dtc socat && dnf clean all\n' | \
		$(CONTAINER_ENGINE) build -q -t $(CARD_TOOLS) -

card: card-tools ## run CMD as root with the SD card DEV=/dev/sdX mounted at /card/esp and /card/root, with ETC and JOURNAL set
	test -n "$(DEV)"
	$(ROOT_RUN) disk/card.sh $(DEV) '$(CMD)'

flash: card-tools $(if $(RIG),rig) ## write the disk image to DEV=/dev/sdX, RIG=1 for the test board
	test -n "$(DEV)"
	$(ROOT_RUN) disk/flash.sh $(if $(RIG),$(OUT)/disk/pspi-atomic-rig.img,$(DISK_IMG)) $(DEV)

rpiboot: ## expose CM4 eMMC over USB (J2 jumper fitted)
	$(CONTAINER_ENGINE) build -t localhost/pspi-rpiboot -f disk/rpiboot/Containerfile disk/rpiboot
	$(CONTAINER_ENGINE) run --rm --privileged --network host -v /dev/bus/usb:/dev/bus/usb localhost/pspi-rpiboot ./rpiboot -d mass-storage-gadget64

serial: card-tools ## log the test board UART to out/rig/serial.log, input via out/rig/serial.sock
	mkdir -p $(OUT)/rig
	$(CONTAINER_ENGINE) run --rm --device $(SERIAL):/dev/ttyrig --security-opt label=disable -v "$(CURDIR)/$(OUT)/rig":/out $(CARD_TOOLS) \
		sh -c '{ while :; do stty -F /dev/ttyrig 115200 raw -echo clocal -hupcl; cat /dev/ttyrig >> /out/serial.log; done & } && \
		exec socat -u UNIX-LISTEN:/out/serial.sock,fork,mode=666 OPEN:/dev/ttyrig'

osd: ## build the volume OSD for the host into osd/target/container
	$(CONTAINER_ENGINE) build -t $(OSD_BUILD) osd
	$(CONTAINER_ENGINE) run --rm $(USER_FLAGS) -v "$(CURDIR)/osd":/src:z $(OSD_BUILD) cargo build --release

test: ## run the tests, all of them or some with T="wifi usb", list with make -C test help
	$(MAKE) -C test -k -j8 --output-sync=target $(or $(T),all)

remote: ## drive a running PSPi over SSH, CMD="shot", CMD="press down cross" or CMD="stream", host in PSPI_HOST
	@test/remote/remote.sh $(CMD)

clean: ## remove out/ and the kernel build volume
	rm -rf $(OUT)
	$(CONTAINER_ENGINE) volume rm -f pspi-kernel-build
