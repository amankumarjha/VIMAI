RUNTIME           := $(shell command -v podman 2>/dev/null || command -v docker 2>/dev/null)
IS_PODMAN         := $(shell $(RUNTIME) --version 2>/dev/null | grep -qi podman && echo 1 || echo 0)
USERNS_FLAG       := $(if $(filter 1,$(IS_PODMAN)),--userns=keep-id,)
HOST_UID          := $(shell id -u)
HOST_GID          := $(shell id -g)
USER_FLAG         := --user $(HOST_UID):$(HOST_GID)
VOLUME_SUFFIX     := $(if $(filter 1,$(IS_PODMAN)),:z,)
# Disable SELinux container confinement on Podman so $(HOME) can be mounted without relabeling host files (:z).
SECURITY_OPT_FLAG := $(if $(filter 1,$(IS_PODMAN)),--security-opt label=disable,)
HOST_HOME_ENV     := $(if $(HOME),-e VIMAI_HOST_HOME="$(HOME)",)
CONTEXT7_KEY_ENV  := $(if $(CONTEXT7_API_KEY),-e CONTEXT7_API_KEY="$(CONTEXT7_API_KEY)",)
HOST_HOME_MOUNT   := $(if $(and $(HOME),$(filter-out $(CURDIR),$(HOME))),-v "$(HOME):$(HOME)",)
PROD_IMAGE        := vimai:prod
PROD_CONTAINER    := vimai-prod
INSTALL_PLAYWRIGHT_BROWSERS ?= 0

.PHONY: prod

prod:
	@$(RUNTIME) rm -f $(PROD_CONTAINER) >/dev/null 2>&1 || true
	$(RUNTIME) build --target prod --build-arg INSTALL_PLAYWRIGHT_BROWSERS=$(INSTALL_PLAYWRIGHT_BROWSERS) -t $(PROD_IMAGE) .
	$(RUNTIME) run --rm -it \
		--name $(PROD_CONTAINER) \
		--network=host \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		$(SECURITY_OPT_FLAG) \
		-e HOME=/tmp/vimai-home \
		$(HOST_HOME_ENV) \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-e OPENAI_API_KEY=$${OPENAI_API_KEY:-} \
		-e OPENAI_BASE_URL=$${OPENAI_BASE_URL:-} \
		-e OPENAI_MODEL=$${OPENAI_MODEL:-} \
		-e OPENAI_MODEL_PROVIDER=$${OPENAI_MODEL_PROVIDER:-} \
		$(CONTEXT7_KEY_ENV) \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		$(HOST_HOME_MOUNT) \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-w $(CURDIR) \
		$(PROD_IMAGE)
