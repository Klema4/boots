use anyhow::Context;
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    base_url_or, int_arg, opt_token, require_base_url, require_secondary, require_token,
    require_username, send_json, str_arg, str_arg_opt, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "cloudflare".into(), name: "Cloudflare".into(), category: "Cloud & Infra".into(),
            description: "List Cloudflare zones, inspect DNS records, and create DNS entries.".into(),
            accent_hex: "#f38020".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "API Token".into(), token_placeholder: "Cloudflare API token".into(),
            setup_hint: "Create a scoped API Token in Cloudflare → My Profile → API Tokens (Zone:Read, DNS:Read, optional DNS:Edit).".into(),
            capabilities: vec!["List zones".into(), "List DNS records".into()],
            write_capabilities: vec!["Create DNS records".into()],
            tags: vec!["dns".into(), "cdn".into(), "workers".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "vercel".into(), name: "Vercel".into(), category: "Cloud & Infra".into(),
            description: "List Vercel projects, inspect deployments, and check deployment status.".into(),
            accent_hex: "#f5f5f5".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Access Token".into(), token_placeholder: "Vercel token".into(),
            setup_hint: "Generate a token in Vercel → Account Settings → Tokens.".into(),
            capabilities: vec!["List projects".into(), "List deployments".into(), "Get deployment details".into()],
            tags: vec!["hosting".into(), "deploy".into(), "frontend".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "netlify".into(), name: "Netlify".into(), category: "Cloud & Infra".into(),
            description: "Inspect Netlify sites and recent build deployments.".into(),
            accent_hex: "#00c7b7".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Personal Access Token".into(), token_placeholder: "nfp_…".into(),
            setup_hint: "Create a PAT in Netlify → User Settings → Applications → Personal access tokens.".into(),
            capabilities: vec!["List sites".into(), "List deploys".into()],
            tags: vec!["hosting".into(), "deploy".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "sentry".into(), name: "Sentry".into(), category: "Cloud & Infra".into(),
            description: "List Sentry organizations, projects, and unresolved issues/errors (cloud or self-hosted).".into(),
            accent_hex: "#a855f7".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Auth Token".into(), token_placeholder: "sntrys_…".into(),
            optional_base_url: true,
            base_url_label: Some("Sentry URL (optional, defaults to https://sentry.io)".into()),
            base_url_placeholder: Some("https://sentry.io".into()),
            default_base_url: Some("https://sentry.io".into()),
            setup_hint: "Create an internal token in Sentry → Settings → Auth Tokens with org:read, project:read, event:read.".into(),
            capabilities: vec!["List orgs & projects".into(), "List issues".into(), "Get issue details".into()],
            tags: vec!["errors".into(), "monitoring".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "datadog".into(), name: "Datadog".into(), category: "Cloud & Infra".into(),
            description: "List Datadog monitors, dashboards, and search recent logs.".into(),
            accent_hex: "#632ca6".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "DD API Key".into(), token_placeholder: "Datadog API key".into(),
            requires_secondary_secret: true,
            secondary_secret_label: Some("DD Application Key".into()),
            secondary_secret_placeholder: Some("Datadog App key".into()),
            optional_base_url: true,
            base_url_label: Some("API Site URL (EU: https://api.datadoghq.eu)".into()),
            base_url_placeholder: Some("https://api.datadoghq.com".into()),
            default_base_url: Some("https://api.datadoghq.com".into()),
            setup_hint: "Provide both Datadog API Key and Application Key from Organization Settings.".into(),
            capabilities: vec!["List monitors".into(), "List dashboards".into(), "Search logs".into()],
            tags: vec!["logs".into(), "metrics".into(), "apm".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "pagerduty".into(), name: "PagerDuty".into(), category: "Cloud & Infra".into(),
            description: "Inspect active incidents, services, on-call schedules, and post incident notes.".into(),
            accent_hex: "#06ac38".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "API Token".into(), token_placeholder: "PagerDuty REST API token".into(),
            setup_hint: "Generate a REST API key in PagerDuty → Integrations → API Access Keys.".into(),
            capabilities: vec!["List incidents".into(), "List services".into(), "List on-calls".into()],
            write_capabilities: vec!["Add incident note".into()],
            tags: vec!["incidents".into(), "oncall".into(), "alerts".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "grafana".into(), name: "Grafana".into(), category: "Cloud & Infra".into(),
            description: "Search Grafana dashboards, inspect datasources, and list alert rules.".into(),
            accent_hex: "#f46800".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Service Account Token".into(), token_placeholder: "glsa_…".into(),
            requires_base_url: true,
            base_url_label: Some("Grafana URL".into()),
            base_url_placeholder: Some("https://your-org.grafana.net".into()),
            setup_hint: "Create a Viewer Service Account token in Grafana → Administration → Users and access.".into(),
            capabilities: vec!["Search dashboards".into(), "List datasources".into()],
            tags: vec!["metrics".into(), "dashboards".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "digitalocean".into(), name: "DigitalOcean".into(), category: "Cloud & Infra".into(),
            description: "List DigitalOcean droplets, databases, App Platform apps, and domains.".into(),
            accent_hex: "#0080ff".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Personal Access Token".into(), token_placeholder: "dop_v1_…".into(),
            setup_hint: "Create a read-only token in DigitalOcean → API → Tokens/Keys.".into(),
            capabilities: vec!["List droplets".into(), "List databases & apps".into(), "List domains".into()],
            tags: vec!["cloud".into(), "vps".into(), "servers".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "render".into(), name: "Render".into(), category: "Cloud & Infra".into(),
            description: "List Render services and check recent deployment history.".into(),
            accent_hex: "#46e3b7".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "API Key".into(), token_placeholder: "rnd_…".into(),
            setup_hint: "Generate an API key in Render Dashboard → Account Settings → API Keys.".into(),
            capabilities: vec!["List services".into(), "List deploys".into()],
            tags: vec!["cloud".into(), "deploy".into(), "paas".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "railway".into(), name: "Railway".into(), category: "Cloud & Infra".into(),
            description: "List Railway projects and services via GraphQL API v2.".into(),
            accent_hex: "#c084fc".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "API Token".into(), token_placeholder: "Railway account token".into(),
            setup_hint: "Generate an API token in Railway → Account Settings → Tokens.".into(),
            capabilities: vec!["List projects & services".into()],
            tags: vec!["cloud".into(), "deploy".into(), "paas".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "supabase".into(), name: "Supabase".into(), category: "Cloud & Infra".into(),
            description: "List Supabase projects and inspect project metadata & edge functions.".into(),
            accent_hex: "#3ecf8e".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Management API PAT".into(), token_placeholder: "sbp_…".into(),
            setup_hint: "Generate a Personal Access Token in Supabase → Account → Access Tokens.".into(),
            capabilities: vec!["List projects".into(), "Get project info".into(), "List edge functions".into()],
            tags: vec!["postgres".into(), "database".into(), "backend".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "neon".into(), name: "Neon".into(), category: "Cloud & Infra".into(),
            description: "List Neon serverless Postgres projects and branches.".into(),
            accent_hex: "#00e599".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "API Key".into(), token_placeholder: "napi_…".into(),
            setup_hint: "Create an API key in Neon Console → Account Settings → API Keys.".into(),
            capabilities: vec!["List projects".into(), "List branches".into()],
            tags: vec!["postgres".into(), "database".into(), "serverless".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "turso".into(), name: "Turso".into(), category: "Cloud & Infra".into(),
            description: "List Turso / libSQL edge databases and inspect usage stats.".into(),
            accent_hex: "#4ff8d2".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Platform API Token".into(), token_placeholder: "eyJ…".into(),
            requires_username: true,
            username_label: Some("Organization Slug".into()),
            username_placeholder: Some("my-org".into()),
            setup_hint: "Mint a token via `turso auth api-tokens mint` and enter your Turso org slug.".into(),
            capabilities: vec!["List databases".into(), "Get database usage".into()],
            tags: vec!["sqlite".into(), "libsql".into(), "database".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "posthog".into(), name: "PostHog".into(), category: "Cloud & Infra".into(),
            description: "List PostHog projects, saved insights, and feature flags (US/EU/self-hosted).".into(),
            accent_hex: "#f54e00".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Personal API Key".into(), token_placeholder: "phx_…".into(),
            optional_base_url: true,
            base_url_label: Some("PostHog URL (EU: https://eu.posthog.com)".into()),
            base_url_placeholder: Some("https://us.posthog.com".into()),
            default_base_url: Some("https://us.posthog.com".into()),
            setup_hint: "Create a personal API key in PostHog → Settings → Personal API keys.".into(),
            capabilities: vec!["List projects".into(), "List insights".into(), "List feature flags".into()],
            tags: vec!["analytics".into(), "feature-flags".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "launchdarkly".into(), name: "LaunchDarkly".into(), category: "Cloud & Infra".into(),
            description: "List LaunchDarkly projects and inspect feature flags.".into(),
            accent_hex: "#405bff".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "API Access Token".into(), token_placeholder: "api-…".into(),
            setup_hint: "Create a Reader access token in LaunchDarkly → Account Settings → Authorization.".into(),
            capabilities: vec!["List projects".into(), "List feature flags".into()],
            tags: vec!["feature-flags".into(), "devops".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "home_assistant".into(), name: "Home Assistant".into(), category: "Cloud & Infra".into(),
            description: "Inspect smart-home entity states and optionally call Home Assistant services.".into(),
            accent_hex: "#41bdf5".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Long-Lived Access Token".into(), token_placeholder: "eyJ…".into(),
            requires_base_url: true,
            base_url_label: Some("Home Assistant URL".into()),
            base_url_placeholder: Some("http://homeassistant.local:8123".into()),
            setup_hint: "Generate a Long-Lived Access Token in Home Assistant → Profile → Security.".into(),
            capabilities: vec!["List entity states".into(), "Get entity state".into()],
            write_capabilities: vec!["Call Home Assistant services".into()],
            tags: vec!["smart-home".into(), "iot".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "huggingface".into(), name: "Hugging Face".into(), category: "AI & Search".into(),
            description: "Search public Hugging Face models, datasets, Spaces, and daily AI papers (key optional).".into(),
            accent_hex: "#ffd21e".into(), auth_methods: vec!["none".into(), "token".into()],
            supports_write: false, requires_token: false,
            token_label: "HF Access Token (optional)".into(), token_placeholder: "hf_… (optional for public Hub)".into(),
            setup_hint: "Works publicly without a token! Optionally paste an hf_… token to access gated/private repos.".into(),
            capabilities: vec!["Search models".into(), "Search datasets".into(), "Search Spaces".into(), "Daily papers".into()],
            tags: vec!["public".into(), "no-auth".into(), "ai".into(), "ml".into(), "models".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "cloudflare" => vec![
            make_tool("cloudflare_list_zones", "List Cloudflare DNS zones.", json!({ "type": "object", "properties": {} }), false),
            make_tool("cloudflare_list_dns", "List DNS records for a Cloudflare zone ID.", json!({ "type": "object", "required": ["zone_id"], "properties": { "zone_id": { "type": "string" } } }), false),
            make_tool("cloudflare_create_dns", "Create a DNS record in a Cloudflare zone.", json!({ "type": "object", "required": ["zone_id", "type", "name", "content"], "properties": { "zone_id": { "type": "string" }, "type": { "type": "string" }, "name": { "type": "string" }, "content": { "type": "string" }, "proxied": { "type": "boolean" } } }), true),
        ],
        "vercel" => vec![
            make_tool("vercel_list_projects", "List Vercel projects.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("vercel_list_deployments", "List recent Vercel deployments.", json!({ "type": "object", "properties": { "project_id": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "netlify" => vec![
            make_tool("netlify_list_sites", "List Netlify sites.", json!({ "type": "object", "properties": {} }), false),
            make_tool("netlify_list_deploys", "List recent deploys for a Netlify site ID.", json!({ "type": "object", "required": ["site_id"], "properties": { "site_id": { "type": "string" } } }), false),
        ],
        "sentry" => vec![
            make_tool("sentry_list_orgs", "List Sentry organizations.", json!({ "type": "object", "properties": {} }), false),
            make_tool("sentry_list_projects", "List projects in a Sentry organization slug.", json!({ "type": "object", "required": ["org_slug"], "properties": { "org_slug": { "type": "string" } } }), false),
            make_tool("sentry_list_issues", "List recent issues in a Sentry project.", json!({ "type": "object", "required": ["org_slug", "project_slug"], "properties": { "org_slug": { "type": "string" }, "project_slug": { "type": "string" }, "query": { "type": "string" } } }), false),
        ],
        "datadog" => vec![
            make_tool("datadog_list_monitors", "List Datadog monitors.", json!({ "type": "object", "properties": {} }), false),
            make_tool("datadog_list_dashboards", "List Datadog dashboards.", json!({ "type": "object", "properties": {} }), false),
            make_tool("datadog_search_logs", "Search recent Datadog logs.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "pagerduty" => vec![
            make_tool("pagerduty_list_incidents", "List PagerDuty incidents.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("pagerduty_list_services", "List PagerDuty services.", json!({ "type": "object", "properties": {} }), false),
            make_tool("pagerduty_list_oncalls", "List current PagerDuty on-call responders.", json!({ "type": "object", "properties": {} }), false),
            make_tool("pagerduty_add_note", "Add a note to a PagerDuty incident ID.", json!({ "type": "object", "required": ["incident_id", "content"], "properties": { "incident_id": { "type": "string" }, "content": { "type": "string" } } }), true),
        ],
        "grafana" => vec![
            make_tool("grafana_search_dashboards", "Search Grafana dashboards.", json!({ "type": "object", "properties": { "query": { "type": "string" } } }), false),
            make_tool("grafana_list_datasources", "List configured Grafana datasources.", json!({ "type": "object", "properties": {} }), false),
        ],
        "digitalocean" => vec![
            make_tool("do_list_droplets", "List DigitalOcean droplets.", json!({ "type": "object", "properties": {} }), false),
            make_tool("do_list_apps", "List DigitalOcean App Platform apps.", json!({ "type": "object", "properties": {} }), false),
            make_tool("do_list_databases", "List DigitalOcean managed databases.", json!({ "type": "object", "properties": {} }), false),
            make_tool("do_list_domains", "List DigitalOcean DNS domains.", json!({ "type": "object", "properties": {} }), false),
        ],
        "render" => vec![
            make_tool("render_list_services", "List Render services.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("render_list_deploys", "List recent deploys for a Render service ID.", json!({ "type": "object", "required": ["service_id"], "properties": { "service_id": { "type": "string" } } }), false),
        ],
        "railway" => vec![
            make_tool("railway_list_projects", "List Railway projects and services.", json!({ "type": "object", "properties": {} }), false),
        ],
        "supabase" => vec![
            make_tool("supabase_list_projects", "List Supabase projects.", json!({ "type": "object", "properties": {} }), false),
            make_tool("supabase_get_project", "Get Supabase project details by ref.", json!({ "type": "object", "required": ["project_ref"], "properties": { "project_ref": { "type": "string" } } }), false),
            make_tool("supabase_list_functions", "List edge functions in a Supabase project ref.", json!({ "type": "object", "required": ["project_ref"], "properties": { "project_ref": { "type": "string" } } }), false),
        ],
        "neon" => vec![
            make_tool("neon_list_projects", "List Neon Postgres projects.", json!({ "type": "object", "properties": {} }), false),
            make_tool("neon_list_branches", "List branches inside a Neon project ID.", json!({ "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" } } }), false),
        ],
        "turso" => vec![
            make_tool("turso_list_databases", "List Turso databases in the configured org.", json!({ "type": "object", "properties": {} }), false),
            make_tool("turso_get_usage", "Get usage statistics for a Turso database name.", json!({ "type": "object", "required": ["database"], "properties": { "database": { "type": "string" } } }), false),
        ],
        "posthog" => vec![
            make_tool("posthog_list_projects", "List PostHog projects.", json!({ "type": "object", "properties": {} }), false),
            make_tool("posthog_list_insights", "List saved insights in a PostHog project ID.", json!({ "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" } } }), false),
            make_tool("posthog_list_flags", "List feature flags in a PostHog project ID.", json!({ "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" } } }), false),
        ],
        "launchdarkly" => vec![
            make_tool("ld_list_projects", "List LaunchDarkly projects.", json!({ "type": "object", "properties": {} }), false),
            make_tool("ld_list_flags", "List feature flags in a LaunchDarkly project key.", json!({ "type": "object", "required": ["project_key"], "properties": { "project_key": { "type": "string" } } }), false),
        ],
        "home_assistant" => vec![
            make_tool("ha_list_states", "List Home Assistant entity states (optionally filter by domain prefix like 'light.').", json!({ "type": "object", "properties": { "prefix": { "type": "string" } } }), false),
            make_tool("ha_get_state", "Get state of a single Home Assistant entity_id.", json!({ "type": "object", "required": ["entity_id"], "properties": { "entity_id": { "type": "string" } } }), false),
            make_tool("ha_call_service", "Call a Home Assistant service (domain, service, service_data JSON).", json!({ "type": "object", "required": ["domain", "service"], "properties": { "domain": { "type": "string" }, "service": { "type": "string" }, "data": { "type": "object" } } }), true),
        ],
        "huggingface" => vec![
            make_tool("hf_search_models", "Search Hugging Face Hub models.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("hf_search_datasets", "Search Hugging Face Hub datasets.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("hf_search_spaces", "Search Hugging Face Spaces.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("hf_daily_papers", "List trending AI papers on Hugging Face Daily Papers.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
        ],
        _ => return None,
    })
}

pub async fn verify(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> Option<anyhow::Result<VerificationOutcome>> {
    let next_config = config.clone();
    let res = match provider {
        "cloudflare" => async {
            let tok = require_token(secrets, "Cloudflare")?;
            let body = send_json(client.get("https://api.cloudflare.com/client/v4/user/tokens/verify").bearer_auth(tok), "Cloudflare").await?;
            let st = body.pointer("/result/status").and_then(|v| v.as_str()).unwrap_or("active");
            Ok(VerificationOutcome { account_label: format!("Token {st}"), config: next_config })
        }.await,
        "vercel" => async {
            let tok = require_token(secrets, "Vercel")?;
            let body = send_json(client.get("https://api.vercel.com/v2/user").bearer_auth(tok), "Vercel").await?;
            let name = body.pointer("/user/username").or_else(|| body.pointer("/user/email")).and_then(|v| v.as_str()).unwrap_or("vercel");
            Ok(VerificationOutcome { account_label: format!("@{name}"), config: next_config })
        }.await,
        "netlify" => async {
            let tok = require_token(secrets, "Netlify")?;
            let body = send_json(client.get("https://api.netlify.com/api/v1/user").bearer_auth(tok), "Netlify").await?;
            let name = body.get("email").or_else(|| body.get("full_name")).and_then(|v| v.as_str()).unwrap_or("Netlify");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "sentry" => async {
            let base = base_url_or(config, "https://sentry.io");
            let tok = require_token(secrets, "Sentry")?;
            let body = send_json(client.get(format!("{base}/api/0/organizations/")).bearer_auth(tok), "Sentry").await?;
            let count = body.as_array().map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} org(s)"), config: next_config })
        }.await,
        "datadog" => async {
            let base = base_url_or(config, "https://api.datadoghq.com");
            let api = require_token(secrets, "Datadog API key")?;
            let app = require_secondary(secrets, "Datadog App key")?;
            let _ = send_json(client.get(format!("{base}/api/v1/validate")).header("DD-API-KEY", api).header("DD-APPLICATION-KEY", app), "Datadog").await?;
            Ok(VerificationOutcome { account_label: "Datadog verified".into(), config: next_config })
        }.await,
        "pagerduty" => async {
            let tok = require_token(secrets, "PagerDuty")?;
            let body = send_json(client.get("https://api.pagerduty.com/users/me").header("Authorization", format!("Token token={tok}")).header("Accept", "application/vnd.pagerduty+json;version=2"), "PagerDuty").await?;
            let name = body.pointer("/user/email").or_else(|| body.pointer("/user/name")).and_then(|v| v.as_str()).unwrap_or("PagerDuty");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "grafana" => async {
            let base = require_base_url(config, "Grafana URL")?;
            let tok = require_token(secrets, "Grafana")?;
            let _ = send_json(client.get(format!("{base}/api/health")).bearer_auth(tok), "Grafana").await?;
            Ok(VerificationOutcome { account_label: base, config: next_config })
        }.await,
        "digitalocean" => async {
            let tok = require_token(secrets, "DigitalOcean")?;
            let body = send_json(client.get("https://api.digitalocean.com/v2/account").bearer_auth(tok), "DigitalOcean").await?;
            let email = body.pointer("/account/email").and_then(|v| v.as_str()).unwrap_or("DigitalOcean");
            Ok(VerificationOutcome { account_label: email.to_string(), config: next_config })
        }.await,
        "render" => async {
            let tok = require_token(secrets, "Render")?;
            let body = send_json(client.get("https://api.render.com/v1/services?limit=1").bearer_auth(tok), "Render").await?;
            let _ = body.as_array();
            Ok(VerificationOutcome { account_label: "Render verified".into(), config: next_config })
        }.await,
        "railway" => async {
            let tok = require_token(secrets, "Railway")?;
            let body = send_json(client.post("https://backboard.railway.com/graphql/v2").bearer_auth(tok).json(&json!({ "query": "{ me { email name } }" })), "Railway").await?;
            let name = body.pointer("/data/me/email").or_else(|| body.pointer("/data/me/name")).and_then(|v| v.as_str()).unwrap_or("Railway");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "supabase" => async {
            let tok = require_token(secrets, "Supabase")?;
            let body = send_json(client.get("https://api.supabase.com/v1/projects").bearer_auth(tok), "Supabase").await?;
            let count = body.as_array().map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} project(s)"), config: next_config })
        }.await,
        "neon" => async {
            let tok = require_token(secrets, "Neon")?;
            let body = send_json(client.get("https://console.neon.tech/api/v2/projects").bearer_auth(tok), "Neon").await?;
            let count = body.get("projects").and_then(|v| v.as_array()).map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} project(s)"), config: next_config })
        }.await,
        "turso" => async {
            let org = require_username(config, "Turso org slug")?;
            let tok = require_token(secrets, "Turso")?;
            let body = send_json(client.get(format!("https://api.turso.tech/v1/organizations/{org}/databases")).bearer_auth(tok), "Turso").await?;
            let count = body.get("databases").and_then(|v| v.as_array()).map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{org} ({count} dbs)"), config: next_config })
        }.await,
        "posthog" => async {
            let base = base_url_or(config, "https://us.posthog.com");
            let tok = require_token(secrets, "PostHog")?;
            let body = send_json(client.get(format!("{base}/api/projects/")).bearer_auth(tok), "PostHog").await?;
            let count = body.get("results").and_then(|v| v.as_array()).map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} project(s)"), config: next_config })
        }.await,
        "launchdarkly" => async {
            let tok = require_token(secrets, "LaunchDarkly")?;
            let body = send_json(client.get("https://app.launchdarkly.com/api/v2/projects").header("Authorization", tok), "LaunchDarkly").await?;
            let count = body.get("items").and_then(|v| v.as_array()).map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} project(s)"), config: next_config })
        }.await,
        "home_assistant" => async {
            let base = require_base_url(config, "Home Assistant URL")?;
            let tok = require_token(secrets, "Home Assistant")?;
            let body = send_json(client.get(format!("{base}/api/config")).bearer_auth(tok), "Home Assistant").await?;
            let name = body.get("location_name").and_then(|v| v.as_str()).unwrap_or("Home Assistant");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "huggingface" => async {
            let mut req = client.get("https://huggingface.co/api/models?limit=1&sort=downloads");
            if let Some(tok) = opt_token(secrets) { req = req.bearer_auth(tok); }
            let _ = send_json(req, "Hugging Face").await?;
            let label = if opt_token(secrets).is_some() { "Authenticated Hub" } else { "Public Hub (no key)" };
            Ok(VerificationOutcome { account_label: label.into(), config: next_config })
        }.await,
        _ => return None,
    };
    Some(res)
}

pub async fn execute(
    client: &Client,
    _provider: &str,
    tool_name: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    args: &Value,
) -> Option<anyhow::Result<Value>> {
    let token = opt_token(secrets);
    let res = match tool_name {
        "cloudflare_list_zones" => async {
            send_json(client.get("https://api.cloudflare.com/client/v4/zones").bearer_auth(token.context("Cloudflare token missing")?), "Cloudflare").await
        }.await,
        "cloudflare_list_dns" => async {
            let zid = validate_path_id(str_arg(args, "zone_id")?)?;
            send_json(client.get(format!("https://api.cloudflare.com/client/v4/zones/{zid}/dns_records?per_page=50")).bearer_auth(token.context("Cloudflare token missing")?), "Cloudflare").await
        }.await,
        "cloudflare_create_dns" => async {
            let zid = validate_path_id(str_arg(args, "zone_id")?)?;
            let proxied = args.get("proxied").and_then(|v| v.as_bool()).unwrap_or(false);
            send_json(client.post(format!("https://api.cloudflare.com/client/v4/zones/{zid}/dns_records")).bearer_auth(token.context("Cloudflare token missing")?).json(&json!({
                "type": str_arg(args, "type")?, "name": str_arg(args, "name")?, "content": str_arg(args, "content")?, "proxied": proxied,
            })), "Cloudflare").await
        }.await,
        "vercel_list_projects" => async {
            let limit = int_arg(args, "limit", 20, 1, 50);
            send_json(client.get(format!("https://api.vercel.com/v9/projects?limit={limit}")).bearer_auth(token.context("Vercel token missing")?), "Vercel").await
        }.await,
        "vercel_list_deployments" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut url = Url::parse("https://api.vercel.com/v6/deployments")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("limit", &limit.to_string());
                if let Some(pid) = str_arg_opt(args, "project_id").filter(|s| !s.trim().is_empty()) { q.append_pair("projectId", pid); }
            }
            send_json(client.get(url).bearer_auth(token.context("Vercel token missing")?), "Vercel").await
        }.await,
        "netlify_list_sites" => async {
            send_json(client.get("https://api.netlify.com/api/v1/sites?per_page=20").bearer_auth(token.context("Netlify token missing")?), "Netlify").await
        }.await,
        "netlify_list_deploys" => async {
            let sid = validate_path_id(str_arg(args, "site_id")?)?;
            send_json(client.get(format!("https://api.netlify.com/api/v1/sites/{sid}/deploys?per_page=15")).bearer_auth(token.context("Netlify token missing")?), "Netlify").await
        }.await,
        "sentry_list_orgs" => async {
            let base = base_url_or(config, "https://sentry.io");
            send_json(client.get(format!("{base}/api/0/organizations/")).bearer_auth(token.context("Sentry token missing")?), "Sentry").await
        }.await,
        "sentry_list_projects" => async {
            let base = base_url_or(config, "https://sentry.io");
            let org = validate_path_id(str_arg(args, "org_slug")?)?;
            send_json(client.get(format!("{base}/api/0/organizations/{org}/projects/")).bearer_auth(token.context("Sentry token missing")?), "Sentry").await
        }.await,
        "sentry_list_issues" => async {
            let base = base_url_or(config, "https://sentry.io");
            let org = validate_path_id(str_arg(args, "org_slug")?)?;
            let proj = validate_path_id(str_arg(args, "project_slug")?)?;
            let mut url = Url::parse(&format!("{base}/api/0/projects/{org}/{proj}/issues/"))?;
            if let Some(q) = str_arg_opt(args, "query").filter(|s| !s.trim().is_empty()) { url.query_pairs_mut().append_pair("query", q); }
            send_json(client.get(url).bearer_auth(token.context("Sentry token missing")?), "Sentry").await
        }.await,
        "datadog_list_monitors" => async {
            let base = base_url_or(config, "https://api.datadoghq.com");
            let api = require_token(secrets, "Datadog API key")?;
            let app = require_secondary(secrets, "Datadog App key")?;
            send_json(client.get(format!("{base}/api/v1/monitor?page_size=25")).header("DD-API-KEY", api).header("DD-APPLICATION-KEY", app), "Datadog").await
        }.await,
        "datadog_list_dashboards" => async {
            let base = base_url_or(config, "https://api.datadoghq.com");
            let api = require_token(secrets, "Datadog API key")?;
            let app = require_secondary(secrets, "Datadog App key")?;
            send_json(client.get(format!("{base}/api/v1/dashboard")).header("DD-API-KEY", api).header("DD-APPLICATION-KEY", app), "Datadog").await
        }.await,
        "datadog_search_logs" => async {
            let base = base_url_or(config, "https://api.datadoghq.com");
            let api = require_token(secrets, "Datadog API key")?;
            let app = require_secondary(secrets, "Datadog App key")?;
            let limit = int_arg(args, "limit", 15, 1, 50);
            send_json(client.post(format!("{base}/api/v2/logs/events/search")).header("DD-API-KEY", api).header("DD-APPLICATION-KEY", app).json(&json!({
                "filter": { "query": str_arg(args, "query")?, "from": "now-1h", "to": "now" }, "page": { "limit": limit }
            })), "Datadog").await
        }.await,
        "pagerduty_list_incidents" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            send_json(client.get(format!("https://api.pagerduty.com/incidents?limit={limit}")).header("Authorization", format!("Token token={}", token.context("PagerDuty token missing")?)).header("Accept", "application/vnd.pagerduty+json;version=2"), "PagerDuty").await
        }.await,
        "pagerduty_list_services" => async {
            send_json(client.get("https://api.pagerduty.com/services?limit=25").header("Authorization", format!("Token token={}", token.context("PagerDuty token missing")?)).header("Accept", "application/vnd.pagerduty+json;version=2"), "PagerDuty").await
        }.await,
        "pagerduty_list_oncalls" => async {
            send_json(client.get("https://api.pagerduty.com/oncalls?limit=25").header("Authorization", format!("Token token={}", token.context("PagerDuty token missing")?)).header("Accept", "application/vnd.pagerduty+json;version=2"), "PagerDuty").await
        }.await,
        "pagerduty_add_note" => async {
            let iid = validate_path_id(str_arg(args, "incident_id")?)?;
            send_json(client.post(format!("https://api.pagerduty.com/incidents/{iid}/notes")).header("Authorization", format!("Token token={}", token.context("PagerDuty token missing")?)).header("Accept", "application/vnd.pagerduty+json;version=2").json(&json!({ "note": { "content": str_arg(args, "content")? } })), "PagerDuty").await
        }.await,
        "grafana_search_dashboards" => async {
            let base = require_base_url(config, "Grafana URL")?;
            let mut url = Url::parse(&format!("{base}/api/search"))?;
            if let Some(q) = str_arg_opt(args, "query").filter(|s| !s.trim().is_empty()) { url.query_pairs_mut().append_pair("query", q); }
            send_json(client.get(url).bearer_auth(token.context("Grafana token missing")?), "Grafana").await
        }.await,
        "grafana_list_datasources" => async {
            let base = require_base_url(config, "Grafana URL")?;
            send_json(client.get(format!("{base}/api/datasources")).bearer_auth(token.context("Grafana token missing")?), "Grafana").await
        }.await,
        "do_list_droplets" => async { send_json(client.get("https://api.digitalocean.com/v2/droplets?per_page=25").bearer_auth(token.context("DigitalOcean token missing")?), "DigitalOcean").await }.await,
        "do_list_apps" => async { send_json(client.get("https://api.digitalocean.com/v2/apps?per_page=25").bearer_auth(token.context("DigitalOcean token missing")?), "DigitalOcean").await }.await,
        "do_list_databases" => async { send_json(client.get("https://api.digitalocean.com/v2/databases?per_page=25").bearer_auth(token.context("DigitalOcean token missing")?), "DigitalOcean").await }.await,
        "do_list_domains" => async { send_json(client.get("https://api.digitalocean.com/v2/domains?per_page=25").bearer_auth(token.context("DigitalOcean token missing")?), "DigitalOcean").await }.await,
        "render_list_services" => async {
            let limit = int_arg(args, "limit", 20, 1, 50);
            send_json(client.get(format!("https://api.render.com/v1/services?limit={limit}")).bearer_auth(token.context("Render token missing")?), "Render").await
        }.await,
        "render_list_deploys" => async {
            let sid = validate_path_id(str_arg(args, "service_id")?)?;
            send_json(client.get(format!("https://api.render.com/v1/services/{sid}/deploys?limit=10")).bearer_auth(token.context("Render token missing")?), "Render").await
        }.await,
        "railway_list_projects" => async {
            send_json(client.post("https://backboard.railway.com/graphql/v2").bearer_auth(token.context("Railway token missing")?).json(&json!({ "query": "{ projects(first: 20) { edges { node { id name services { edges { node { id name } } } } } } }" })), "Railway").await
        }.await,
        "supabase_list_projects" => async { send_json(client.get("https://api.supabase.com/v1/projects").bearer_auth(token.context("Supabase token missing")?), "Supabase").await }.await,
        "supabase_get_project" => async {
            let r = validate_path_id(str_arg(args, "project_ref")?)?;
            send_json(client.get(format!("https://api.supabase.com/v1/projects/{r}")).bearer_auth(token.context("Supabase token missing")?), "Supabase").await
        }.await,
        "supabase_list_functions" => async {
            let r = validate_path_id(str_arg(args, "project_ref")?)?;
            send_json(client.get(format!("https://api.supabase.com/v1/projects/{r}/functions")).bearer_auth(token.context("Supabase token missing")?), "Supabase").await
        }.await,
        "neon_list_projects" => async { send_json(client.get("https://console.neon.tech/api/v2/projects").bearer_auth(token.context("Neon token missing")?), "Neon").await }.await,
        "neon_list_branches" => async {
            let pid = validate_path_id(str_arg(args, "project_id")?)?;
            send_json(client.get(format!("https://console.neon.tech/api/v2/projects/{pid}/branches")).bearer_auth(token.context("Neon token missing")?), "Neon").await
        }.await,
        "turso_list_databases" => async {
            let org = require_username(config, "Turso org slug")?;
            send_json(client.get(format!("https://api.turso.tech/v1/organizations/{org}/databases")).bearer_auth(token.context("Turso token missing")?), "Turso").await
        }.await,
        "turso_get_usage" => async {
            let org = require_username(config, "Turso org slug")?;
            let db = validate_path_id(str_arg(args, "database")?)?;
            send_json(client.get(format!("https://api.turso.tech/v1/organizations/{org}/databases/{db}/usage")).bearer_auth(token.context("Turso token missing")?), "Turso").await
        }.await,
        "posthog_list_projects" => async {
            let base = base_url_or(config, "https://us.posthog.com");
            send_json(client.get(format!("{base}/api/projects/")).bearer_auth(token.context("PostHog token missing")?), "PostHog").await
        }.await,
        "posthog_list_insights" => async {
            let base = base_url_or(config, "https://us.posthog.com");
            let pid = validate_path_id(str_arg(args, "project_id")?)?;
            send_json(client.get(format!("{base}/api/projects/{pid}/insights/?limit=20")).bearer_auth(token.context("PostHog token missing")?), "PostHog").await
        }.await,
        "posthog_list_flags" => async {
            let base = base_url_or(config, "https://us.posthog.com");
            let pid = validate_path_id(str_arg(args, "project_id")?)?;
            send_json(client.get(format!("{base}/api/projects/{pid}/feature_flags/?limit=25")).bearer_auth(token.context("PostHog token missing")?), "PostHog").await
        }.await,
        "ld_list_projects" => async {
            send_json(client.get("https://app.launchdarkly.com/api/v2/projects").header("Authorization", token.context("LaunchDarkly token missing")?), "LaunchDarkly").await
        }.await,
        "ld_list_flags" => async {
            let pk = validate_path_id(str_arg(args, "project_key")?)?;
            send_json(client.get(format!("https://app.launchdarkly.com/api/v2/flags/{pk}?limit=25")).header("Authorization", token.context("LaunchDarkly token missing")?), "LaunchDarkly").await
        }.await,
        "ha_list_states" => async {
            let base = require_base_url(config, "Home Assistant URL")?;
            let val = send_json(client.get(format!("{base}/api/states")).bearer_auth(token.context("Home Assistant token missing")?), "Home Assistant").await?;
            let prefix = str_arg_opt(args, "prefix").unwrap_or("").trim();
            let items: Vec<Value> = val.as_array().into_iter().flatten().filter(|e| {
                prefix.is_empty() || e.get("entity_id").and_then(|v| v.as_str()).is_some_and(|id| id.starts_with(prefix))
            }).take(50).map(|e| json!({ "entity_id": e.get("entity_id"), "state": e.get("state"), "name": e.pointer("/attributes/friendly_name") })).collect();
            Ok(json!({ "states": items }))
        }.await,
        "ha_get_state" => async {
            let base = require_base_url(config, "Home Assistant URL")?;
            let eid = validate_path_id(str_arg(args, "entity_id")?)?;
            send_json(client.get(format!("{base}/api/states/{eid}")).bearer_auth(token.context("Home Assistant token missing")?), "Home Assistant").await
        }.await,
        "ha_call_service" => async {
            let base = require_base_url(config, "Home Assistant URL")?;
            let domain = validate_path_id(str_arg(args, "domain")?)?;
            let svc = validate_path_id(str_arg(args, "service")?)?;
            let data = args.get("data").cloned().unwrap_or_else(|| json!({}));
            send_json(client.post(format!("{base}/api/services/{domain}/{svc}")).bearer_auth(token.context("Home Assistant token missing")?).json(&data), "Home Assistant").await
        }.await,
        "hf_search_models" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let mut url = Url::parse("https://huggingface.co/api/models")?;
            url.query_pairs_mut().append_pair("search", str_arg(args, "query")?).append_pair("sort", "downloads").append_pair("limit", &limit.to_string());
            let mut req = client.get(url);
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let val = send_json(req, "Hugging Face").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().map(|m| json!({ "id": m.get("id"), "downloads": m.get("downloads"), "likes": m.get("likes"), "pipeline_tag": m.get("pipeline_tag") })).collect();
            Ok(json!({ "models": items }))
        }.await,
        "hf_search_datasets" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let mut url = Url::parse("https://huggingface.co/api/datasets")?;
            url.query_pairs_mut().append_pair("search", str_arg(args, "query")?).append_pair("sort", "downloads").append_pair("limit", &limit.to_string());
            let mut req = client.get(url);
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let val = send_json(req, "Hugging Face").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().map(|m| json!({ "id": m.get("id"), "downloads": m.get("downloads"), "likes": m.get("likes") })).collect();
            Ok(json!({ "datasets": items }))
        }.await,
        "hf_search_spaces" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let mut url = Url::parse("https://huggingface.co/api/spaces")?;
            url.query_pairs_mut().append_pair("search", str_arg(args, "query")?).append_pair("sort", "likes").append_pair("limit", &limit.to_string());
            let mut req = client.get(url);
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let val = send_json(req, "Hugging Face").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().map(|m| json!({ "id": m.get("id"), "likes": m.get("likes"), "sdk": m.get("sdk") })).collect();
            Ok(json!({ "spaces": items }))
        }.await,
        "hf_daily_papers" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let val = send_json(client.get(format!("https://huggingface.co/api/daily_papers?limit={limit}")), "Hugging Face").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().map(|p| json!({ "title": p.get("title"), "id": p.pointer("/paper/id"), "summary": p.pointer("/paper/summary").and_then(|v| v.as_str()).map(|s| crate::connectors::http::truncate_chars(s, 300)) })).collect();
            Ok(json!({ "papers": items }))
        }.await,
        _ => return None,
    };
    Some(res)
}
