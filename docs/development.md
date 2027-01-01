# Development

Boots is a Rust server, a desktop app in Rust with [GPUI](https://gpui.rs), and a phone app with Expo and React Native.

```text
server/           API server (axum, SQLite), connectors, routines, Discord
companion/        desktop app (boots-gpui) and the crates it shares with the server
mobile/           Android and iPhone app
assets/           shapes, faces and colors of bots, shared by all apps
config/           default models
deploy/           Docker image and Docker Compose
scripts/          installer and packaging
vm-runner/        computers for bots
docs/             guides
```

[AGENTS.md](../AGENTS.md) has a more detailed map of the code, for AI tools and for people.

## Server

Needs [Rust](https://rustup.rs) 1.100 or newer.

```bash
cargo run -p boots-server -- setup   # once, asks for the settings and prints a code
cargo run -p boots-server            # http://127.0.0.1:8080
cargo run -p boots-server -- pair    # another code
```

It keeps everything in `data/`, which git ignores. Start it with `BOOTS_LISTEN=0.0.0.0:8080` to try a phone in the same network. To try the Docker image of your checkout, run `docker compose up --build`.

| Variable | Purpose |
| --- | --- |
| `OPENROUTER_API_KEY` | Answers through OpenRouter |
| `BOOTS_JWT_SECRET` | Signs in devices, at least 32 bytes. Changing it signs everyone out |
| `BOOTS_DATA_DIR` | Folder of the database |
| `BOOTS_ENV_FILE` | File with these variables |
| `BOOTS_LISTEN` | Address and port |
| `BOOTS_PUBLIC_URL` | Address in pairing codes and for signing in to connectors |

A connector for a REST API is usually one table in `server/src/connectors/rest/catalog/*.toml`. See [connectors](../server/src/connectors/README.md).

## Desktop app

```bash
cargo run -p boots-gpui
```

**macOS** needs the full Xcode, not only the Command Line Tools:

```bash
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -runFirstLaunch
```

**Debian and Ubuntu** need the packages in `scripts/linux-packages.txt`:

```bash
sudo apt install $(cat scripts/linux-packages.txt)
```

**Windows** needs the Visual Studio Build Tools with C++.

`scripts/package.sh` makes the disk image on macOS and the packages on Linux.
On macOS it uses Python 3.9 or newer to install `dmgbuild` in a temporary environment.
Finder uses the icon positions in `scripts/macos/dmg.py` and both PNGs in the same folder.
After editing `scripts/macos/background.html`, run `node website/scripts/dmg.mjs` with
the website dependencies and Playwright Chromium installed to regenerate the PNGs.

## Phone app

See [mobile/README.md](../mobile/README.md).

## Tests

```bash
cargo test -p boots-server
cargo test -p boots-gpui
cd mobile && npm run check && npm test
scripts/install-test.sh IMAGE        # Linux with Docker, installs a server image like a new user
```

Run them before you open a pull request, GitHub does not do it there. It runs them in every release, and by hand in **Actions → Tests → Run workflow**.

## Bot avatars

Shapes, colors and faces are in [`assets/avatars.json`](../assets/avatars.json), shared by both apps. A bot stores a shape with an optional face, for example `cat` or `cat:glasses`. To add a face, add its eyes and lines to `faces`. Keep the number of faces a multiple of 7, because the pickers show seven in a row.

## Model roles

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
- `PATCH /v1/settings/models` — update global defaults (admin), preserving the server model list
- `GET /v1/models/providers` — server availability, allowed IDs, personal OpenRouter key names and handles, connected providers. Use `?multi=true` to include all personal connections and desktop providers. The `api` field describes available presets. See [Model providers](model-providers.md)
- `GET /v1/models/catalog` — server picker IDs. Add `?full=true` for the public catalog as an admin or personal OpenRouter key owner
- `PUT /v1/models/allowed` — replace the ordered list of server model IDs (admin). An empty array restores unrestricted access
- `POST /v1/models/keys` and `DELETE /v1/models/keys/{id}` — add a personal OpenRouter key with `label` and `key`, or delete your own connection
- `POST /v1/models/connections` — save `provider`, `label`, `key` and `tools` (boolean). Supply `base` only for custom providers and an empty key only for `kilo-free`. Never retry through the legacy key endpoint on failure
- `GET /v1/models/keys/{id}/models` — list chat IDs for one of your own connections. Use `{"source":"personal","key_id":"…","model":"…"}` as the route on a private turn
- `POST /v1/sessions/{id}/routed` — send a chat message with an explicit `route` from `boots_stream::providers::ChatRoute`. Using a distinct URL prevents older servers from silently billing their default key
- `WS /v1/models/desktop/{provider}` — a computer offers a provider to devices on the same account
- `GET /v1/models/roles` — effective role → OpenRouter slug map
- `PATCH /v1/bots/:id` — optional `chat_model`, `sub_agent_model`, `role_overrides`

Edit `config/models.toml` when OpenRouter publishes newer slugs; restart is not required if you also patch via API or re-run setup for globals only.

## Problems

**`use of unstable library feature`.** Your Rust is too old. Run `rustup update stable`.

**Metal errors on macOS.** Install the Metal component with `sudo xcodebuild -downloadComponent MetalToolchain`. `xcrun --sdk macosx metal --version` should then print a version. More in the [GPUI guide](https://gpui.rs/docs/troubleshooting/#metal-or-xcode-errors).
