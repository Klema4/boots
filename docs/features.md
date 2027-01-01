# Features

- [Connectors](#connectors)
- [Discord](#chat-with-bots-on-discord)
- [Routines](#routines)
- [Asking another bot](#asking-another-bot)
- [OpenRouter keys and server models](#openrouter-keys-and-server-models)
- [Answers from your subscription](#answers-from-your-subscription)
- [Bot computers](#bot-computers)
- [Delegating work to CLI agents](#delegating-work-to-cli-agents)

## Connectors

**Connectors** in the app offers over 350 services: about 220 connectors built into the server and 142 remote MCP servers. Many MCP servers support **Sign in** without copying a token. If the server runs on another machine without `BOOTS_PUBLIC_URL`, the browser ends on an address that does not open. Copy that address back into Boots to finish.

New connectors are read-only until you allow changes.

## Chat with bots on Discord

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

## Routines

Ask a bot in chat to “Summarize my calendar every Monday and Wednesday at 08:00” or “Remind me tomorrow at 15:30 to call Alex”. Chat scheduling requires a provider that supports Boots tools. Scheduled tasks that need a model use the server’s OpenRouter key. Simple reminders run without a model.

The bot posts reminders and task results in the private chat where you scheduled them. A clock marks the routine name and local start time above each reply. You can reply there. If the original chat was deleted or the routine predates chat delivery, the next run uses the same bot’s most recent chat or starts one. While the bot is shared, new results stay in the owner’s private routine history.

Select a bot and open **Chats → Routines** in the right sidebar to see its schedule and last 20 results. An unread dot marks new results. Open the linked chat, run a task now, pause or resume it, edit it in chat, or delete it along with its run history. Deleting a routine keeps the messages already posted in chat.

The server checks for due tasks every five seconds, even with the desktop closed. Missed occurrences coalesce into one run on restart. Interrupted runs are marked failed after six minutes and are never automatically retried. Schedules use the saved time zone and support multiple local times, one-off dates, daily, weekly and monthly repeats. Nonexistent local times and missing month days are skipped. A repeated local time runs once.

Automated runs use the bot’s current built-in connectors. Writes require both an enabled write permission and the specific function listed in the routine. Custom MCP tools are excluded because they lack reliable read/write classification.

## Asking another bot

In a private chat, try “Ask Petra to review this title” and include the title. Click the centered row with both avatars above the answer to read the message and reply, including after reopening the chat. Press Escape or click **Close chat** to return. The exchange stays in the original conversation.

You can contact one other private bot you own per turn. Try “Have a three-round debate with Petra about the title.” A simple question defaults to one pair of messages. Discussions can run for up to 12 pairs (24 messages), with a separate model call for each reply. The recipient uses its own instructions without chat history, memory or tools. With server credits, the recipient uses its own chat model. A personal API connection uses your selected model throughout the discussion. Desktop uses the current provider and supports text-only turns for this feature.

## OpenRouter keys and server models

**For admins.** Open **Settings → Models**, turn on **Limit server models**, select one or more IDs and click **Save access**. The server enforces this list even for older clients. If an existing bot or role specifies a model outside the list, Boots uses the permitted global chat model or the first selected model. Choose specific model IDs to control costs. Routing aliases can choose different underlying models. Until you enable the limit, all models are available.

**For private chats.** In **Settings → Models → Personal model providers**, [choose a provider](model-providers.md), name the connection, enter the key and click **Save key**. For Kilo Free, use **Connect**. In the chat, click the logo beside Send or tap **+ → Models** on a phone. Choose the connection by name and select a model. Each device remembers the choice per bot. Private bots without a saved choice start with the last provider and model you used in a private chat. Shared bots never inherit this choice. Without a server OpenRouter key, Boots hides the server option and asks you to connect or select a provider before sending. Personal keys have their own catalog and work even without a server key. A failed request never switches to server credits. Personal turns skip automatic memory extraction and summarization.

The server encrypts personal keys in its database and decrypts them to call the selected provider. Only your account can list and use your keys through Boots. Use a server you trust and set a spending limit on each key. Discord and scheduled jobs use server credits.

## Writing and reading messages

On desktop, **Enter** sends and **Shift+Enter** adds a line. To use Enter for a new line, enable **Send with ⌘↩** on Mac or **Send with Ctrl+Enter** on other platforms. Double-click a word in a bubble and drag to select whole words.

Long replies appear as several messages. Each part can be copied, quoted or reacted to separately. Fenced code blocks stay together.

## Chat reactions

Bots can add an emoji to your message as part of a reply. Adding a reaction to a bot reply while the chat is idle lets your selected model respond or stay silent. This can use a model request. Removing a reaction makes no request to the model. Reaction replies have no tools.

## Answers from your subscription

To use a signed-in provider from a phone, enable it under **Settings → Models → Use on my phone** on the computer. Pair the phone with the same Boots account, open the chat and tap **+ → Models**. Choose a provider under **On your computer**. Boots uses the model selected for that bot on the computer when the provider matches. Otherwise it uses the provider default.

Keep the computer awake with Boots running. The computer connects out to the server over `/v1/models/desktop/{provider}`. The server relays prompts and answers. CLI credentials stay on the computer. Enable this only on a trusted server, since the connection lets it submit prompts. An offline or busy computer cannot accept a new request. Reconnect or select another model and send again.

Select a bot and click the logo beside Send. Choose a model under a signed-in provider. The checkmark shows the current choice. Use the effort dropdown beside a model to select a supported level. Boots starts at Medium when available and remembers the chosen model and level per bot. Click a provider heading to collapse its models. The list comes from the installed CLIs or local model servers. Copilot offers Auto and accepts a specific model ID in settings. **Retry** refreshes a failed listing without sending a chat.

For OpenCode, use **Copy login**, run the command in Terminal and click **Refresh**. Where available, use **Sign in** to start the provider's own login. If the browser does not open, go to **Provider settings** (also available in **Settings → Models**), copy the login command with **Copy command**, run it in Terminal and click **Refresh**. To specify a custom model ID, select the provider row in settings and click **Apply** after editing the model field. Clearing it restores the provider default.

Boots supplies the current model ID with each reply, including follow-up tool calls. For automatic selection, Codex and Claude Code can report the default ID. Antigravity does not label a default in its list. Select a specific model to make its ID available to the bot.

| Provider | Sign in locally | Check the account | Input |
|---|---|---|---|
| [Codex](https://developers.openai.com/codex/cli/) | `codex login` | `codex login status` | Text and current images |
| [Claude Code](https://code.claude.com/docs/en/setup) | `claude auth login` | `claude auth status` | Text and current images |
| [Antigravity CLI](https://antigravity.google/docs/getting-started/?tab=cli) | `agy login` | `agy login --status` | Text |
| [OpenCode CLI](https://opencode.ai/docs/cli/) | `opencode auth login` | `opencode auth list` | Text and files |
| [GitHub Copilot](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference) | `copilot login --web-flow` | Check the account in Copilot CLI | Text and files |
| [Ollama](https://docs.ollama.com/quickstart) | Start Ollama | `ollama list` | Text, images with vision models |
| [LM Studio](https://lmstudio.ai/docs/developer/openai-compat) | Start the local server | Load a chat model on port 1234 | Text, images with vision models |

See [model providers](model-providers.md) for account requirements and model defaults. Use recent official CLI builds. On macOS, Boots prefers the Codex CLI bundled with ChatGPT for both model discovery and replies. Boots also looks on PATH, in `~/.local/bin`, and in common macOS install locations, including Claude Desktop's bundled Claude Code and `~/Library/Application Support/Boots/bin`. A desktop app may require a separate CLI login. Each CLI manages its own credentials, quota, billing and history. Check which account is active and whether it uses paid credits.

The choice is saved per bot on this device. When available, **Boots server** returns to the server model. Signing out of Boots clears local choices and leaves the CLI accounts signed in. In a [shared chat](people.md), each person chooses independently. Scheduled jobs use the server. Simple reminders still work without an OpenRouter key.

For each local turn the paired server sends chat context, instructions, relevant memories and available tool descriptions over an authenticated WebSocket at `/v1/sessions/{id}/desktop`. The app passes that context and any current attachments to the selected CLI or local model server. Boots runs requested bot tools on the server and returns their results to the selected provider. Keep the app open until the reply finishes. Tool activity appears as it happens, then the final text appears together. Stopping a reply cannot undo completed actions.

Chat history remains on the Boots server. Switching providers can include earlier messages in the new provider’s context. Local turns skip automatic memory extraction and summarization through OpenRouter. Explicit memory saves and interactive questions remain available. A provider failure never retries via OpenRouter. If you use your own proxy, see [Reach it from outside](server.md#reach-a-server-at-home-from-outside).

## Bot computers

In **Settings → Computers**, admins can connect a **Linux server** over SSH or pair an independent Linux helper using HTTPS. Docker runs containers on Linux. For virtual machines with a separate kernel, use QEMU/KVM on an x86_64 Linux host. The optional local Lima VM runs Docker. Private bots can run short terminal commands and Python scripts in their own guest. Choose **Headless**, **On demand** (default) or **Desktop** for the next wake. In either graphical mode, use **Wake → Open desktop** for a live Xfce session. On request, vision-capable bots can inspect their desktop, click, type, use shortcuts, scroll and drag. **Take control** pauses new bot actions. For Docker, admins can enable **Web access → Public HTTPS** for all private bots while their computers are stopped. Enable [Vault connections](vault.md#use-postgresql-on-a-bots-computer) separately to let owners authorize PostgreSQL and HTTPS on Docker. See [host setup and limits](../server/runner-protocol.md#in-app-setup).

## Delegating work to CLI agents

The optional [runner protocol and admin limits](../server/runner-protocol.md) let a private chat queue a task for a local computer or a remote sandbox, check its result and request cancellation. This requires a separate runner. The server keeps this tool disabled until configured. See the [Worker setup guide (in Czech)](../vm-runner/worker/SETUP.md) for Docker and QEMU/KVM prerequisites.
