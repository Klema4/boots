# Boots

Self-hosted Grok-like assistant: **Rust API server** + **GPUI desktop companion**. Provider keys stay on the server; the desktop app uses a **device token** after pairing.

## Requirements

- **Rust** stable **≥ 1.100.0** (GPUI 0.3 macros use stabilized `str::trim_prefix`; `rust-toolchain.toml` enforces this via rustup)
- Linux/macOS/Windows for the companion (GPUI)
- Optional: Docker Compose for VPS deploy

## macOS (GPUI companion)

GPUI **0.3** compiles Metal shaders at build time (`xcrun metal` / `metallib`) via `gpui_platform_apple` / `gpui_renderer_metal`. You need **full Xcode** — the standalone **Command Line Tools are not enough** (no `metal` compiler).

**Apple Silicon (`aarch64-apple-darwin`)** — same steps; shaders target macOS 12+ ([GPUI macOS docs](https://gpui.rs/docs/platforms/macos/)).

### Prerequisites (in order)

1. Install **Xcode** from the Mac App Store (or [Apple Developer](https://developer.apple.com/xcode/)). On **Xcode 16.3+**, the Metal compiler is a separate downloadable component (~600 MB+).
2. **Open Xcode once** and let it finish installing platform support (Settings → Components / Platforms if prompted).
3. Select the **full Xcode** developer directory (not Command Line Tools only):

   ```bash
   sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
   sudo xcodebuild -license accept
   sudo xcodebuild -runFirstLaunch
   ```

4. Download and register the **Metal Toolchain** (required on recent Xcode even if `metal` exists on disk):

   ```bash
   sudo xcodebuild -downloadComponent MetalToolchain
   ```

   If the download reports a remount/permission error, quit Xcode, run the command again with `sudo`, then check **Xcode → Settings → Components** for **Metal Toolchain** and install or repair from there. Reboot if the asset downloaded but `xcrun metal` still fails.

5. **Verify** before `cargo build` (both must succeed):

   ```bash
   xcode-select --print-path
   # → /Applications/Xcode.app/Contents/Developer

   xcrun --sdk macosx metal --version
   xcrun --sdk macosx --find metallib
   ```

6. Build the companion (Rust **≥ 1.100.0**, see `rust-toolchain.toml`):

   ```bash
   rustup update stable
   cargo build -p boots-gpui
   ```

   Run: `./target/debug/boots-companion` (or `cargo build -p boots-gpui --release`).

There is **no supported environment variable** to skip Metal on macOS; rendering requires Metal at runtime. GPUI documents an optional Cargo feature to **defer** shader compilation to app startup (still needs a working `metal` toolchain when you run the app) — see [Troubleshooting](#troubleshooting) below.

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

## Troubleshooting

### Rust: `error[E0658]: use of unstable library feature trim_prefix_suffix`

Your rustc is older than **1.100.0** (GPUI 0.3 proc macros). From the repo root:

```bash
rustup update stable
rustc --version   # must be 1.100.0 or newer
cargo build -p boots-gpui
```

### macOS: `unable to find utility "metal"` or `missing Metal Toolchain`

Run these **diagnostics** and keep the output if you open an issue:

```bash
rustc --version
xcode-select --print-path
xcrun -f metal
xcrun --sdk macosx metal --version
xcodebuild -version
```

| Symptom | Likely cause |
|--------|----------------|
| `xcode-select` → `/Library/Developer/CommandLineTools` | Only CLT installed; install **full Xcode** and re-run `xcode-select -s /Applications/Xcode.app/Contents/Developer` |
| `unable to find utility "metal"` | Same as above, or Xcode not selected |
| `cannot execute tool 'metal' due to missing Metal Toolchain` | Xcode **16.3+** without the **Metal Toolchain** component mounted (download finished but not activated) |

**Fix list (try in order)**

1. `sudo xcode-select -s /Applications/Xcode.app/Contents/Developer`
2. Open **Xcode** → finish setup / install components.
3. `sudo xcodebuild -runFirstLaunch` and `sudo xcodebuild -license accept`
4. `sudo xcodebuild -downloadComponent MetalToolchain` (wait for “Done downloading”).
5. Confirm: `xcrun --sdk macosx metal --version` prints a version (not another Metal Toolchain error).
6. `cargo clean` and `cargo build -p boots-gpui` from repo root.

**If step 4 downloads but step 5 still fails** (“permission to view”, remount failed):

- Quit Xcode; retry step 4 with `sudo`.
- Install or repair **Metal Toolchain** in **Xcode → Settings → Components** (or **Platforms**).
- Update Xcode to the latest version from the App Store (toolchain builds are version-matched).
- Reboot, then repeat step 5.

**Optional: defer build-time shader compile (GPUI `runtime_shaders`)**

Does not remove the Metal requirement, but skips `metal`/`metallib` during `cargo build` and compiles shaders when the app starts ([GPUI docs](https://gpui.rs/docs/platforms/macos/#platform-notes)). Only helpful if your toolchain works at **runtime** but build scripts fail.

In `companion/crates/boots-gpui/Cargo.toml`:

```toml
gpui_platform = { version = "0.3", features = ["runtime_shaders"] }
```

Then `cargo build -p boots-gpui` again. If `xcrun metal --version` still fails, fix Xcode/Metal first.

**References:** [GPUI — Troubleshooting (Metal/Xcode)](https://gpui.rs/docs/troubleshooting/#metal-or-xcode-errors), [GPUI — macOS](https://gpui.rs/docs/platforms/macos/).

## Continuous integration

This repository does not yet run macOS CI. **`cargo build -p boots-gpui` on Linux/CI does not compile the Metal shader path** (Apple crates are target-gated). A future macOS builder must use **full Xcode + Metal Toolchain** as above; Linux CI can continue to build `boots-server` only.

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