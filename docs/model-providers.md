# Model providers for private chats

Choose a provider for each private bot on each device. A personal connection works without a server OpenRouter key. Shared chats can use your [desktop subscription](features.md#answers-from-your-subscription). Discord, scheduled model calls and server task models use the [server configuration](features.md#openrouter-keys-and-server-models).

## Connect on desktop or mobile

1. On desktop, open **Settings → Models → Personal model providers** and choose **Provider**. On your phone, tap **+ → Models → Add provider** in your own private chat, or **Settings → Models → Add provider**. Search by name and select the provider.
2. Name the connection, enter the provider's API key or token and choose **Save key**. For a first chat without a key, choose **Kilo Free**, give it a name and choose **Connect**.
3. If you started in a chat on your phone, the model list opens after saving. Otherwise, open a private chat, click the icon beside Send on desktop or tap **+ → Models** on mobile, then open the connection. Select a model and send a short message to check your access.

If the provider list is missing, check that your Boots server is running version 0.2.0 or later. To use Claude with an API key on your phone, choose **Anthropic**. For Claude Code, Codex or Antigravity, enable **Use on my phone** on the connected computer, then choose the provider under **On your computer** in the phone’s model picker.

Saving a key stores it without making a billable test request. Some catalogs are public and include models that your plan cannot use. For most single-protocol APIs, you can enter an exact model or deployment ID if the catalog is missing or incomplete. Use the published IDs for mixed gateways and subscription routes. Image support depends on the selected model.

**Use Boots tools** lets the model request enabled bot actions. Turn it off when connecting a model that cannot call functions. It starts off for Kilo Free and is unavailable for Perplexity Sonar. To change it later, remove the connection and add it again. Removing a connection does not revoke the provider's key.

## Which account to use

These are separate choices in the picker. Check spending limits, overflow settings and model access with the provider before sending personal data. Terms and model lists change. The links below were reviewed on December 27, 2026.

| Choice | Credential and usage |
|---|---|
| [Command Code](https://commandcode.ai/docs/provider) | Use a Studio Provider API key. GOAT, Pro and Max include API access. [Go](https://commandcode.ai/docs/plans/go) excludes scripts and third-party clients. Boots uses the model's advertised API and a stable conversation ID. |
| [OpenCode Go](https://opencode.ai/docs/console/go/) | Use a Console key for an eligible Go workspace. Review **Use balance** in OpenCode if you want to avoid extra charges beyond the plan. |
| [OpenCode Console (Zen)](https://opencode.ai/docs/console/gateways/) | Use a Console key for pay-as-you-go models. Boots keeps the two catalogs separate, selects the model's API and sends a stable session ID. You can also use OpenCode CLI on your computer. |
| [Kilo Gateway](https://kilo.ai/docs/gateway/authentication) | Use a personal access token. Review [Kilo billing](https://kilo.ai/docs/gateway/usage-and-billing), any [linked keys](https://kilo.ai/docs/getting-started/byok) and [Kilo Pass credits](https://kilo.ai/pricing/kilo-pass/). |
| [Kilo Free](https://kilo.ai/docs/gateway/authentication) | No key. Boots only offers IDs ending in `:free` and sends no authorization header. Anonymous rate limits apply to the server's IP. |
| [ClinePass](https://docs.cline.bot/getting-started/clinepass) and [Cline credits](https://docs.cline.bot/api/getting-started) | Use an existing Cline API key. ClinePass uses its published `cline-pass/…` IDs. The credit route excludes them. [Cline closed new subscriptions and credit purchases](https://docs.cline.bot/joining-replit) and announced the end of both services for January 15, 2027. Boots disables both routes on that date UTC. You can still remove saved connections. |
| [Kimi Code](https://www.kimi.com/code/docs/en/kimi-code/models.html) | International membership key for [personal, interactive use](https://www.kimi.com/code/docs/en/kimi-code/community-guidelines.html). Check the exact ID because Kimi can substitute a default for a typo. The [Kimi API Platform](https://platform.kimi.ai/docs/get-your-api-key) preset uses a separate metered Moonshot key. |
| [MiniMax](https://platform.minimax.io/docs/m-plan/faq) | International M Plan key for interactive development or a metered API key. Check your plan's credit rules. |
| [Poe](https://creator.poe.com/docs/external-applications/openai-compatible-api), [Synthetic](https://dev.synthetic.new/docs/api/overview), [NanoGPT](https://docs.nano-gpt.com/introduction), [Featherless](https://featherless.ai/docs/completions) | Use each service's own key. Poe uses points. Synthetic uses your subscription quota. Choose **Subscription only** for a NanoGPT Pro key to avoid spending your balance. Check the models covered by your Featherless plan. |

### Other API accounts

Use an API credential issued by the selected service. A consumer chat login alone does not supply an API key.

- Direct APIs include [OpenAI](https://platform.openai.com/docs/api-reference/responses), [Anthropic](https://platform.claude.com/docs/en/api/messages), [Google Gemini](https://ai.google.dev/gemini-api/docs/openai), [Mistral](https://docs.mistral.ai/inference/conversations/chat-completion), DeepSeek, xAI, [Cohere](https://docs.cohere.com/docs/compatibility-api), Perplexity Sonar, [Ollama Cloud](https://docs.ollama.com/cloud) and [Z.ai](https://docs.z.ai/api-reference/introduction). Use the regular Z.ai API. Its [GLM Coding Plan](https://docs.z.ai/devpack/faq) limits access to approved products.
- Hosted inference includes [Groq](https://console.groq.com/docs/openai), [Cerebras](https://inference-docs.cerebras.ai/quickstart), [Together AI](https://docs.together.ai/docs/quickstart), [Fireworks AI](https://docs.fireworks.ai/tools-sdks/openai-compatibility), [Hugging Face](https://huggingface.co/docs/inference-providers/en/routing) with Inference Providers permission, [Nebius Token Factory](https://docs.tokenfactory.nebius.com/quickstart), [Chutes](https://chutes.ai/docs/api-reference/overview/), Alibaba Cloud Model Studio (Singapore), DeepInfra, Novita AI, Scaleway, Venice, NVIDIA NIM, SambaNova, SiliconFlow and Vercel AI Gateway. [OpenRouter](https://openrouter.ai/keys) remains available for personal and server use.

### Custom API

Choose **Custom · Chat Completions** or **Custom · Responses** for a Bearer token, or **Custom · Anthropic Messages** for an `x-api-key` service. Supply the public HTTPS API base including the version, such as `https://api.example.com/v1`. Boots appends the model and generation paths. The endpoint must support streaming. Custom connections require port 443 and reject embedded credentials, query strings, fragments, redirects and private network destinations.

Use a key issued specifically for that host. For example, [Bedrock Mantle](https://docs.aws.amazon.com/bedrock/latest/userguide/inference-chat-completions.html) supports Chat Completions with a Bedrock API key at `https://bedrock-mantle.<region>.api.aws/v1`. For [Azure OpenAI v1](https://learn.microsoft.com/azure/developer/ai/how-to/switching-endpoints), use the deployment name on a compatible Bearer endpoint. Boots does not sign cloud requests or refresh temporary cloud tokens.

## Use your computer

See [desktop login commands](features.md#answers-from-your-subscription) for Codex, Claude Code, Antigravity and the following options.

- **OpenCode CLI** uses local CLI accounts. Run `opencode auth login`, refresh and select a `provider/model` from the CLI list. Boots runs in a temporary directory with native tool permissions denied and project configuration disabled. Pick a model explicitly if the CLI has no free default.
- **GitHub Copilot** uses the official [Copilot CLI](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference) and your account's access. Sign in through the browser. Use Auto or select the provider row in Settings, enter a supported model ID and choose **Apply**. The separate [GitHub Models API was retired](https://docs.github.com/en/github-models).
- **Ollama** and **LM Studio** need a running, unauthenticated local server at `127.0.0.1:11434` or `127.0.0.1:1234`, respectively. Load a chat model and refresh. Boots uses the first listed chat model by default. Choose a downloaded model if you want inference on your device. Some servers also offer cloud models.

For OpenCode and Copilot, the status check detects installation. The CLI handles sign-in, permissions, history, quota and billing. Boots never asks you to copy a CLI session token.

To relay a desktop provider, enable **Use on my phone** for it and keep Boots running on the computer. Sign in to the same Boots account on the phone and choose **+ → Models → On your computer**. Select the model on the computer first. The relay uses that bot's selection if the provider matches, otherwise the provider default. Personal API connections work directly through your Boots server and need no running computer.

## Privacy and troubleshooting

Use a trusted Boots server over HTTPS. Both apps require HTTPS to save a key, except on localhost. If your phone connects over LAN HTTP, save the key on the server computer first and select the saved connection on your phone. The server stores personal API credentials and custom URLs encrypted and can decrypt them to contact the chosen service. Only the owner can list or use the connection through Boots. Clients receive the label, provider and ID. Never put secrets in a label. CLI credentials stay on the computer.

Boots stores chat history on the server even when inference is local. Switching providers may send existing context, relevant memories, attachments and tool results to the new provider. Personal and desktop turns skip automatic memory extraction and summarization. Boots does not retry failed turns with a different provider or the shared key. The provider may have its own routing or billing rules.

If a model fails, check the selected account and model, quota and endpoint. Try a short text-only message with tools disabled. When upgrading an existing deployment, update the server first. Existing OpenRouter keys keep their IDs. New connections require a server that supports the [multi-provider API](development.md).
