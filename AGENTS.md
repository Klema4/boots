# Guide for AI agents

Boots is a server that runs your own AI bots, and apps that talk to it. Read this first, then open only the files you need. The first line of almost every Rust file says what the file does, so `head -1` is a quick way to look around.

People work from [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/development.md](docs/development.md). Everything there applies to you too.

## Map

| Where | What |
| --- | --- |
| `server/` | API server: axum, SQLite through sqlx. Crate `boots-server` |
| `companion/crates/boots-gpui/` | Desktop app in Rust with [GPUI](https://gpui.rs). Crate `boots-gpui`, program `boots-companion` |
| `companion/crates/boots-client/` | HTTP client of the desktop app. Server tests use it too |
| `companion/crates/boots-stream/` | Types of the protocol, shared by the server and the desktop app |
| `companion/crates/boots-{pairing,credentials}/` | Connecting to a server and the saved sign-in |
| `updates/` | Version of the program and the check for a new one |
| `mobile/` | Android and iPhone app: Expo, React Native, TypeScript. Has its own types of the protocol in `src/lib` |
| `vm-runner/`, `scripts/boots-*.py` | Computers for bots, in Python. The protocol is in `server/runner-protocol.md` |
| `website/` | boots website, Next.js. Separate from the product |
| `assets/avatars.json`, `config/models.toml` | Shapes of bots for all apps, default models |

Not source code: `target/`, `data/`, `dist/`, `node_modules/`, `mobile/{ios,android}/`. `data/` is the database and keys of a real server. Do not read it, print it or change it.

### Server

- `main.rs` starts it, `state.rs` is what handlers share, `routes/mod.rs` lists all routes. Each file in `routes/` has one area.
- A chat turn: `routes/sessions.rs` (checks and saves the message) → `openrouter.rs` (rounds with the model) → `connectors/tools.rs` (runs tools) → `routes/stream.rs` (sends lines of JSON to the app).
- `connectors/` has its own [README](server/src/connectors/README.md). A simple REST service is one TOML file in `connectors/rest/catalog/`.
- `routines/`, `discord/`, `vault/`, `memory.rs`, `routes/runners/` (bot computers) are separate features.

### Desktop app

One entity, `BootsApp`, holds the state. It is declared in `app.rs`. What it does is in `impl BootsApp` blocks, one topic in each file:

| Looking for | File in `companion/crates/boots-gpui/src/` |
| --- | --- |
| Window, menus, shortcuts of the app | `app/startup.rs` |
| How the screen is put together | `app/view.rs`, then `app/{sidebar,chat_pane,rail}.rs` |
| Messages: one row, the scrolled list | `app/messages.rs`, `app/chat_list.rs` |
| Sending and streaming | `app/chat.rs`, `runtime.rs` |
| Loading bots and chats, live changes | `app/sessions.rs`, `app/live.rs` |
| Dialogs | `overlays.rs`, `connectors_ui.rs`, `vault_ui.rs`, `memory_ui.rs`, `routines_ui.rs` |
| Settings pages | `overlays.rs`, `providers_ui.rs`, `runner_ui.rs`, `members_ui.rs` |
| Buttons, rows, bubbles, Markdown | `widgets.rs`, colors and sizes in `theme.rs` |
| Text fields and their shortcuts | `line_input.rs`, `line_input/keys.rs` |
| Names for screen readers, focus | `a11y.rs` |
| Settings saved on the computer | `prefs.rs` |

Small types such as `Screen`, `Overlay` and `ChatLine` are in `app/state.rs`.

## Commands

```bash
cargo check --workspace --all-targets     # quick, must have no warnings
cargo test -p boots-server                # about 20 s
cargo test -p boots-gpui                  # about 10 s, needs no window or server
cd mobile && npm run check && npm test
```

See the desktop app without opening it. Without `--release` the icons are question marks:

```bash
BOOTS_SCREENSHOT=/tmp/boots.png cargo test --release -p boots-gpui app::tests::screenshot -- --ignored
```

Measure how long a frame takes, before and after a change to what is drawn:

```bash
cargo test --release -p boots-gpui frame_cost -- --ignored --nocapture
```

GitHub runs the tests only for a release, so run them yourself. Do not run `cargo fmt` on whole files: the code is not formatted with it and the diff would hide your change.

## Rules

- **An older app must work with a newer server.** They are updated at different times. Add fields with `#[serde(default)]`, do not rename or remove them. Change the types in `boots-stream`, `boots-client` and `mobile/src/lib/types.ts` together.
- **Never edit a migration** in `server/migrations`. Add a new file with the next number.
- **Every query is limited to what the caller may see**, through `bot_access` (can use) or `bot_scope` (owns). Copy the pattern from a handler next to yours.
- **Secrets never go to a model, a log or an error message.** That includes vault items, tokens and connector keys.
- **Connectors start read-only.** A tool that changes something must be marked as a write.
- **Text in the apps** is short, plain English. So are comments: say why, not what.
- **Commits** look like `fix(server): keep replies after a disconnect`.
- **One version for everything**: `Cargo.toml`, `mobile/app.json`, `mobile/package.json` and `mobile/package-lock.json`. A test in `updates/` compares them.
- Do not publish a release, push a tag or change `.github/workflows/release.yml` unless you were asked to.

## Desktop app: what is easy to get wrong

- **The UI thread must never wait.** `cx.spawn` still runs on it. Put requests and files into `runtime::run(async move { … }).await`. Use `runtime::save` for changes that must reach the server in the order of the clicks. Heavy work without Tokio goes to `cx.background_executor()`.
- **The world moves while you wait.** After an `await`, check that the same chat is still open: compare `session_request_seq`, `session_id` or `selected_bot_id`, as the code around does.
- **Drawing runs on every frame.** Do not read files, parse or sort large things in `render_*`. Only the messages on the screen are drawn. State that must survive scrolling belongs to `Row` in `app/chat_list.rs`, and a new thing that changes the height of a message to `RowSize`.
- **Everything clickable needs a name.** Use `.button(label)`, `.icon_button(label)`, `.choice(…)` or `.switch(…)` from `a11y.rs` after `.id(…)`. They add the role, Tab and the focus ring. Plain text in GPUI is invisible to screen readers. Tests fail on a control without a name.
- **A new shortcut of the app** is an action in `actions!` in `app.rs`, a key in `shortcuts()` and a handler in `install()`, both in `app/startup.rs`. Use `platform.main("k")` for Cmd on a Mac and Ctrl elsewhere. Shortcuts of text fields are in `line_input/keys.rs`. Add new ones to the table in `docs/apps.md`.
- **A new dialog** is a variant of `Overlay` with a `title()`, a branch in `render_dialog` and a line in the test `screen_readers_can_use_every_dialog`.
- **Two types are called `Role`.** In `app/` it is who wrote a message. For screen readers use `gpui::Role` there.
- **It runs on macOS, Windows and Linux.** Code under `cfg` for another system is not compiled on yours. Say so when you could not check it.
- GPUI changes often. Look into its source in `~/.cargo/registry/src/*/gpui-0.3.*` instead of guessing.

## Before you finish

Run the checks for the parts you changed, look at a screenshot when something looks different, and update `docs/` when people will notice the change. Say what you could not test.
