# ── Container runtime (Podman preferred, Docker fallback) ─────────────────────
RUNTIME         := $(shell command -v podman 2>/dev/null || command -v docker 2>/dev/null)
IS_PODMAN       := $(shell $(RUNTIME) --version 2>/dev/null | grep -qi podman && echo 1 || echo 0)
USERNS_FLAG     := $(if $(filter 1,$(IS_PODMAN)),--userns=keep-id,)
HOST_UID        := $(shell id -u)
HOST_GID        := $(shell id -g)
USER_FLAG       := --user $(HOST_UID):$(HOST_GID)
VOLUME_SUFFIX   := $(if $(filter 1,$(IS_PODMAN)),:z,)
# Disable SELinux container confinement on Podman so $(HOME) can be mounted without relabeling host files (:z).
SECURITY_OPT_FLAG := $(if $(filter 1,$(IS_PODMAN)),--security-opt label=disable,)
HOST_HOME_ENV     := $(if $(HOME),-e VIMAI_HOST_HOME="$(HOME)",)
HOST_HOME_MOUNT   := $(if $(and $(HOME),$(filter-out $(CURDIR),$(HOME))),-v "$(HOME):$(HOME)",)
DEV_IMAGE       := vimai-dev-env
PROD_IMAGE      := vimai:prod
PROD_CONTAINER  := vimai-prod
SANDBOX_IMAGE   := vimai:sandbox
SANDBOX_NETWORK ?= none
INSTALL_PLAYWRIGHT_BROWSERS ?= 0

.PHONY: build build-native run install sandbox-build sandbox sandbox-shell prod test check dev dev-build shell clean-prod clean

# ── Clean up any leftover prod containers ──────────────────────────────────────
clean-prod:
	@echo "→ Removing any existing '$(PROD_CONTAINER)' container..."
	@$(RUNTIME) rm -f $(PROD_CONTAINER) && echo "  Removed." || echo "  None found, skipping."

clean: clean-prod
	@echo "→ Removing dangling images..."
	@$(RUNTIME) image prune -f

dev-build:
	$(RUNTIME) build --target dev -t $(DEV_IMAGE) .

# ── Shell: drop into the dev container interactively ─────────────────────────
shell: dev-build
	$(RUNTIME) run --rm -it \
		--network=host \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		$(SECURITY_OPT_FLAG) \
		-e HOME=/tmp/vimai-home \
		$(HOST_HOME_ENV) \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		$(HOST_HOME_MOUNT) \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:$(CURDIR)/target \
		-w $(CURDIR) \
		$(DEV_IMAGE) bash

# ── Day-to-day native host editor targets ─────────────────────────────────────
build-native:
	cargo build --release

run:
	cargo run --release

install:
	cargo install --path . --locked

# ── Isolated sandbox container (workspace-only mount, no $HOME, no --network=host) ──
sandbox-build:
	$(RUNTIME) build --target prod --build-arg INSTALL_PLAYWRIGHT_BROWSERS=$(INSTALL_PLAYWRIGHT_BROWSERS) -t $(SANDBOX_IMAGE) .

sandbox: sandbox-build
	$(RUNTIME) run --rm -it \
		--network=$(SANDBOX_NETWORK) \
		--pids-limit=512 \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		$(SECURITY_OPT_FLAG) \
		-e HOME=/tmp/vimai-home \
		-e VIMAI_SANDBOX=1 \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-w $(CURDIR) \
		$(SANDBOX_IMAGE)

sandbox-shell: sandbox-build
	$(RUNTIME) run --rm -it \
		--network=$(SANDBOX_NETWORK) \
		--pids-limit=512 \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		$(SECURITY_OPT_FLAG) \
		-e HOME=/tmp/vimai-home \
		-e VIMAI_SANDBOX=1 \
		-e TERM=xterm-256color \
		-e COLORTERM=truecolor \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-w $(CURDIR) \
		$(SANDBOX_IMAGE) bash

# ── Build release binary inside container ─────────────────────────────────────
build:
	$(RUNTIME) build --target prod --build-arg INSTALL_PLAYWRIGHT_BROWSERS=$(INSTALL_PLAYWRIGHT_BROWSERS) -t $(PROD_IMAGE) .

# ── Run the production image ──────────────────────────────────────────────────
dev: clean-prod build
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
		-e VIMAI_WORKSPACE_NAME=$(notdir $(CURDIR)) \
		$(HOST_HOME_MOUNT) \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-w $(CURDIR) \
		$(PROD_IMAGE)

prod: dev

# ── Run tests inside container ────────────────────────────────────────────────
test: dev-build
	$(RUNTIME) run --rm \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		$(SECURITY_OPT_FLAG) \
		-e HOME=/tmp/vimai-home \
		--pids-limit=4096 \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:$(CURDIR)/target \
		-w $(CURDIR) \
		$(DEV_IMAGE) cargo test

# ── Check (fast compile check) inside container ───────────────────────────────
check: dev-build
	$(RUNTIME) run --rm \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		$(SECURITY_OPT_FLAG) \
		-e HOME=/tmp/vimai-home \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:$(CURDIR)/target \
		-w $(CURDIR) \
		$(DEV_IMAGE) cargo check
