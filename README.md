# Boots

Self-hosted Grok-like assistant: **Rust API server** + **GPUI desktop companion**. Provider keys stay on the server; the desktop app uses a **device token** after pairing.

## Requirements

- **Rust** stable ≥ 1.85 (`rust-toolchain.toml` pins stable via rustup)
- Linux/macOS/Windows for the companion (GPUI)
- Optional: Docker Compose for VPS deploy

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