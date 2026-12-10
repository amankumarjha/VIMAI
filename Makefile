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
DEV_CONTAINER   := vimai-dev
PROD_IMAGE      := vimai:prod
PROD_CONTAINER  := vimai-prod

.PHONY: build run prod test check dev dev-build shell clean-dev clean-prod clean

# ── Clean up any leftover dev containers + dangling images ────────────────────
clean-dev:
	@echo "→ Removing any existing '$(DEV_CONTAINER)' container..."
	@$(RUNTIME) rm -f $(DEV_CONTAINER) && echo "  Removed." || echo "  None found, skipping."
	@echo "→ Removing dangling images..."
	@$(RUNTIME) image prune -f

# ── Clean up any leftover prod containers ──────────────────────────────────────
clean-prod:
	@echo "→ Removing any existing '$(PROD_CONTAINER)' container..."
	@$(RUNTIME) rm -f $(PROD_CONTAINER) && echo "  Removed." || echo "  None found, skipping."

clean: clean-dev clean-prod

# ── Dev: live-reload inside container (no local Rust needed) ──────────────────
dev: clean-dev dev-build
	$(RUNTIME) run --rm -it \
		--name $(DEV_CONTAINER) \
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
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:$(CURDIR)/target \
		-w $(CURDIR) \
		$(DEV_IMAGE)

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

# ── Build release binary inside container ─────────────────────────────────────
build:
	$(RUNTIME) build --target prod -t $(PROD_IMAGE) .

# ── Run the production image ──────────────────────────────────────────────────
run: clean-prod build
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

prod: run

# ── Run tests inside container ────────────────────────────────────────────────
test:
	$(RUNTIME) run --rm \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		--pids-limit=4096 \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:$(CURDIR)/target \
		-w $(CURDIR) \
		$(DEV_IMAGE) cargo test

# ── Check (fast compile check) inside container ───────────────────────────────
check:
	$(RUNTIME) run --rm \
		$(USERNS_FLAG) \
		$(USER_FLAG) \
		-v $(CURDIR):$(CURDIR)$(VOLUME_SUFFIX) \
		-v vimai-cargo-cache:/usr/local/cargo/registry \
		-v vimai-target-cache:$(CURDIR)/target \
		-w $(CURDIR) \
		$(DEV_IMAGE) cargo check
