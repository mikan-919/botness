<div align="center">

# botness

**Native Rust + GPUI runtime for long-lived, container-isolated coding bots.**

No disposable chat sessions. Every bot gets a persistent Docker container, a durable SQLite timeline, host-side secret isolation, and a native desktop + mobile approval loop.

**English** | [日本語 (Full Guide)](README.ja.md) | [Design Spec](docs/design-spec-v4.md)

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](Cargo.toml)
[![Rust](https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-orange.svg)](crates/botness-desktop)
[![CI](https://github.com/mikan-919/botness/actions/workflows/ci.yml/badge.svg)](https://github.com/mikan-919/botness/actions/workflows/ci.yml)

![botness desktop](docs/images/desktop.png)

</div>

## Why botness?

Most coding-agent UIs treat agents as short-lived chat threads wrapped in Electron. **botness** is built around a different model: **long-lived bots that live in their own persistent environments**, wake up on messages, schedules, or webhooks, coordinate with each other, and pause cleanly whenever they need human approval.

- **Native Rust + GPUI Desktop App (Not Electron):** Fast, low-memory ADE powered by [GPUI](https://www.gpui.rs/) with recursive binary tiling panes across `Chat`, Zed-style `Diff` (dual gutter, intra-line highlights, Unified/Split toggle, per-file & per-hunk discard, multi-comment batch review bar with overall summary & quoted code lines, per-turn checkpoint comparisons), `Files` (inline editing with `Ctrl+S` & GFM Markdown preview), and persistent PTY `Terminal` tiles (hide-by-default ring-buffered sessions surviving desktop restarts, full IME composition support, and clickable `path:line` jumps into `Files`), `@` context mentions (`@file`, `@bot`, `@term` for recent terminal output, `@diff` for uncommitted git diff, `@skill:<id>` for reusable playbooks), unified `Settings → Providers`, `Settings → MCP` & `Settings → Skills` studios (host-isolated `stdio` & `Streamable HTTP` MCP management across global `~/.botness/mcp.json` and per-bot `bots/<id>/mcp.json`, auto-detected 1-click presets, `.env` secret extraction, live tool probing, global `~/.botness/skills/` & per-bot `bots/<id>/skills/` `SKILL.md` management with 1-click import from `~/.claude/skills`, `~/.codex/skills`, and `~/.agents/skills`, and automatic bridging into both builtin & ACP coding agents) plus cross-provider Composer model picker (ACP coding agents like Claude Code / Codex / OpenCode / Gemini CLI / Pi / Kiro + Direct APIs + automatic localhost inference discovery for Qwenling / Octoling / Ollama / LM Studio / vLLM + newest-first `/v1/models` catalog caching & 1-click container sign-in), Kubernetes-style Bot `replicas` / `max_replicas` horizontal scaling (instant `+` scale-out button + selective replica removal modal + 1-click replica branch merge & retire into `#1`, sharing `SOUL.md` & `MEMORY.md` while auto-provisioning isolated `botness/<id>` Git checkouts + `worktree_setup`), unread markers, labeled sidebar navigation with a `Ctrl+K` quick-search bar, full-height bot avatars, and clean `[×N | +]` replica tree rows, role templates for hiring new bots plus a unified 7-tab `bot.toml` / `SOUL.md` / `MEMORY.md` / `AGENTS.md` / `Routines` / `Skills` / `Triggers (Webhooks)` studio (1-click routine & webhook test runs, HMAC signature & payload filter rules, live delivery logs, and `/learn` session-to-`SKILL.md` distillation), isolated host Git repo import/fetch/merge and 1-click GitHub Pull Request creation, `/race` multi-bot parallel fan-out with 1-click winner adoption, automatic container port forwarding, timeline markers & conversation search across every bot, "rewind to here" on human messages, an Environments tab to switch between daemons (local WSL2, TCP, or E2EE relay), `/` slash commands, 1-click `.botness/project.toml` scripts, live MCP Diagnostics, and 6 color themes (`Graphite`, `OLED`, `Slate`, `Grove`, `Ocean`, `Ember`).
- **Host / Container Isolation & Kernel-Enforced Plan Mode:** The host daemon (`botnessd`) owns LLM API calls, SQLite state, MCP servers, and secrets. The container only runs a static musl binary (`botness-runner`) for file operations and `bash`. Switching a bot to `plan` mode drops `bash` to kernel UID `10004:10004` (OS-enforced read-only sandbox) and disables mutating tools and worktree subagents. Idle containers can auto-hibernate (`idle_stop_minutes`) and transparently wake on work.
- **Durable Execution, Checkpoints & Hang Recovery:** Every LLM turn and tool execution is journaled to SQLite (WAL + FTS5) before execution. If `botnessd` restarts mid-command, it reattaches via `ExecFetch`; stalled LLM streams trigger a configurable hang watchdog (`stream_idle_timeout_secs`) and recover cleanly. Automatic checkpoints before human turns let you `/rewind` timeline state—and optionally git working trees—at any time.
- **Clean Context Engine:** Hash-anchored file edits (`LINE:HASH` verified by `botness-runner` to prevent stale edits), automatic **Supersede** (replacing stale file reads and long outputs with 1-line stubs retrievable via `read_history`), parallel read-only tool execution, and self-managed `condense` + automatic compaction.
- **Approve & Drive from Anywhere (E2EE Relay + Mobile PWA):** When a bot hits an approval gate, `request_secret` (masked fields with an optional sign-in link and several values per card), or `ask_user`, it pauses with zero memory overhead and sends a Web Push notification to your phone via an end-to-end encrypted (Noise protocol) Cloudflare Workers relay. The mobile PWA supports live streaming output, Stop/Steer/Mode controls, file/photo attachments over E2EE, an all-bots Events feed, and an uncommitted Diff viewer.

## How it compares

| Capability | Typical Chat / Agent GUIs | botness |
| --- | --- | --- |
| **Runtime model** | Disposable chat sessions | Long-lived bots (`1 bot = 1 persistent container + 1 timeline`, auto-hibernates when idle) |
| **Desktop & Mobile UI** | Electron / Web | Native Rust + GPUI (Linux & Windows) + full-featured E2EE Mobile PWA |
| **Secret & Plan boundary** | Often shares host shell / prompt-only plan mode | Host-only LLM, MCP & secrets; kernel UID `10004` read-only `plan` mode |
| **Crash recovery & Rewind** | Restart from scratch | Durable SQLite journal + `ExecFetch` reattach + stream hang watchdog + timeline/git checkpoints |
| **Context hygiene** | Truncation / blind compaction | Hash-anchored edits + immediate Supersede + FTS5 `read_history` |
| **Project & PR workflows** | Ad-hoc | `.botness/project.toml` scripts & `worktree_setup`, `github_review` inline PR comments, `asked_by` attribution |
| **Multi-bot coordination** | Manual tabs | Dependency-aware `shared_tasks`, k8s-style `replicas` / `max_replicas` autoscale, shared board, `@bot` mentions, `/handoff`, human approval gates |
| **Container policy** | Ad-hoc | Central `[policy]` caps (`max_memory`, `max_cpus`, `max_pids`, `forbid_network`, `deny_tools`, `ask_tools`) |

## Architecture

```text
  Desktop (GPUI) / TUI / Mobile PWA (E2EE Noise Relay)
                         │
                         ▼
  ┌──────────────────────────────────────────────────────┐
  │  botnessd (Host Daemon)                              │
  │  • LLM Providers (OpenAI-compat / Anthropic / Gemini)│
  │  • Durable Engine + Context Supersede + SQLite/FTS5  │
  │  • Host MCP Hub (stdio auto-restart / HTTP)          │
  │  • Webhooks (GitHub / Slack / Linear) & Routines     │
  └──────────────────────┬───────────────────────────────┘
                         │ Unix Domain Socket (NDJSON)
                         ▼
  ┌──────────────────────────────────────────────────────┐
  │  Persistent Docker Container (per bot)               │
  │  • botness-runner (static musl, mounted :ro)         │
  │  • fs_read / fs_edit (hash-anchored) / fs_write      │
  │  • bash (UID-dropped; read-only mode for routines)   │
  │  • /workspace (bot-owned), /shared, /artifacts       │
  └──────────────────────────────────────────────────────┘
```

## Quick Start

### Requirements

- **Docker** (Linux rootful Docker for strict UID isolation; automatic compatibility mode for rootless Docker, Podman via `BOTNESS_CONTAINER_RUNTIME=podman`, and Docker Desktop / OrbStack / Colima)
- Any **OpenAI-compatible**, **Anthropic**, or **Google Gemini** endpoint

### 1. Install (or build from source)

**Prebuilt static binaries (Linux `x86_64`):**

```sh
curl -fsSL https://raw.githubusercontent.com/mikan-919/botness/main/scripts/install.sh | sh
```

**Or build from source** (Nix or Rust with `x86_64-unknown-linux-musl`):

```sh
git clone https://github.com/mikan-919/botness.git
cd botness
nix develop

# Static runner for containers
cargo build --release -p botness-runner --target x86_64-unknown-linux-musl
# Host daemon & CLI/TUI
cargo build --release -p botness-daemon -p botness-tui
# Native GPUI desktop app (optional)
cargo build --release -p botness-desktop
```

### 2. Run a one-shot headless task

Create `~/.botness/config.toml`:

```toml
[defaults]
model_provider = "local"
model_id = "your-model-id"

[providers.local]
kind = "openai_compat"
base_url = "http://127.0.0.1:8080/v1"
```

Run a bot inside an ephemeral container against a local workspace:

```sh
mkdir ws && printf 'def add(a, b):\n    return a - b\n' > ws/calc.py
./target/release/botness run --headless --ephemeral --workspace ws \
  --prompt "Fix the bug in calc.py using fs_read and fs_edit, then verify it."
```

### 3. Run persistent bots + Desktop / TUI

```sh
mkdir -p ~/.botness/bots/coder
printf 'name = "coder"\nmax_steps_per_wake = 50\n' > ~/.botness/bots/coder/bot.toml

# Start the daemon (or register as a systemd user service: botness service install)
./target/release/botnessd

# Connect with the TUI or native GPUI desktop app
./target/release/botness
./target/release/botness-desktop
```

Run `botness doctor` (or `botness ctl health`) at any time to verify config, Docker, runner binary, daemon protocol compatibility, live MCP server health, relay, and provider connectivity.

To hand a bot an API key or token without editing files, run `botness ctl secret <bot> <NAME>` (reads the value from stdin and hides it on a terminal; `botness ctl secret <bot>` lists the names) or use the Secrets section at the end of the bot's settings in the desktop app. Values are stored in `bots/<bot>/secrets.env` (0600), reach the bot's `bash` as environment variables, and are redacted from tool output; ACP agents receive them when they restart on the next wake. A `[secret_checks]` table in `bot.toml` (name → command, e.g. `CLAUDE_CODE_OAUTH_TOKEN = "npx --no-update-notifier -y @anthropic-ai/claude-code -p ok"`) runs the command in the bot's container before saving and rejects the value with the command's output (redacted) when it fails, so a mistyped token never reaches the bot.

## Built-in Benchmarking (A/B Evaluation)

`botness` includes a headless JSONL benchmark runner that records per-turn token usage, TTFT, superseded byte savings, and edit retries—making it easy to A/B test context management and editing strategies:

```sh
# Hash-anchored edits + Supersede (default)
botness run --headless --ephemeral --bench-jsonl tasks.jsonl --trace anchor.jsonl

# Compare against old_string replacement without Supersede
botness run --headless --ephemeral --bench-jsonl tasks.jsonl \
  --edit-mode old_string --no-supersede --trace baseline.jsonl
```

## Workspace Crates

| Crate | Purpose |
| --- | --- |
| `botness-protocol` | Shared wire types for runner and client RPC (`serde`-only) |
| `botness-runner` | Static musl in-container runner (hash-anchored edits, UID drop, exec ring buffer) |
| `botness-core` | Durable agent loop, ContextEngine, LLM streaming, MCP hub, SQLite store, tools |
| `botness-daemon` | `botnessd` — container lifecycle, shared-task dispatcher, routines, webhooks, IPC |
| `botness-tui` | `botness` — terminal UI, headless benchmark runner, `ctl`, `repo`, `doctor` |
| `botness-client` | Daemon client (UDS / TCP / E2EE relay) shared across Linux and Windows |
| `botness-relay` | Noise-protocol E2EE tunnel & pairing (`relay/` hosts the Cloudflare Worker) |
| `botness-desktop` | Native GPUI desktop application (Linux & Windows) |

## Documentation

- **[Full Japanese Guide (`README.ja.md`)](README.ja.md)** — complete reference for configuration, `[policy]`, routines, webhooks (GitHub / Slack / Linear), MCP, `code_agent`, `preview_port`, `browse` (open a page in a headless Chromium inside the container and report errors, visible text and what each key press changed; during a shared task the last screen is kept in its artifacts, and approval cards show the images of the tasks before them; outside shared tasks a bot passes the screenshot to `submit_deliverable` `images` to show it on the deliverable card), `botness share`, and Windows cross-builds.
- **[Design Specification (`docs/design-spec-v4.md`)](docs/design-spec-v4.md)** — architecture, security model, context engine, and durability invariants.

## License

MIT
