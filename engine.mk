FEDORA ?= 45
PSPI_COMMIT ?= 592a7d213f05ceb40256c1c1bc4c8b5a86171fae
CONTAINER_ENGINE ?= $(shell command -v docker || command -v podman)
ifeq ($(CONTAINER_ENGINE),)
$(error Neither docker nor podman found)
endif

ROOTLESS := $(shell $(CONTAINER_ENGINE) info --format '{{.Host.Security.Rootless}}' 2>/dev/null)
USER_FLAGS := $(if $(filter true,$(ROOTLESS)),--userns=keep-id,--user $(shell id -u):$(shell id -g))
