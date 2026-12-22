# Boots

Self-hosted Grok-like assistant: **Rust API server** + **GPUI desktop companion**. Provider keys stay on the server; the desktop app uses a **device token** after pairing.

## Requirements

- **Rust** stable **≥ 1.100.0** (GPUI 0.3 macros use stabilized `str::trim_prefix`; `rust-toolchain.toml` enforces this via rustup)
- Linux/macOS/Windows for the companion (GPUI)
- Optional: Docker Compose for VPS deploy

## macOS (GPUI companion)

Use **full Xcode** (not Command Line Tools alone). On **Xcode 16.3+**, install Apple’s **Metal Toolchain** component once.

```bash
rustup update stable   # Rust ≥ 1.100.0 (see rust-toolchain.toml)
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -runFirstLaunch
sudo xcodebuild -downloadComponent MetalToolchain

cargo build -p boots-gpui
./target/debug/boots-companion
```

**Build note:** `boots-gpui` enables GPUI `runtime_shaders` (build-time Metal) and `font-kit` (draws text on macOS; without it you only see empty boxes). The companion starts its own multi-thread **Tokio** runtime for `boots-client` / reqwest HTTP (GPUI’s executor is separate). UI icons use [`tabler-gpui`](https://github.com/Klema4/tabler-gpui) (Tabler SVGs via `TablerAssetSource` in `main`). **`cargo build` does not run `xcrun metal` during dependency build scripts** (avoids a common Xcode 16+ failure where the shell finds `metal` on the MobileAsset cryptex path but Cargo’s `SDKROOT` still hits the stub inside Xcode.app). Shaders compile when you **launch** the app; you still need a working Metal toolchain (`xcrun --sdk macosx metal --version`) to run the companion.

Quick check: `xcrun --sdk macosx metal --version` should print a version before you run the app.

## Local development

```bash
# Server
cargo build -p boots-server
./target/release/boots-server setup   # first run — interactive TUI
BOOTS_ENV_FILE=./data/secrets.env ./target/release/boots-server serve

# Health
curl -fsS http://127.0.0.1:8080/health

# Desktop companion (needs display)
cargo run -p boots-gpui --bin boots-companion
```

Environment (see `data/secrets.env` after setup):

| Variable | Purpose |
|----------|---------|
| `OPENROUTER_API_KEY` | Live chat via OpenRouter (omit for mock stream) |
| `BOOTS_JWT_SECRET` | Device token signing |
| `BOOTS_DATA_DIR` | SQLite data directory |
| `BOOTS_PUBLIC_URL` | URL shown during pairing |

API stubs: `GET /health`, pairing, bots CRUD, `POST /v1/sessions`, `POST /v1/sessions/:id/messages` (NDJSON stream).

## Routines

Ask a bot in chat to “Summarize my calendar every Monday and Wednesday at 08:00” or “Remind me tomorrow at 15:30 to call Alex”. Chat scheduling requires a tool-capable model and an OpenRouter key. Once saved, simple reminders run without a model.

Open **Routines** in the sidebar for the next run and the last 20 results. An unread dot marks new results. Run a task now, pause or resume it, edit it in chat, or delete it along with its history. Each bot manages its own routines.

The server checks for due tasks every five seconds, even with the desktop closed. Missed occurrences coalesce into one run on restart. Interrupted runs are marked failed after six minutes and are never automatically retried. Schedules use the saved time zone and support multiple local times, one-off dates, daily, weekly and monthly repeats. Nonexistent local times and missing month days are skipped. A repeated local time runs once.

Automated runs use the bot’s current built-in connectors. Writes require both an enabled write permission and the specific function listed in the routine. Custom MCP tools are excluded because they lack reliable read/write classification.

## 5 minutes on a VPS

1. **Clone** this repo on the server.
2. **Run the installer:** `bash scripts/install.sh`  
   - Chooses Docker Compose (recommended) or native build.  
   - Asks for public URL, optional OpenRouter key, optional admin email.  
   - Writes `data/secrets.env` (or `/etc/boots/secrets.env` when run as root).  
   - **No manual SQL** — migrations run inside `boots-server setup`.
3. **Note the pairing code** printed at the end of setup.
4. **Open port 80/443** (and point DNS at the host). Edit `deploy/Caddyfile` for your domain; restart Caddy:  
   `docker compose -f deploy/docker-compose.yml restart caddy`
5. **Pair the desktop app:** open Boots Companion, enter your `https://…` URL and the 6-character code.

One-liner (from repo root, after clone):

```bash
curl -fsSL -o install.sh https://raw.githubusercontent.com/Klema4/boots/main/scripts/install.sh && bash install.sh
```

*(Replace with your fork URL until this lands on `main`.)*

Docker without the script:

```bash
export BOOTS_PUBLIC_URL=https://bot.example.com
export OPENROUTER_API_KEY=sk-or-...
docker compose -f deploy/docker-compose.yml up -d --build
```

If `secrets.env` is missing, the container entrypoint runs **`boots-server setup`** automatically.

## Model roles & staying current

Boots separates **roles** (chat, sub-agent, memory compaction, embeddings, routing, vision, fast) so you can upgrade models without rewriting code.

| Layer | What it controls |
|-------|------------------|
| `config/models.toml` | Editable file defaults (ship of record in git) |
| `server_settings` (`models` JSON) | Global policy from setup / API |
| `bots` columns | Optional per-bot overrides |

**Resolution order**

- **Chat turn:** `bot.chat_model` → `global.chat_model` → `config/models.toml`
- **Sub-agent / tool loop (future):** `bot.sub_agent_model` → `global.sub_agent_model` → role `decision`
- **Memory / embedding jobs:** `bot.role_overrides[role]` → `global.roles[role]` → file default  
- **`use_one_model_for_all`:** setup toggle copies the global chat model to every role (simple VPS path)

**API**

- `GET /v1/settings/models` — global JSON + effective map + file defaults
- `PATCH /v1/settings/models` — update global settings (authenticated)
- `GET /v1/models/roles` — effective role → OpenRouter slug map
- `PATCH /v1/bots/:id` — optional `chat_model`, `sub_agent_model`, `role_overrides`

Edit `config/models.toml` when OpenRouter publishes newer slugs; restart is not required if you also patch via API or re-run setup for globals only.

## Troubleshooting

### Rust: `error[E0658]: use of unstable library feature trim_prefix_suffix`

Your rustc is older than **1.100.0** (GPUI 0.3 proc macros). From the repo root:

```bash
rustup update stable
rustc --version   # must be 1.100.0 or newer
cargo build -p boots-gpui
```

### macOS: build or run still mentions Metal / `missing Metal Toolchain`

1. `xcode-select --print-path` must be under **Xcode.app**, not `CommandLineTools`.
2. `sudo xcodebuild -downloadComponent MetalToolchain` then `xcrun --sdk macosx metal --version`.
3. If download succeeds but `metal --version` fails: open **Xcode → Settings → Components**, repair **Metal Toolchain**, reboot, retry step 2.
4. `cargo clean && cargo build -p boots-gpui` from repo root (no `PATH` tweaks needed).

If **`cargo build` works** but the **app won’t start** rendering, fix step 2 — runtime shader compile needs the same `metal` toolchain.

See [GPUI macOS troubleshooting](https://gpui.rs/docs/troubleshooting/#metal-or-xcode-errors).

## Continuous integration

Linux CI can build `boots-server` only. **`boots-gpui` needs a macOS host with Xcode + Metal Toolchain** to build and run; there is no macOS CI job in this repo yet.

## Repository layout

```text
server/           # boots-server (axum + SQLite)
companion/        # GPUI workspace (boots-gpui, boots-client, …)
deploy/           # Docker, Caddy, systemd example
scripts/          # install.sh
vm-runner/        # placeholder
```

## License

Apache-2.0