# Connectors Architecture

Connectors are split by responsibility so adding a new native integration or remote MCP preset stays small and self-contained:

```text
server/src/connectors/
├── mod.rs            # Shared types, DB queries, re-exports
├── catalog.rs        # Unified catalog lookup (providers + MCP presets)
├── crypto.rs         # AES-256-GCM encryption for credentials at rest
├── http.rs           # Shared reqwest client, validators, SSRF checks, HTML/XML helpers
├── oauth.rs          # OAuth 2.0 authorize URL, exchange, and token refresh
├── tools.rs          # Tool set builder, routine allowlist filter, execution dispatcher
├── mcp/
│   ├── mod.rs        # Streamable HTTP JSON-RPC 2.0 client (initialize, list w/ pagination, call)
│   └── directory.rs  # Curated directory of public & official hosted remote MCP endpoints
├── rest/
│   ├── mod.rs        # Runs the tools of REST services
│   ├── spec.rs       # Format of the tables
│   └── catalog/      # One TOML table for each service. Start here for a simple REST API
└── providers/
    ├── mod.rs        # Registry combining every domain module (single source of truth)
    ├── google.rs     # Gmail, Calendar, Drive, Tasks, Contacts, Docs, Sheets, YouTube
    ├── microsoft.rs  # Outlook Mail/Calendar, OneDrive, To Do
    ├── code_hosts.rs # GitHub, GitLab, Gitea/Forgejo/Codeberg, Bitbucket
    ├── project_mgmt.rs # Notion, Linear, Jira, Confluence, Asana, Trello, ClickUp, Todoist, Airtable, Monday, Shortcut, Coda
    ├── communication.rs # Slack, Discord, Telegram, Mattermost, Zulip, ntfy, Pushover, Resend, SendGrid, Mailgun, Zendesk
    ├── cloud_infra.rs # Cloudflare, Vercel, Netlify, Sentry, Datadog, PagerDuty, Grafana, DO, Render, Railway, Supabase, Neon, Turso, PostHog, LaunchDarkly, Home Assistant, Hugging Face
    ├── knowledge.rs  # Keyless public APIs: Wikipedia, Wikidata, arXiv, PubMed, OpenAlex, Crossref, Open Library, HN, Lobsters, Dictionary, REST Countries, RSS, Web Fetch, Wayback
    ├── packages.rs   # Keyless dev registries: npm, PyPI, crates.io, RubyGems, Packagist, NuGet, Maven Central, Docker Hub, OSV.dev, Stack Exchange
    ├── data_finance.rs # Open-Meteo, Frankfurter, CoinGecko, Coinbase, USGS, Open Food Facts, Stripe, HubSpot, Brave, Tavily, Exa, Firecrawl, Serper, Jina Reader, Wolfram, Twilio
    └── social_media.rs # Bluesky, Mastodon, Reddit, Dropbox, Spotify, TMDB
```

## Adding a new native connector
1. Pick the matching file in `providers/` (or add a new module and wire it in `providers/mod.rs`).
2. Add its entry to `catalog()`, tool schemas to `tools()`, credential/health check to `verify()`, and execution arms to `execute()`.
3. No SQL migration is required — `012_expand_connectors.sql` accepts any valid provider ID and `auth_kind` (`none`, `token`, `oauth`, `mcp_http`, `basic`).

## Adding a new public / hosted MCP preset
Append a `PresetDef` entry to `mcp/directory.rs`. Presets connect using `provider = "mcp"`, so multiple servers can be added simultaneously and `routine_tools()` automatically excludes them from autonomous scheduled writes.

## Discord
`server/src/discord/` lets people chat with bots through the token of their Discord connector. `mod.rs` holds the settings and running connections, `gateway.rs` the WebSocket, `chat.rs` messages and commands and `api.rs` the REST client that the connector tools also use. Set `BOOTS_DISCORD_API` to use another address, for example a fake one in tests.
