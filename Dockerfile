# ── Stage 1: Common Rust base ─────────────────────────────────────────────────
FROM docker.io/library/rust:slim AS base

WORKDIR /build

RUN apt-get update \
    && apt-get upgrade -y \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        build-essential \
        pkg-config \
        libssl-dev \
        git \
        vim \
        procps \
        curl \
        less \
        python3 \
    && mkdir -p /tmp/vimai-home/.vimai \
    && chmod -R 0755 /tmp/vimai-home \
    # Symlink /home -> /var/home so host bind-mounts on Fedora/Silverblue/OSTree match container paths.
    && mkdir -p /var/home \
    && if [ -d /home ] && [ ! -L /home ]; then rm -rf /home && ln -s var/home /home; fi \
    && rm -rf /var/lib/apt/lists/*

# Cache dependencies by compiling a dummy project first
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && echo "fn main() {}" > src/main.rs \
    && touch src/lib.rs \
    && cargo build --locked \
    && rm -f src/main.rs src/lib.rs

# ── Stage 2: Dev (live-reload via cargo-watch) ────────────────────────────────
FROM base AS dev

COPY --from=ghcr.io/astral-sh/uv:latest /uv /uvx /usr/local/bin/

RUN cargo install cargo-watch \
    && apt-get update \
    && apt-get install -y --no-install-recommends nodejs npm \
    && npm install -g @playwright/mcp @upstash/context7-mcp \
    && UV_PYTHON_INSTALL_DIR=/opt/uv/python UV_TOOL_DIR=/opt/uv/tools UV_TOOL_BIN_DIR=/usr/local/bin \
        uv tool install specify-cli --from git+https://github.com/github/spec-kit.git \
    && chmod -R a+rX /opt/uv \
    && rm -rf /var/lib/apt/lists/*

# Source is bind-mounted at runtime; this CMD is the entrypoint for `make dev`
CMD ["cargo", "watch", "-c", "-w", "src", "-w", "vimai.toml", "-w", "Cargo.toml", "-x", "run"]

# ── Stage 3: Builder (release binary) ─────────────────────────────────────────
FROM base AS builder

COPY src ./src
COPY tests ./tests
COPY prompt.md ./prompt.md

RUN cargo build --release --locked

# ── Stage 4: Production (slim runtime image) ──────────────────────────────────
FROM docker.io/library/debian:stable-slim AS prod

ARG INSTALL_PLAYWRIGHT_BROWSERS=0

ENV DEBIAN_FRONTEND=noninteractive \
    TERM=xterm-256color \
    COLORTERM=truecolor \
    HOME=/tmp/vimai-home \
    PLAYWRIGHT_BROWSERS_PATH=/ms-playwright \
    VIMINIT="set autoread | set viminfo='100,<50,s10,h,n/tmp/vimai-home/.viminfo"

COPY --from=ghcr.io/astral-sh/uv:latest /uv /uvx /usr/local/bin/

RUN apt-get update \
    && apt-get upgrade -y \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        git \
        vim \
        bash \
        procps \
        curl \
        less \
        python3 \
        nodejs \
        npm \
        util-linux \
    && npm install -g @playwright/mcp @upstash/context7-mcp \
    && UV_PYTHON_INSTALL_DIR=/opt/uv/python UV_TOOL_DIR=/opt/uv/tools UV_TOOL_BIN_DIR=/usr/local/bin \
        uv tool install specify-cli --from git+https://github.com/github/spec-kit.git \
    && chmod -R a+rX /opt/uv \
    && if [ "$INSTALL_PLAYWRIGHT_BROWSERS" = "1" ]; then \
        mkdir -p "$PLAYWRIGHT_BROWSERS_PATH" \
        && npx --yes playwright install --with-deps chromium \
        && chmod -R a+rX "$PLAYWRIGHT_BROWSERS_PATH"; \
    fi \
    && groupadd --system vimai \
    && useradd --system --gid vimai --create-home --home-dir /var/home/vimai --shell /usr/sbin/nologin vimai \
    && mkdir -p /tmp/vimai-home/.vimai \
    && chmod -R 0755 /tmp/vimai-home \
    # Symlink /home -> /var/home so host bind-mounts on Fedora/Silverblue/OSTree match container paths.
    && mkdir -p /var/home \
    && if [ -d /home ] && [ ! -L /home ]; then rm -rf /home && ln -s var/home /home; fi \
    && mkdir -p /workspace \
    && chmod 0755 /workspace \
    && chown -R vimai:vimai /tmp/vimai-home /workspace /var/home/vimai \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /build/target/release/vimai /usr/local/bin/vimai
COPY vimai.toml /usr/local/share/vimai/
COPY vimai.toml /etc/vimai/vimai.toml
COPY vimai.toml /tmp/vimai-home/.vimai/vimai.toml
COPY prompt.md /usr/local/share/vimai/prompt.md
COPY prompt.md /etc/vimai/prompt.md
COPY prompt.md /tmp/vimai-home/.vimai/prompt.md

WORKDIR /workspace

USER vimai

CMD ["vimai"]
