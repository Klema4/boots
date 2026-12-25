# Boots

Self-hosted Grok-like assistant: **Rust API server** + **GPUI desktop companion**. The desktop app pairs with a device token. The server keeps its OpenRouter key, and each user can choose an account signed in on their own computer.

[Český návod pro více uživatelů, pozvánky, sdílení a vlastní doménu](deploy/multiplayer.cs.md)

## Asking another bot

In a private chat, try “Ask Petra to review this title” and include the title. Click the centered row with both avatars above the answer to read the message and reply, including after reopening the chat. Press Escape or click **Close chat** to return. The exchange stays in the original conversation.

You can contact one other private bot you own per turn. Try “Have a three-round debate with Petra about the title.” A simple question defaults to one pair of messages. Discussions can run for up to 12 pairs (24 messages), with a separate model call for each reply. The recipient uses its own instructions without chat history, memory or tools. OpenRouter uses the recipient’s chat model. Desktop uses the current provider and supports text-only turns for this feature.

## Bot computers

In **Settings → Computers**, admins can connect a **Linux server** over SSH or pair an independent Linux helper using HTTPS. Docker runs containers on Linux. For virtual machines with a separate kernel, use QEMU/KVM on an x86_64 Linux host. The optional local Lima VM runs Docker. Private bots can run short terminal commands and Python scripts in their own guest. Choose **Headless**, **On demand** (default) or **Desktop** for the next wake. In either graphical mode, use **Wake → Open desktop** for a live Xfce session. On request, vision-capable bots can inspect their desktop, click, type, use shortcuts, scroll and drag. **Take control** pauses new bot actions. For Docker, admins can enable **Web access → Public HTTPS** for all private bots while their computers are stopped. See [host setup and limits](server/runner-protocol.md#in-app-setup).

## Delegating work to CLI agents

The optional [runner protocol and admin limits](server/runner-protocol.md) let a private chat queue a task for a local computer or a remote sandbox, check its result and request cancellation. This requires a separate runner. The server keeps this tool disabled until configured. See the [Worker v2 setup guide in Czech](vm-runner/worker/SETUP.md) for Docker and QEMU/KVM prerequisites.

## Connectors

**Connectors** offers over 350 entries: about 220 built-in connectors (most are in `server/src/connectors/rest/catalog/*.toml`, one table per app) and 142 remote MCP servers (`server/src/connectors/mcp/directory.rs`). Many MCP servers support **Sign in** without copying a token. If the server runs on another machine without `BOOTS_PUBLIC_URL`, the browser ends on an address that does not open. Copy that address back into Boots to finish.

New connectors are read-only until you allow changes.

### Chat with bots on Discord

Bots can answer on Discord through an app that belongs to you. They answer only the Discord account that owns the app.

1. Create an application at [discord.com/developers/applications](https://discord.com/developers/applications). On its **Bot** page choose **Reset Token** and copy the Bot Token. The Client Secret cannot receive messages.
2. In Boots, connect **Discord** in **Connectors** with this token and turn on **Chat with bots** in its details.
3. Use **Add to a server**, or **Add to my account** to have the commands in every conversation.

Write to the app in private messages, mention it in a channel, or use a command:

| Command | What it does |
| --- | --- |
| `/ask` | Writes to a bot, optionally with an image or with a reply only you see |
| `/bot` | Chooses the bot that answers in this channel |
| `/new` | Starts a new chat |
| `/stop` | Stops the reply |
| `/listen` | Answers all your messages in this channel without a mention. Needs **Message Content Intent** |
| **Apps → Send to a bot** in the menu of a message | Hands the message to a bot |

Bots can send you private messages when you ask them to, and results of routines arrive there too. The chats are also in the Boots apps. Replies on Discord use the model of the server, not the account signed in on your computer.

The Boots server keeps one connection per linked app. An idle one takes about 40 kB of memory.

## Phone app

[`mobile/`](mobile/README.md) is an Android and iPhone app (Expo, React Native) for chats, routines, connectors, memories and bot computers. In the desktop app, open **Settings → Account → Connect a phone** and scan the QR code.

The phone must be able to reach the server. By default it listens on this computer only. For your home network, start it with `BOOTS_LISTEN=0.0.0.0:8080`. Traffic is then unencrypted, so use it only on a network you trust. Elsewhere use an `https://` address.

## Bot avatars

Shapes, colors and faces are in [`assets/avatars.json`](assets/avatars.json), shared by both apps. A bot stores a shape with an optional face, for example `cat` or `cat:glasses`. To add a face, add its eyes and lines to `faces`. Keep the number of faces a multiple of 7, because the pickers show seven in a row.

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

## Chat with a subscription

Update and restart both Boots Server and Companion. Select a private bot and click the logo beside Send. Choose a model under a signed-in provider. The checkmark shows the current choice. Use the effort dropdown beside a model to select a supported level. Boots starts at Medium when available and remembers the chosen model and level per bot. Click a provider heading to collapse its models. The list comes from the installed CLIs. **Retry** refreshes a failed listing without sending a chat.

Use **Sign in** to start the provider's own login. If the browser does not open, go to **Provider settings** (also available in **Settings → Models**), copy the login command with **Copy command**, run it in Terminal and click **Refresh**. To specify a custom model ID, select the provider row in settings and click **Apply** after editing the model field. Clearing it restores the provider default.

Boots supplies the current model ID with each reply, including follow-up tool calls. For automatic selection, Codex and Claude Code can report the default ID. Antigravity does not label a default in its list. Select a specific model to make its ID available to the bot.

| Provider | Sign in locally | Check the account | Input |
|---|---|---|---|
| [Codex](https://developers.openai.com/codex/cli/) | `codex login` | `codex login status` | Text and current images |
| [Claude Code](https://code.claude.com/docs/en/setup) | `claude auth login` | `claude auth status` | Text and current images |
| [Antigravity CLI](https://antigravity.google/docs/getting-started/?tab=cli) | `agy login` | `agy login --status` | Text |

Use recent official CLI builds. On macOS, Boots prefers the Codex CLI bundled with ChatGPT for both model discovery and replies. Boots also looks on PATH, in `~/.local/bin`, and in common macOS install locations, including Claude Desktop's bundled Claude Code and `~/Library/Application Support/Boots/bin`. A desktop app may require a separate CLI login. Each CLI manages its own credentials, quota, billing and history. Check which account is active and whether it uses paid credits.

The choice is saved per bot on this device. **Boots server** returns to the server model. Signing out of Boots clears local choices and leaves the CLI accounts signed in. Shared bots and scheduled jobs use the server. Simple reminders still work without an OpenRouter key.

For each local turn the paired server sends chat context, instructions, relevant memories and available tool descriptions over an authenticated WebSocket at `/v1/sessions/{id}/desktop`. The companion passes that context and any current attachments to the selected CLI. Boots runs requested bot tools on the server and returns their results to the CLI. Keep the companion open until the reply finishes. Tool activity appears as it happens, then the final text appears together. Stopping a reply cannot undo completed actions.

Chat history remains on the Boots server. Switching providers can include earlier messages in the new provider’s context. Local turns skip automatic memory extraction and summarization through OpenRouter. Explicit memory saves and interactive questions remain available. A provider failure never retries via OpenRouter. Allow WebSocket upgrades and the Authorization header through your reverse proxy.

## Local development

```bash
# Server
cargo build --release -p boots-server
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
| `OPENROUTER_API_KEY` | Server chat via OpenRouter. Desktop subscriptions work without this key. |
| `BOOTS_JWT_SECRET` | Device token signing, minimum 32 bytes |
| `BOOTS_ALLOW_REGISTRATION` | Self-registration, disabled by default |
| `BOOTS_JOIN_PASSWORD` | Optional server registration password, minimum 16 bytes |
| `BOOTS_DATA_DIR` | SQLite data directory |
| `BOOTS_PUBLIC_URL` | URL shown during pairing |

API stubs: `GET /health`, pairing, bots CRUD, `POST /v1/sessions`, `POST /v1/sessions/:id/messages` (NDJSON stream).

## Routines

Ask a bot in chat to “Summarize my calendar every Monday and Wednesday at 08:00” or “Remind me tomorrow at 15:30 to call Alex”. Chat scheduling requires a provider that supports Boots tools. Scheduled tasks that need a model use the server’s OpenRouter key. Simple reminders run without a model.

The bot posts reminders and task results in the private chat where you scheduled them. A clock marks the routine name and local start time above each reply. You can reply there. If the original chat was deleted or the routine predates chat delivery, the next run uses the same bot’s most recent chat or starts one. While the bot is shared, new results stay in the owner’s private routine history.

Select a bot and open **Chats → Routines** in the right sidebar to see its schedule and last 20 results. An unread dot marks new results. Open the linked chat, run a task now, pause or resume it, edit it in chat, or delete it along with its run history. Deleting a routine keeps the messages already posted in chat.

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
5. **Pair the desktop app:** open Boots Companion, enter your `https://…` URL and the one-time device code (valid for 15 minutes).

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

- **Server chat turn:** `bot.chat_model` → `global.chat_model` → `config/models.toml`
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
mobile/           # Android and iPhone app (Expo)
assets/           # avatars shared by both apps
deploy/           # Docker, Caddy, systemd example
scripts/          # install.sh
vm-runner/        # placeholder
```

## License

Apache-2.0
