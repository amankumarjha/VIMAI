# VIMAI

> **High-Performance Terminal Multiplexer, Embedded Editor, DAG Flow Canvas & Accessible TUI in Rust**

[![Rust](https://img.shields.io/badge/rust-2021%20edition-orange.svg)](https://www.rust-lang.org/)
[![Container](https://img.shields.io/badge/container-Podman%20%2F%20Docker-blue.svg)](https://podman.io/)
[![Terminal UI](https://img.shields.io/badge/tui-Ratatui%20%2B%20Crossterm-green.svg)](https://ratatui.rs/)
[![Version](https://img.shields.io/badge/version-1.0.0-purple.svg)](Cargo.toml)

**VIMAI** is a modal-driven terminal multiplexer and integrated workspace manager built with [Ratatui](https://ratatui.rs/), [Crossterm](https://github.com/crossterm-rs/crossterm), [portable-pty](https://github.com/wez/wezterm/tree/main/pty), and [vt100](https://docs.rs/vt100). It embeds **Vim**, **Neovim**, or **Vi** alongside split terminal panes, a 7-plugin sidebar host, an interactive **Flow Canvas** (with static **Flow Graph**, custom `flows/*.json`, and default DAG modes), responsive viewport layouts (mobile, standard, ultrawide), Claude-compatible extensions (agents, skills, hooks, `.mcp.json`), live Git integration (with optional `curl`-based AI commit message generation), Linux `inotify` file watching, automatic Vim swap file cleanup, and **WCAG 2.1/2.2** accessibility modes.

---

## Table of Contents

- [Features](#features)
- [Architecture & Layout](#architecture--layout)
- [CLI Flags](#cli-flags)
- [Container Runtime & Makefile Guide](#container-runtime--makefile-guide)
- [Quick Start](#quick-start)
- [Sidebar Plugins](#sidebar-plugins)
- [Flow Canvas (DAG Workflow Editor)](#flow-canvas-dag-workflow-editor)
- [Flow Graph (Static Code Graph)](#flow-graph-static-code-graph)
- [Claude-Compatible Extensions](#claude-compatible-extensions)
- [Accessibility (WCAG 2.1/2.2)](#accessibility-wcag-2122)
- [Core Subsystems](#core-subsystems)
- [Configuration (`vimai.toml`)](#configuration-vimaitoml)
- [Keyboard Shortcuts & Navigation](#keyboard-shortcuts--navigation)
- [Codebase Structure](#codebase-structure)
- [Running Tests](#running-tests)
- [License](#license)

---

## Features

- **Native Rust TUI & PTY Multiplexer**: Asynchronous PTY management (`portable-pty`) with VT100 screen parsing (`vt100`) and Ratatui rendering.
- **Embedded Editor Host**: Runs Vim / Neovim / Vi inside the primary pane with Linux child-process detection (`/proc/<pid>/task/<pid>/children`), insert-mode detection, cursor-shape sync, and `vimdiff` multi-file comparison.
- **Dynamic Binary Split Trees & Tab Groups**: Horizontal/vertical splits, interactive resizing, pane expand/maximize (`Alt+z`), and multi-tab pane groups.
- **7 Built-In Sidebar Plugins**: File Explorer, Search, File Search, Git, AI Coder (default in `vimai.toml`), Layout, and Command Palette.
- **Interactive Flow Canvas & Static Flow Graph**: Visual terminal canvas supporting three modes—`FlowGraph` (default on startup when `flowgraph/graph.json` exists), `Custom` (`flows/*.json`), and `DefaultDag`—for inspecting codebase links or building, dragging, linking, zooming, saving, and running workflows with `Task`, `If` (`Condition`), and collapsible `Loop` cards.
- **Responsive Viewport Layouts**: Adapts pane layout, status bar, modals/popups, and the generated `flowgraph/index.html` viewer across mobile (`<= 71` cols), standard (`72–219` cols), and ultrawide (`>= 220` cols) terminals.
- **Claude-Compatible Extensions**: Discovers built-in and `.claude/agents/*.md` subagents, `.claude/skills/` & `.agents/skills/` skills, `.claude/settings.json` / `.claude/settings.local.json` lifecycle hooks, and `.mcp.json` stdio MCP servers.
- **Live Git & Optional AI Commits**: Multi-repo workspace switching, staging/unstaging, branch checkout/creation, push (with `--set-upstream origin <branch>` fallback), and optional live OpenAI-compatible commit message generation via `curl`.
- **Inotify Live File Watcher**: Linux `inotify` tracking for external edits and atomic renames with silent `:checktime` reloads while protecting dirty/modified buffers.
- **Automated Vim Swap File Cleanup**: Cleans stale `.swp`/`.swo`/`.swn`/`.viminfo.tmp` files across workspace and standard swap directories while protecting dirty active buffers.
- **WCAG 2.1/2.2 Accessibility**: High-contrast mode (`>= 7:1`), screen-reader plain headers and semantic roles, reduced-motion mode, landmark skipping (`F6`), live status region, terminal bell alerts, and OSC 9/777 notifications.
- **Containerized Workflow**: Multi-stage `Dockerfile` (`base`, `dev`, `builder`, `prod`), Compose configs (`dev`, `uat`, `prod`), and Podman/Docker-aware `Makefile`.

---

## Architecture & Layout

VIMAI divides the terminal screen into four regions:

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ [ICONS]  📁  🔍  📄  🌿  🤖  🪟  ⚙️                                               │
├──────────────┬───────────────────────────────────────────────────────────────────┤
│ * NAV-AICoder│ [* 1: main.rs] [+]                                                │
│              │                                                                   │
│ ▸ Flows      │   1  use anyhow::Result;                                          │
│   Summarize  │   2  use crossterm::event::{self, Event, KeyCode};                │
│   Explain    │   3                                                               │
│   Add Tests  │   4  fn main() -> Result<()> {                                    │
│   Ask Copilot│   5      // Primary Pane: Editor or Flow Canvas                   │
│              │   6  }                                                            │
│              ├───────────────────────────────────────────────────────────────────┤
│              │ [1: TERMINAL] [+]                                                 │
│              │ $ git status                                                      │
├──────────────┴───────────────────────────────────────────────────────────────────┤
│ VIMAI  File Search alt+e | Search alt+f | Split alt+v,h | Help alt+m             │
└──────────────────────────────────────────────────────────────────────────────────┘
```

1. **ICONS Panel (Top-Left)**: Plugin switcher for all 7 sidebar plugins (`sidebarNav` / `0`).
2. **NAV Sidebar (Bottom-Left)**: Active sidebar plugin panel (`sidebar` / `1`). Can be collapsed/expanded via `Alt+z` when focused.
3. **Panes Area (Right)**: Binary split tree of pane groups:
   - **Primary Pane (`2`)**: Embedded Vim/Neovim editor, or the interactive **Flow Canvas** (`FlowGraph`, `Custom`, or `DefaultDag` mode) when activated.
   - **Secondary Pane (`3`)**: Interactive shell/terminal pane (optional; `pane3_right_bottom` is `""` by default in `vimai.toml`, and it can be hidden/restored in Flow mode via `Alt+z`).
   - **Additional Panes (`4+`)**: Added via vertical (`Alt+v`) or horizontal (`Alt+h`) splits, or new tabs (`Alt+t`).
4. **Status Bar (Bottom Row)**: Displays width-adaptive keybinding hints, feedback messages, pending chords, and live accessibility announcements.

### Responsive Viewport Breakpoints

Defined via `ViewportClass` in [src/app/labels/routing.rs](src/app/labels/routing.rs) and applied across layout, status bar ([src/app/labels/status.rs](src/app/labels/status.rs)), help modals, and popups:

| Class | Terminal Width | Layout & Status Bar |
|---|---|---|
| `Mobile` | `<= 71` cols | Stacked vertically (`ICONS` top, `NAV` middle, panes bottom); compact status bar (`Pal`, `Help`, `Quit`). |
| `Standard` | `72–219` cols | Horizontal split (`sidebar_width_percent`, clamped `10–50%`); standard status bar shortcuts. |
| `Ultrawide` | `>= 220` cols | Horizontal split with capped sidebar column width (up to 44 or 72 cols depending on percentage); extended status bar adds `Palette`, `Save`, and `A11y`. |

The standalone HTML viewer (`flowgraph/index.html`) also adapts via `@media (max-width: 760px)` and `@media (min-width: 2200px)` rules.

---

## CLI Flags

Defined in [src/main.rs](src/main.rs):

| Flag | Description |
|---|---|
| `--accessible`, `--a11y` | Enable accessibility roles and live status region |
| `--high-contrast`, `--hc` | Enable WCAG AAA (`>= 7:1`) high-contrast palette |
| `--screen-reader`, `--sr` | Enable screen-reader plain headers and landmarks |
| `--reduced-motion`, `--rm` | Pause animated Flow Canvas pulses |
| `--flowgraph` | Generate `flowgraph/graph.json` and `flowgraph/index.html` and exit |
| `--sandbox` | Run full VIMAI inside the isolated container (`workspace` only, no `$HOME`, `--network=none` by default) |
| `--sandbox-exec` | Run native editor on host while executing repo-local hooks & `Program` cards in the container sandbox |
| `--restricted` | Run native editor while blocking repo-local shell hooks, MCP tools, and `Program` cards |
| `--trust` | Trust the current workspace for this session (without persisting to user config) |
| `--help-accessibility`, `--a11y-help` | Print the full accessibility & WCAG guide and exit |
| `-v`, `--version` | Print `VIMAI v1.0.0 (Rust)` and exit |
| `-h`, `--help` | Print CLI help and exit |

On startup (after handling informational flags), VIMAI calls `kill_existing_vimai_instances(&cwd)` to enforce a single instance per workspace and runs `git config --global --add safe.directory '*'` and `git config --global diff.tool vimdiff`.

---

## Container Runtime & Makefile Guide

The `Makefile` automatically detects **Podman** (preferred on Linux, adding `--userns=keep-id`, `:z`, and `--security-opt label=disable`) or **Docker**, and runs containers using your host UID/GID.

### Prerequisites

- **Container Engine**: [Podman](https://podman.io/) or [Docker](https://www.docker.com/).
- No local Rust installation is required when building/running through `Makefile` targets.

### Host UID/GID Mapping for Compose

Docker Compose files use `user: "${VIMAI_UID:-1000}:${VIMAI_GID:-1000}"`. If your host UID/GID is not `1000:1000`, export both variables before running Compose:

```bash
export VIMAI_UID="$(id -u)"
export VIMAI_GID="$(id -g)"
docker compose -f docker-compose.dev.yml up
```

### Makefile Targets

| Target | Description |
|---|---|
| `make build-native` | Builds the native release binary on the host (`cargo build --release`). |
| `make run` | Runs the native binary directly on the host (`cargo run --release`). |
| `make install` | Installs the native `vimai` binary via `cargo install --path . --locked`. |
| `make sandbox-build` | Builds the isolated sandbox container image (`vimai:sandbox`, `--target prod`). |
| `make sandbox` | Launches VIMAI inside the isolated container: mounts **only** `$(CURDIR)` (no `$HOME` mount), uses `--network=$(SANDBOX_NETWORK)` (default `none`, never `host`), matches UID/GID with `--userns=keep-id`, and sets `VIMAI_SANDBOX=1`. |
| `make sandbox-shell` | Opens an interactive `bash` shell inside the isolated sandbox container. |
| `make build` | Builds the slim production image (`vimai:prod`, `--target prod`), passing `INSTALL_PLAYWRIGHT_BROWSERS` (default `0`). |
| `make dev` / `make prod` | Runs `clean-prod` and `build`, then launches `vimai:prod` (`vimai-prod`) interactively with host networking, UID/GID mapping, optional `OPENAI_*` env vars, and workspace/home bind-mounts. |
| `make dev-build` | Builds the dev image (`vimai-dev-env`, `--target dev`), which includes `cargo-watch`, Node.js/npm, `@fission-ai/openspec`, and `@playwright/mcp`. |
| `make shell` | Depends on `dev-build`; opens an interactive `bash` shell inside `vimai-dev-env` with cached Cargo registry and target volumes (where you can run `cargo watch` manually if desired). |
| `make test` | Depends on `dev-build`; runs `cargo test` inside `vimai-dev-env` with `--pids-limit=4096`. |
| `make check` | Depends on `dev-build`; runs `cargo check` inside `vimai-dev-env` using cached Cargo volumes. |
| `make clean-prod` | Removes any existing `vimai-prod` container. |
| `make clean` | Runs `clean-prod` and prunes dangling container images. |

### Dockerfile Stages

[Dockerfile](Dockerfile) has 4 stages:
1. `base` (`rust:slim`): System build/runtime deps (`git`, `vim`, `procps`, `curl`, `less`, `python3`) and pre-cached Cargo dependencies.
2. `dev`: Installs `cargo-watch`, `nodejs`, `npm`, `@fission-ai/openspec`, and `@playwright/mcp`, and defines a live-reload `CMD` watching `src`, `vimai.toml`, and `Cargo.toml`.
3. `builder`: Copies `src/`, `tests/`, and `prompt.md` and builds the release binary.
4. `prod` (`debian:trixie-slim`): Installs runtime tools (including `bash`, `util-linux`, `nodejs`, `npm`, `@fission-ai/openspec`, `@playwright/mcp`, and Chromium when `INSTALL_PLAYWRIGHT_BROWSERS=1`), copies the release binary to `/usr/local/bin/vimai`, copies `vimai.toml` and `prompt.md` into `/usr/local/share/vimai/`, `/etc/vimai/`, and `/tmp/vimai-home/.vimai/`, and runs `vimai` as system user `vimai`.

### Docker Compose Environments

All four main Compose files use Podman-oriented settings (`userns_mode: keep-id`, `:z` volume suffix, `label=disable`) and set `HOME=/tmp/vimai-home`:
- `docker-compose.yml`: Targets `dev` stage (image `vimai:dev`, container `vimai-dev`, host networking, Cargo cache volumes, runs `cargo watch`).
- `docker-compose.dev.yml`: Same as above plus `VIMAI_WORKSPACE_NAME`.
- `docker-compose.uat.yml`: Targets `prod` stage (image `vimai:uat`, container `vimai-uat`, plus `VIMAI_WORKSPACE_NAME`).
- `docker-compose.prod.yml`: Targets `prod` stage (image `vimai:prod`, container `vimai-prod`, plus `VIMAI_WORKSPACE_NAME`).
- `docker-compose.sandbox.yml`: **Strict isolation profile** (`target: prod`, `image: vimai:sandbox`, `network_mode: none` unless `VIMAI_SANDBOX_NETWORK` is overridden, `pids_limit: 512`, mounts **only** the workspace folder with no `$HOME` mount, sets `VIMAI_SANDBOX=1`).

### Workspace Trust & Sandboxing (Normal vs Untrusted Mode)

- **Day-to-day (Normal mode):** Run `vimai` natively on the host (`make install` or `cargo run --release`). When opening a workspace containing executable repo-local files (`.claude/settings*.json` shell hooks, `.mcp.json` servers, `flows/*.json` `Program` cards, or non-builtin `vimai.toml` `[hooks].post_prompt`), VIMAI starts in **Restricted** mode and displays a **Workspace Trust** dialog ([src/trust.rs](src/trust.rs), [src/app/popups/trust.rs](src/app/popups/trust.rs)):
  1. **`1` / `t` (Trust):** Persists the canonical workspace path in `$XDG_CONFIG_HOME/vimai/trusted_workspaces.json` (outside the repository) and enables native execution.
  2. **`2` / `s` (Sandbox):** Keeps the editor native while running repo-local shell hooks and `Program` cards inside `podman`/`docker` (`--network=none`, workspace-only bind mount, no `$HOME`, `--userns=keep-id`, `VIMAI_SANDBOX=1`).
  3. **`3` / `d` / `Esc` (Restricted):** Blocks repo-local shell hooks, MCP tools, and `Program` cards for the session while keeping editing, Explorer, Search, Git, and `builtin:flowgraph` working.
- **Full Sandbox mode:** Run `make sandbox`, `vimai --sandbox`, or `docker compose -f docker-compose.sandbox.yml up` to isolate the entire TUI inside a container (`VIMAI_SANDBOX_NETWORK` defaults to `none` and rejects `host`).
- Trust can be updated anytime via the Command Palette (`Workspace: Trust`, `Workspace: Sandbox Exec`, `Workspace: Revoke Trust`).

---

## Quick Start

### Via Makefile (Recommended)

```bash
git clone https://github.com/your-username/VIMAI.git
cd VIMAI

# Build and run the container image
make dev

# Or drop into the dev shell (includes cargo-watch)
make shell
```

### Natively with Cargo

```bash
# Fast compilation check
cargo check

# Run test suite
cargo test

# Build and launch
cargo run --release
```

---

## Sidebar Plugins

`SidebarHost` ([src/plugins/host.rs](src/plugins/host.rs)) registers **7 built-in sidebar plugins** in the following order. In the shipped [vimai.toml](vimai.toml), `pane1_left` and `sidebar_default` are set to `"aicoder"`.

### 1. File Explorer (`explorer`) — `Ctrl+Shift+E` / `Alt+Shift+E`
- Multi-root hierarchical tree backed by Linux `inotify` tracking and Git status coloring.
- Supports deleted-file preview without restoring files or dirtying Git status.
- Multi-file selection (`Space` on files, `Shift+Up`/`Shift+Down`) and side-by-side comparison with `vimdiff` (`c`).
- Auto-incrementing file creation (`n`, also opens the file) and directory creation (`d`), rename (`F2`), and delete with restore history (`Delete`).

### 2. Search (`search`) — `Ctrl+Shift+F` / `Alt+F` / `Alt+Shift+F`
- Workspace-wide literal search and replace across all roots (uses `regex::escape`, walking up to depth 10 and skipping `.git`, `node_modules`, `target`, `dist`; capped at 300 results).
- Case-insensitive (default on; toggle with `Alt+c` / `Alt+i` or click) and whole-word (toggle with `Alt+w` or click) flags.
- `Ctrl+u` clears the active query or replacement field; `Enter` runs search, executes replace across workspace files (`regex::NoExpand`), or opens the selected match at its exact line.

### 3. File Search (`file_search`) — `Ctrl+E` / `Alt+E`
- Walks workspace roots up to depth 10 (skipping `.git`, `node_modules`, `target`, `dist`; includes dotfiles) and performs case-insensitive substring matching, returning up to 100 matching files.
- Press `Enter` to open the selected file in the editor pane.

### 4. Git (`git`)
- Multi-repo workspace aware: switches active repository across multiple workspace roots.
- Displays current branch and staged/unstaged entries; auto-refreshes via `.git/index` and `.git/HEAD` mtime/content polling.
- Actions:
  1. **Stage All** (`git add -A`)
  2. **Unstage All** (`git reset`)
  3. **Commit**: When staged changes exist and an OpenAI-compatible endpoint is configured (via `[explorer.ai_commit]` plus `OPENAI_BASE_URL` / `OPENAI_API_KEY` / `OPENAI_MODEL` in `.env`, `env.dev`, `.vimai/.env`, or environment), calls `${OPENAI_BASE_URL}/chat/completions` via `curl` to generate a commit message and commit; otherwise falls back to interactive manual commit message input.
  4. **Checkout Existing Branch** (filterable branch picker)
  5. **Create & Checkout New Branch**
  6. **Push** (retries with `git push --set-upstream origin <branch>` when no upstream exists)
- Selecting a changed file opens it in the editor pane.

### 5. AI Coder (`aicoder`) — `Ctrl+Shift+A` / `Alt+A` / `Alt+Shift+A` *(Default Sidebar)*
Provides prompt-driven coding sections and manages saved **Flow Canvas** workflows ([src/plugins/aicoder/](src/plugins/aicoder/)):
- Menu items and quick keys:
  - **`1` — Flows Header (`AddFlow`)**: Expand/collapse saved flows (`Space`), create new flow (`N`), switch/cycle flows (`F`), rename (`F2`/`F3`/`R`), open/edit on the Flow Canvas (opens `FlowGraph` when `flowgraph/graph.json` exists, otherwise the custom flow canvas), and run the graph (`r`).
  - **`2` — Summarize**: Generates a summary using the `Summarize` prompt from `prompt.md`.
  - **`3` — Explain**: Generates a step-by-step explanation using the `Explain` prompt from `prompt.md`.
  - **`4` — Add Missing Unit Tests**: Generates unit test suggestions using the `Unit Tests` prompt from `prompt.md`.
  - **`5` — Ask Copilot**: Opens multi-turn prompt input (`Enter` to submit, `Esc` to cancel; `i`/`a` starts editing when Ask is active).
- Session controls: `c` or `Ctrl+l` clears multi-turn session history.
- Hooks: Runs `UserPromptSubmit` (when async I/O is enabled; can block or inject `additionalContext`) and triggers configured `[hooks].post_prompt` plus `.claude/settings.json` `Stop` hooks afterward (on completion for async flows).
- Prompt templates are loaded from `./prompt.md` ([prompt.md](prompt.md)) via `PromptBook` (falling back to a compile-time embedded copy).
- The repository also contains `AddFeatureWorkflow` (`src/plugins/aicoder/add_feature/`), a 3-session / 4-stage pipeline matching the stages in `prompt.md`.

> **Note on AI Backend:** Unlike the Git plugin's optional live `curl` commit-message call, `AiCoderPlugin` currently uses `DummyOpenAiClient` ([src/plugins/aicoder/openai/mod.rs](src/plugins/aicoder/openai/mod.rs)) — `Cargo.toml` includes no HTTP client crate, so it builds OpenAI-shaped `ChatCompletionRequest` payloads and returns local mocked responses.

### 6. Layout (`layout`)
Press `1`–`9` (or click / `Enter`) to run layout actions:
1. `Split Pane Vertically` (`Alt+v`)
2. `Split Pane Horizontally` (`Alt+h`)
3. `Close Pane` (`Alt+w` / `Ctrl+w`)
4. `New Tab` (`Alt+t`)
5. `Increase Pane Width` (`Alt+Right`)
6. `Decrease Pane Width` (`Alt+Left`)
7. `Increase Pane Height` (`Alt+Up`)
8. `Decrease Pane Height` (`Alt+Down`)
9. `Reset Layout` (`Alt+r`)

### 7. Command Palette (`command_palette`) — `Alt+P` / `Ctrl+Shift+P`
Central launcher exposing 32 commands:
- Open File, Open Dir, Add Folder to Workspace, Remove Folder from Workspace, Open Workspace, Open New Window
- Rename File, Rename Folder, New File, New Folder, Delete, Restore Deleted
- Save Workspace (prompts for workspace name)
- Accessibility Help & WCAG Guide (`F1`), Toggle Accessibility Mode, Toggle High Contrast (WCAG AAA), Toggle Screen Reader Mode
- Open Flow Graph / DAG *(loads or generates `flowgraph/graph.json` and opens `FlowGraph` mode)*
- One-click terminal launchers: OpenSpec (`Init`, `List`, `Validate`), Playwright MCP (`Start`, also configured in `.mcp.json`), and Ponytail (`Install` skill via `npx`)
- Flow Graph: `Open Canvas`, `Rebuild`, and `Serve HTML` (`127.0.0.1:8765`, serving `flowgraph/graph.json` + standalone `flowgraph/index.html`, auto-updated via `[hooks].post_prompt = ["builtin:flowgraph"]` after AI Coder prompts)
- Claude-compatible extensions: `Agents: List` (built-in + `.claude/agents/*.md`), `Skills: List` (`.claude/skills/` & `.agents/skills/`), and `MCP: List Servers` (`.mcp.json`), displayed in the status bar
- Workspace trust controls: `Workspace: Trust`, `Workspace: Sandbox Exec`, and `Workspace: Revoke Trust`

---

## Flow Canvas (DAG Workflow Editor)

The Flow Canvas ([src/flow_canvas/](src/flow_canvas/), [src/app/flow_mode.rs](src/app/flow_mode.rs)) turns the primary pane into an interactive node-and-edge workflow editor with three modes (`FlowCanvasMode`):
- **`FlowGraph`** *(default on startup when `flowgraph/graph.json` exists and `aicoder` is active)*: Displays the statically analyzed workspace code graph. Selecting a card shows a one-line node summary in the status bar, pressing `Enter` closes the canvas and opens that node's underlying file in the editor, and `reload_flow_graph_canvas` preserves `selected_card_id`, `scroll_x`, and `scroll_y`.
- **`Custom`**: Editable, autosaved workflows stored under `flows/flow_<timestamp>.json`.
- **`DefaultDag`**: Built-in preview DAG fallback when no `flowgraph/graph.json` exists.

### Card Types & Execution
- **Card kinds (`CardKind`)**: `Task`, `Condition` (`[IF]`), and collapsible `Loop` (`[LOOP]`) containers holding nested inner cards.
- **Payload kinds (`CardPayloadKind`)**: `Prompt` (executed via `DummyOpenAiClient`) or `Program` (executed via `src/plugins/aicoder/custom_flow/runner.rs`).
- **Execution kinds (`ExecutionKind`)**: `Sequential` and `Parallel`.
- **Program runner**: Executes general commands via `sh -c`. For bare file paths or `Run <file...>`, launches `.py` (`python3`/`python`), `.js`/`.mjs`/`.cjs` (`node`/`bun`/`deno`), `.ts`/`.tsx`/`.jsx` (`bun`/`npx tsx`/`deno run`/`ts-node`), and `.sh`/`.bash` (`bash`/`sh`). Condition cards treat output containing `false`/`failed`/`error`, `"0"`, or `"no"` as falsy, and `true`/`pass`/`success`/`yes`/`"1"` (or non-empty output) as truthy.
- **Persistence**: Custom flows autosave as pretty-printed JSON under `flows/` in the workspace root (`SavedFlowData`: `name`, `created_at_utc`, `updated_at_utc`, `cards`, `edges`). Empty flows are removed automatically.

### Flow Canvas Controls

| Key / Input | Action |
|---|---|
| Arrow keys / `Tab` / `Shift+Tab` | Move card selection spatially or cycle cards |
| `Space` | Grab selected card (arrow keys move; `Shift+Arrow` moves by 3; `Space`/`Enter` drops) |
| `Enter` | Drop grabbed card, or run selected card |
| `r` | Run the entire flow pipeline |
| `n` | Add a new card (or inner card when inside a Loop) |
| `m` | Add an inner card to the selected Loop |
| `N` / `F` | Create a new flow / cycle saved flows |
| `D` / `Shift+D` | Delete current flow |
| `l` / `c` | Start linking popup or auto-link from selected card |
| `u` / `d` | Unlink right-side connections from selected card |
| `e` / `E` | Edit card prompt/file (`Tab` cycles attached files/toggles; `Enter` saves) |
| `F2` | Rename selected card |
| `F3` / `Shift+F2` | Rename current flow |
| `k` | Cycle card kind (`Task` → `If` → `Loop`) |
| `f` | Set selected card to `Loop` (or add a new Loop card) |
| `i` / `o` | Set selected card to `If` / `Condition` (or add one) |
| `t` | Toggle card payload (`Prompt` ↔ `Program`) |
| `C` | Toggle card cron schedule |
| `a` | Auto-rearrange cards in topological layers |
| `x` / `Delete` | Delete selected card |
| `Alt+z` | Collapse/expand selected Loop (or toggle terminal pane in Flow mode) |
| `+`/`=`/`]`, `-`/`_`/`[`, `0` | Zoom in, zoom out, reset zoom |
| `Esc` | Cancel drag/edit/rename/link or deselect card |

Mouse interactions: click cards to select, click selected card header to rename, double-click card to edit, click Loop toggle to collapse/expand, drag cards/scrollbars, drag from output port to target card to link, click toolbar/card-bar buttons, or click blank canvas to deselect.

---

## Flow Graph (Static Code Graph)

Implemented in [src/flowgraph/mod.rs](src/flowgraph/mod.rs) and [src/flowgraph/html.rs](src/flowgraph/html.rs), invoked via `vimai --flowgraph`, the Command Palette (`Flow Graph: Rebuild` / `Open Canvas` / `Serve HTML`), or the default `[hooks].post_prompt = ["builtin:flowgraph"]` hook:
- Scans workspace `.rs`, `.py`, `.js`/`.mjs`/`.cjs`/`.jsx`, `.ts`/`.tsx`, and `.go` files for functions, variables, types, imports, and entry/exit indicators.
- Builds import edges plus symbol-reference edges for uniquely defined non-generic symbols.
- Writes `flowgraph/graph.json` and a zero-CDN responsive HTML viewer at `flowgraph/index.html` (with search, entrypoint/exitpoint filtering, zoom/pan, fit/reset, and node inspector).
- On the TUI Flow Canvas, `FlowGraph::to_flow_canvas` ranks and displays up to `40` nodes (`MAX_CANVAS_NODES`).

---

## Claude-Compatible Extensions

- **Agents & Skills** ([src/agents.rs](src/agents.rs)): Discovers built-in agents (`explore`, `reviewer`, `tester`) plus custom frontmatter markdown definitions under `.claude/agents/*.md` (repo includes [.claude/agents/reviewer.md](.claude/agents/reviewer.md)), and skills under `.claude/skills/*/SKILL.md` and `.agents/skills/*/SKILL.md`. `run_subagent` wraps execution in `SubagentStart` / `SubagentStop` hooks (currently formats a structured stub output rather than calling an LLM).
- **Hooks** ([src/hooks.rs](src/hooks.rs), [src/hooks/runner.rs](src/hooks/runner.rs)): Loads `.claude/settings.json` and `.claude/settings.local.json` for `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `SubagentStart`, and `SubagentStop`. Supports `builtin:flowgraph`, regex/pipe `matcher` filters, exit code `2` or JSON deny/block responses, `updatedInput`, and `additionalContext`. The repo's [.claude/settings.json](.claude/settings.json) invokes `vimai --flowgraph` (falling back to `./target/release/vimai` or `./target/debug/vimai`) on `PostToolUse` (`Edit|Write|MultiEdit`) and `Stop`.
- **MCP Client** ([src/mcp_config.rs](src/mcp_config.rs), [.mcp.json](.mcp.json)): Reads `mcpServers` from `.mcp.json` and provides stdio JSON-RPC helpers with a 30s request timeout (`list_mcp_tools`, `call_mcp_tool_with_hooks` wrapped in `PreToolUse`/`PostToolUse` hooks). The shipped `.mcp.json` configures `@playwright/mcp@latest --headless`.

---

## Accessibility (WCAG 2.1/2.2)

Implemented in [src/app/accessibility.rs](src/app/accessibility.rs), [src/app/popups/accessibility.rs](src/app/popups/accessibility.rs), and [src/ui/contrast.rs](src/ui/contrast.rs):

- **High-Contrast Mode** (`Alt+F2` / `--high-contrast`): Pure white on black with bright yellow focus indicators (`>= 7:1` WCAG AAA contrast) across panels, modals, and Flow Canvas.
- **Screen-Reader Mode** (`Alt+F3` / `--screen-reader`): Plain headers and semantic roles (`[LANDMARK]`, `[DIALOG]`, `[BUTTON]`, `[CARD]`) without noisy box-drawing/dot-grid clutter.
- **Accessibility Mode** (`Alt+F1` / `--accessible`): Enables semantic UI roles and visible WCAG 4.1.3 live status region (`[STATUS]` / `[ALERT]`).
- **Reduced-Motion Mode** (`Alt+F4` / `--reduced-motion`): Pauses animated Flow Canvas pulses.
- **Bypass Blocks (`F6`)**: Cycles major landmarks (`Sidebar` → `Primary Pane` → `Terminal`).
- **Auditory / Terminal Notifications**: Terminal bell (`\x07`) and OSC 9 / OSC 777 notifications when enabled in `[accessibility]`.
- **In-App Guide (`F1` / `Alt+?`)**: Opens the scrollable Accessibility & WCAG Help Guide modal.

---

## Core Subsystems

### Linux Inotify File Watcher & Silent Auto-Reload ([src/watcher.rs](src/watcher.rs))
- Uses Linux `inotify_init1(IN_NONBLOCK | IN_CLOEXEC)` on the active file and its parent directory plus mtime/size tracking.
- Silently issues `:checktime` when an unmodified file changes on disk, while deferring reload if the Vim buffer has unsaved edits.

### Automatic Swap File Cleanup ([src/swap_file.rs](src/swap_file.rs))
- Detects `.swp`, `.swo`, `.swn`, `.sw*`, and `.viminfo.tmp`/`.viminf*.tmp` files and cleans stale temp/swap files when switching files, skipping swap files belonging to a modified active file.

### Cursor Styling & Mode Detection ([src/app/editor/probe.rs](src/app/editor/probe.rs))
- Inspects the bottom 2 rows of the embedded editor's `vt100` screen for `-- INSERT`.
- Switches the terminal cursor to `BlinkingBar` in Insert mode and `SteadyBlock` in Normal mode (or other focused panes).

### Workspace State Persistence ([src/state.rs](src/state.rs))
- Saves and loads `.vimai-state.json` (triggered via `Alt+s` or Command Palette; auto-load controlled by `[state].load_state_file`, default `false`).
- Persisted fields: `layout`, `panes`, `focused`, `active_view`, `workspace_roots`, `workspace_name`, and `sidebar_width_percent`.

---

## Configuration (`vimai.toml`)

### Load Precedence ([src/config/loader.rs](src/config/loader.rs))
Starting from `Config::default()`, TOML tables are **deep-merged** (`merge_toml_values`) in order:
1. First existing of `/etc/vimai/vimai.toml` or `/usr/local/share/vimai/vimai.toml`
2. `~/.vimai/vimai.toml` (if it exists)
3. Workspace `vimai.toml` (if it exists)

### Environment Variable Interpolation
`ConfigManager::load_env_bindings` reads `env.dev`, `.env`, and `.vimai/.env` in the workspace directory (with process environment variables as fallback) and expands placeholders in `commands.pane1_left`, `commands.pane2_right_top`, `commands.pane3_right_bottom`, and `explorer.ai_commit.model` (plus `${base_shortcut}` across shortcut lists):
- `${env:VAR_NAME:-fallback_value}`
- `{{VAR_NAME}}`
- `${VAR_NAME}`
- `$VAR_NAME`
- `${base_shortcut}` (expands in shortcut lists)

### Shipped Defaults Summary ([vimai.toml](vimai.toml))

```toml
[commands]
pane1_left = "aicoder"
pane2_right_top = "${managed_vim_command}"
pane3_right_bottom = ""
sidebar_default = "aicoder"

[shortcuts]
base_shortcut = "alt"
# Includes pane/tab, navigation, view, editor, accessibility, and toggle_pane_expand bindings

[explorer]
show_second_explorer_toggle = true
swap_file_action = "delete" # "delete" | "edit_anyway" | "recover" | "read_only"

[explorer.ai_commit]
model = "${env:OPENAI_MODEL:-gpt-4o}"
use_thinking_model = false
timeout_secs = 300

[state]
load_state_file = false

[accessibility]
enabled = false
high_contrast = false
screen_reader_mode = false
reduced_motion = false
show_roles = true
audio_alerts = true
status_announcements = true

[hooks]
post_prompt = ["builtin:flowgraph"]
```

[vimai.toml](vimai.toml) also defines `[explorer.commands]`, `[explorer.shortcuts]`, `[search.flags]`, `[search.commands]`, `[git.commands]`, `[file_search.commands]`, `[neovim]` / `[vim]` language presets (`javascript`, `typescript`), `[git]`, and `[workspace]`.

---

## Keyboard Shortcuts & Navigation

Default `base_shortcut` is `alt`.

### Global Hotkeys

| Shortcut | Action |
|---|---|
| `Alt+p` / `Ctrl+Shift+P` | Open Command Palette |
| `Alt+e` / `Ctrl+E` | Open File Search |
| `Alt+f` / `Alt+Shift+F` / `Ctrl+Shift+F` | Open Workspace Search |
| `Alt+Shift+E` / `Ctrl+Shift+E` | Open File Explorer |
| `Alt+a` / `Alt+Shift+A` / `Ctrl+Shift+A` | Open AI Coder |
| `Ctrl+O` | Open File popup |
| `Ctrl+K Ctrl+O` | Open Folder popup (two-key chord) |
| `Ctrl+N` | Open new tab in editor |
| `Ctrl+S` | Save active file in editor (`:w`) |
| `F2` | Rename selected file/dir (or card/flow when Flow Canvas or AI Coder is active) |
| `Alt+m` | Toggle Shortcuts Help overlay |
| `Alt+s` | Save workspace state (`.vimai-state.json`) |
| `Alt+q` | Quit VIMAI |
| `F1` / `Alt+?` | Toggle Accessibility & WCAG Help guide |
| `Alt+F1` | Toggle Accessibility Mode |
| `Alt+F2` | Toggle High-Contrast Mode (WCAG AAA) |
| `Alt+F3` | Toggle Screen-Reader Mode |
| `Alt+F4` | Toggle Reduced-Motion Mode |
| `F6` | Skip to main content / cycle landmarks |

### Pane & Window Management

| Shortcut | Action |
|---|---|
| `Tab` / `Shift+Tab` | Cycle focus next / previous panel (except `Tab` while inline-editing a Flow card) |
| `Alt+v` / `Alt+h` | Split active pane vertically / horizontally |
| `Alt+t` | Add new tab to active pane group |
| `Alt+]` / `Alt+[` | Next / previous tab in focused group |
| `Ctrl+w` / `Alt+w` | Close focused pane or tab |
| `Alt+z` | Toggle expand/collapse (sidebar, maximize pane, Flow terminal, or selected Loop) |
| `Alt+r` | Reset layout |
| `Alt+Left` / `Alt+Right` | Decrease / increase pane or sidebar width |
| `Alt+Up` / `Alt+Down` | Decrease / increase pane height |
| `Alt+1` .. `Alt+9` | Execute Command Palette items 1–9 |

### Explorer Keybindings

| Key | Action |
|---|---|
| `Up` / `Down` / `Home` / `End` / `PageUp` / `PageDown` | Navigate tree and preview selected file |
| `Enter` | Open file or toggle directory |
| `Space` | Expand/collapse directory, or toggle multi-file selection on a file |
| `Shift+Up` / `Shift+Down` | Multi-select files |
| `c` | Compare selected files using `vimdiff` |
| `Esc` | Clear multi-file selection |
| `n` / `d` | Create auto-incrementing file (and open it) / directory |
| `Delete` | Delete selected file/folder (stored in restore history) |
| `F2` | Rename selected file/folder |

### Mouse Support

- Click plugin icons in the ICONS bar to switch sidebar views.
- Click tab headers to switch tabs, or click `[+]` to open a new tab.
- Click and scroll inside sidebar panels (including scrollbar drag).
- Full mouse support on the Flow Canvas (select, double-click edit, header rename, drag cards/wires/scrollbars, collapse loops, toolbar clicks).

---

## Codebase Structure

```
VIMAI/
├── Cargo.toml                  # Crate metadata, deps, and integration test targets
├── Dockerfile                  # 4-stage build (base, dev, builder, prod)
├── Makefile                    # Podman/Docker-aware build, run, shell, test, check
├── docker-compose*.yml         # Default, dev, uat, and prod compose configs
├── vimai.toml                  # Default workspace, shortcut, editor, hooks, and a11y config
├── prompt.md                   # AI Coder prompt templates loaded by PromptBook
├── .mcp.json                   # MCP server definitions (Playwright MCP)
├── .claude/                    # Claude-compatible settings.json hooks & custom agents/
├── flowgraph/                  # Generated graph.json and standalone index.html viewer
│
├── src/
│   ├── main.rs                 # CLI flags (--flowgraph, a11y, etc.), PID guard, git defaults, TUI loop
│   ├── lib.rs                  # Public module exports
│   ├── agents.rs               # Built-in + .claude/agents/*.md subagents & skill discovery
│   ├── hooks.rs                # .claude/settings.json & [hooks].post_prompt runner (with hooks/runner.rs)
│   ├── mcp_config.rs           # .mcp.json stdio MCP client with Pre/PostToolUse hooks
│   ├── input.rs                # Key combo/chord parser & PTY byte translation
│   ├── pid.rs                  # Single-instance PID file management
│   ├── sandbox.rs              # Isolated container runner (workspace-only, no $HOME, no host net)
│   ├── trust.rs                # Per-user workspace trust store & repo exec scanner
│   ├── session.rs              # PTY process wrapper and vt100 screen buffer
│   ├── state.rs                # .vimai-state.json persistence
│   ├── swap_file.rs            # Vim swap & temp file detection/cleanup
│   ├── watcher.rs              # Linux inotify file watcher
│   │
│   ├── app/                    # Application state, event routing, rendering
│   │   ├── mod.rs, types.rs, commands.rs, accessibility.rs, flow_mode.rs, mouse.rs
│   │   ├── editor/             # diff, open, probe, state
│   │   ├── key_events/         # focus, navigation, popups, shortcuts
│   │   ├── labels/             # bars, nav, routing (ViewportClass), status, toolbar
│   │   ├── panes/              # clicks, layout_ops
│   │   ├── popups/             # accessibility, file, folder, rename, suggestions
│   │   └── render/             # help_modals, panes, popups
│   │
│   ├── config/                 # loader (deep-merge + env expansion), shortcuts, types
│   ├── flow_canvas/            # card/, edge.rs, engine/, loop_container/, render/
│   ├── flowgraph/              # mod.rs, parser.rs, imports.rs, canvas.rs, html.rs
│   ├── layout/                 # Binary split tree, rects, tab groups, types
│   ├── shared/                 # click, fs_walk, git_ops, inotify, prompt_cursor, text_input
│   ├── ui/                     # contrast, icons, layout_helpers, terminal, text, theme
│   │
│   └── plugins/
│       ├── mod.rs, host.rs, file_search.rs, layout.rs
│       ├── aicoder/            # add_feature/, custom_flow/, openai/, prompts, render
│       ├── command_palette/    # 32-item command runner
│       ├── explorer/           # Inotify tree, git status colors, multi-select, diff
│       ├── git/                # Multi-repo git ops + optional curl AI commit
│       └── search/             # Literal search & replace across roots
│
└── tests/
    ├── accessibility/          # Live region, popups, modes, help, WCAG rendering
    ├── app/, app_key_events/, app_render/
    ├── flow_canvas/, flow_canvas_ui_navigation/, flow_canvas_ui_shortcuts/
    ├── nav_*_ui_{navigation,shortcuts}.rs
    ├── plugins/                # Tests for all 7 plugins and sidebar host
    ├── ui/, ui_verification/
    └── claude_extensions.rs, config.rs, editor_reload.rs, editor_vimdiff.rs,
        features_verification.rs, flowgraph.rs, input.rs, layout.rs, pid.rs,
        session.rs, state.rs, swap_file.rs
```

---

## Running Tests

Run inside the dev container:
```bash
make test
```

Or run natively with Cargo:
```bash
cargo test
```

---

## License

No `LICENSE` file is currently present in this repository. Add one before publishing if you intend to license this project (e.g., MIT).
