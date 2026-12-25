use anyhow::Context;
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    encode_path_segment, f64_arg, f64_arg_opt, int_arg, opt_token, require_token, require_username,
    send_json, send_text, str_arg, str_arg_opt, truncate_chars, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

fn public_data(id: &str, name: &str, description: &str, accent_hex: &str, caps: &[&str], tags: &[&str]) -> ConnectorCatalogEntry {
    ConnectorCatalogEntry {
        id: id.into(),
        name: name.into(),
        category: "Finance & Data".into(),
        description: description.into(),
        accent_hex: accent_hex.into(),
        auth_methods: vec!["none".into()],
        supports_write: false,
        requires_token: false,
        token_label: "Not required".into(),
        token_placeholder: "No API key needed".into(),
        setup_hint: "Public zero-auth API. Click Connect & verify to enable immediately.".into(),
        capabilities: caps.iter().map(|s| (*s).into()).collect(),
        tags: tags.iter().map(|s| (*s).into()).collect(),
        ..Default::default()
    }
}

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        public_data("open_meteo", "Open-Meteo Weather", "Global weather forecasts, current conditions, geocoding, and air quality — no key needed.", "#38bdf8", &["Geocode cities", "Weather forecast", "Air quality"], &["public", "no-auth", "weather", "climate", "forecast"]),
        public_data("frankfurter", "Frankfurter FX Rates", "ECB currency exchange rates, live conversions, and historical FX data.", "#10b981", &["Latest FX rates", "Convert currencies", "List currencies"], &["public", "no-auth", "fx", "currency", "finance"]),
        public_data("coingecko", "CoinGecko", "Public cryptocurrency prices, market caps, coin search, and trending tokens.", "#8dc63f", &["Crypto prices", "Search coins", "Trending coins"], &["public", "no-auth", "crypto", "bitcoin", "prices"]),
        public_data("coinbase", "Coinbase Public Rates", "Public Coinbase spot prices and currency exchange rates (no API key needed).", "#0052ff", &["Spot prices", "Exchange rates"], &["public", "no-auth", "crypto", "prices"]),
        public_data("usgs_earthquakes", "USGS Earthquakes", "Real-time global earthquake feed filtered by magnitude and timeframe.", "#f97316", &["Recent earthquakes"], &["public", "no-auth", "science", "alerts"]),
        public_data("open_food_facts", "Open Food Facts", "Search food products and inspect nutrition facts / barcodes worldwide.", "#84cc16", &["Search products", "Barcode lookup"], &["public", "no-auth", "food", "nutrition"]),
        ConnectorCatalogEntry {
            id: "stripe".into(), name: "Stripe".into(), category: "Finance & Data".into(),
            description: "Inspect Stripe balance, customers, invoices, subscriptions, and payment intents.".into(),
            accent_hex: "#635bff".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Secret or Restricted API Key".into(), token_placeholder: "rk_live_… or sk_test_…".into(),
            setup_hint: "Create a read-only Restricted Key (rk_*) in Stripe Dashboard → Developers → API keys.".into(),
            capabilities: vec!["Balance".into(), "Customers & invoices".into(), "Subscriptions & payments".into()],
            tags: vec!["payments".into(), "billing".into(), "saas".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "hubspot".into(), name: "HubSpot".into(), category: "Finance & Data".into(),
            description: "Search CRM contacts, browse deals and companies, and create contacts in HubSpot.".into(),
            accent_hex: "#ff7a59".into(), auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true, requires_token: true,
            token_label: "Private App Access Token".into(), token_placeholder: "pat-na1-…".into(),
            setup_hint: "Create a Private App in HubSpot → Settings → Integrations with crm.objects.contacts/deals/companies scopes.".into(),
            default_scopes: vec!["crm.objects.contacts.read".into(), "crm.objects.deals.read".into()],
            capabilities: vec!["Search contacts".into(), "List deals & companies".into()],
            write_capabilities: vec!["Create contacts".into()],
            tags: vec!["crm".into(), "sales".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "brave_search".into(), name: "Brave Search".into(), category: "AI & Search".into(),
            description: "Fast independent web and news search powered by Brave Search API.".into(),
            accent_hex: "#fb542b".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Subscription Token".into(), token_placeholder: "BSA…".into(),
            setup_hint: "Get an API key at api.search.brave.com.".into(),
            capabilities: vec!["Web search".into(), "News search".into()],
            tags: vec!["search".into(), "web".into(), "news".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "tavily".into(), name: "Tavily Search".into(), category: "AI & Search".into(),
            description: "AI-native web search and clean URL content extraction via Tavily.".into(),
            accent_hex: "#14b8a6".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Tavily API Key".into(), token_placeholder: "tvly-…".into(),
            setup_hint: "Get an API key at app.tavily.com.".into(),
            capabilities: vec!["AI web search".into(), "Extract URL content".into()],
            tags: vec!["search".into(), "ai".into(), "rag".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "exa".into(), name: "Exa Search".into(), category: "AI & Search".into(),
            description: "Neural semantic web search and full page contents via Exa.".into(),
            accent_hex: "#3b82f6".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Exa API Key".into(), token_placeholder: "Exa API key".into(),
            setup_hint: "Get an API key at dashboard.exa.ai (or add the keyless Exa Search MCP preset!).".into(),
            capabilities: vec!["Neural search".into(), "Get contents".into()],
            tags: vec!["search".into(), "ai".into(), "semantic".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "firecrawl".into(), name: "Firecrawl".into(), category: "AI & Search".into(),
            description: "Scrape webpages into clean markdown and search the web via Firecrawl.".into(),
            accent_hex: "#f97316".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Firecrawl API Key".into(), token_placeholder: "fc-…".into(),
            setup_hint: "Get an API key at firecrawl.dev.".into(),
            capabilities: vec!["Scrape URL to markdown".into(), "Search web".into()],
            tags: vec!["scrape".into(), "markdown".into(), "crawl".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "serper".into(), name: "Serper (Google Search)".into(), category: "AI & Search".into(),
            description: "Fast Google web and news search results via Serper.dev.".into(),
            accent_hex: "#38bdf8".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Serper API Key".into(), token_placeholder: "Serper key".into(),
            setup_hint: "Get a free API key at serper.dev.".into(),
            capabilities: vec!["Google web search".into(), "Google news search".into()],
            tags: vec!["google".into(), "search".into(), "seo".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "jina_reader".into(), name: "Jina Reader".into(), category: "AI & Search".into(),
            description: "Convert any public webpage to LLM-ready markdown via r.jina.ai (key optional!).".into(),
            accent_hex: "#06b6d4".into(), auth_methods: vec!["none".into(), "token".into()],
            supports_write: false, requires_token: false,
            token_label: "Jina API Key (optional)".into(), token_placeholder: "jina_… (optional)".into(),
            setup_hint: "Works out of the box with no API key for reading URLs. Add a Jina key to enable web search (s.jina.ai) and higher limits.".into(),
            capabilities: vec!["Read URL as markdown".into(), "Search web (with key)".into()],
            tags: vec!["public".into(), "no-auth".into(), "markdown".into(), "reader".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "wolfram".into(), name: "Wolfram Alpha".into(), category: "AI & Search".into(),
            description: "Compute exact math, physics, unit conversions, and factual queries with Wolfram Alpha.".into(),
            accent_hex: "#f96932".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "Wolfram App ID".into(), token_placeholder: "XXXXXX-XXXXXXXXXX".into(),
            setup_hint: "Create a free App ID at developer.wolframalpha.com with LLM API enabled.".into(),
            capabilities: vec!["Computational LLM API query".into()],
            tags: vec!["math".into(), "science".into(), "computation".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "twilio".into(), name: "Twilio SMS".into(), category: "Communication".into(),
            description: "List recent SMS messages and send SMS via Twilio REST API.".into(),
            accent_hex: "#f22f46".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Auth Token".into(), token_placeholder: "Twilio auth token".into(),
            requires_username: true,
            username_label: Some("Account SID".into()),
            username_placeholder: Some("AC…".into()),
            setup_hint: "Find your Account SID and Auth Token in Twilio Console.".into(),
            capabilities: vec!["List recent SMS".into()],
            write_capabilities: vec!["Send SMS".into()],
            tags: vec!["sms".into(), "messaging".into(), "phone".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "open_meteo" => vec![
            make_tool("weather_geocode", "Resolve a city name into latitude, longitude, and timezone.", json!({ "type": "object", "required": ["name"], "properties": { "name": { "type": "string" }, "count": { "type": "integer" } } }), false),
            make_tool("weather_forecast", "Get current weather and multi-day forecast for latitude & longitude.", json!({ "type": "object", "required": ["latitude", "longitude"], "properties": { "latitude": { "type": "number" }, "longitude": { "type": "number" }, "days": { "type": "integer" } } }), false),
            make_tool("weather_air_quality", "Get current PM2.5, PM10, and European AQI for latitude & longitude.", json!({ "type": "object", "required": ["latitude", "longitude"], "properties": { "latitude": { "type": "number" }, "longitude": { "type": "number" } } }), false),
        ],
        "frankfurter" => vec![
            make_tool("fx_currencies", "List supported ISO currency codes.", json!({ "type": "object", "properties": {} }), false),
            make_tool("fx_convert", "Convert an amount from one currency to one or more target currencies.", json!({ "type": "object", "required": ["from", "to"], "properties": { "amount": { "type": "number" }, "from": { "type": "string" }, "to": { "type": "string" } } }), false),
            make_tool("fx_history", "Get historical FX rate for a specific date (YYYY-MM-DD).", json!({ "type": "object", "required": ["date", "from", "to"], "properties": { "date": { "type": "string" }, "from": { "type": "string" }, "to": { "type": "string" } } }), false),
        ],
        "coingecko" => vec![
            make_tool("crypto_price", "Get current price, 24h change, and market cap for CoinGecko coin IDs (e.g. 'bitcoin,ethereum,solana').", json!({ "type": "object", "required": ["ids"], "properties": { "ids": { "type": "string" }, "vs_currencies": { "type": "string", "description": "Default 'usd,eur'" } } }), false),
            make_tool("crypto_search", "Search cryptocurrencies on CoinGecko by name or ticker.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("crypto_trending", "List trending cryptocurrencies on CoinGecko.", json!({ "type": "object", "properties": {} }), false),
        ],
        "coinbase" => vec![
            make_tool("coinbase_spot_price", "Get Coinbase public spot price for a pair (e.g. 'BTC-USD', 'ETH-EUR').", json!({ "type": "object", "required": ["pair"], "properties": { "pair": { "type": "string" } } }), false),
            make_tool("coinbase_exchange_rates", "Get exchange rates for a base currency (e.g. 'USD', 'BTC').", json!({ "type": "object", "required": ["currency"], "properties": { "currency": { "type": "string" } } }), false),
        ],
        "usgs_earthquakes" => vec![
            make_tool("usgs_recent_earthquakes", "List recent earthquakes from USGS above min_magnitude.", json!({ "type": "object", "properties": { "min_magnitude": { "type": "number" }, "limit": { "type": "integer" } } }), false),
        ],
        "open_food_facts" => vec![
            make_tool("food_search", "Search Open Food Facts products by name.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "page_size": { "type": "integer" } } }), false),
            make_tool("food_barcode", "Look up nutrition and ingredients by product barcode.", json!({ "type": "object", "required": ["barcode"], "properties": { "barcode": { "type": "string" } } }), false),
        ],
        "stripe" => vec![
            make_tool("stripe_get_balance", "Get available and pending Stripe balances.", json!({ "type": "object", "properties": {} }), false),
            make_tool("stripe_list_customers", "List recent Stripe customers (optionally filter by email).", json!({ "type": "object", "properties": { "email": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("stripe_list_invoices", "List recent Stripe invoices.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("stripe_list_subscriptions", "List Stripe subscriptions.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
        ],
        "hubspot" => vec![
            make_tool("hubspot_search_contacts", "Search HubSpot contacts.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("hubspot_list_deals", "List HubSpot deals.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("hubspot_list_companies", "List HubSpot companies.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("hubspot_create_contact", "Create a contact in HubSpot.", json!({ "type": "object", "required": ["email"], "properties": { "email": { "type": "string" }, "firstname": { "type": "string" }, "lastname": { "type": "string" } } }), true),
        ],
        "brave_search" => vec![
            make_tool("brave_web_search", "Search the web using Brave Search.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "count": { "type": "integer" } } }), false),
            make_tool("brave_news_search", "Search recent news using Brave Search.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "count": { "type": "integer" } } }), false),
        ],
        "tavily" => vec![
            make_tool("tavily_search", "Search the web with AI-ranked results via Tavily.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "max_results": { "type": "integer" } } }), false),
            make_tool("tavily_extract", "Extract clean text from a URL via Tavily.", json!({ "type": "object", "required": ["url"], "properties": { "url": { "type": "string" } } }), false),
        ],
        "exa" => vec![
            make_tool("exa_search", "Perform neural web search via Exa.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "num_results": { "type": "integer" } } }), false),
        ],
        "firecrawl" => vec![
            make_tool("firecrawl_scrape", "Scrape a URL into clean markdown via Firecrawl.", json!({ "type": "object", "required": ["url"], "properties": { "url": { "type": "string" } } }), false),
            make_tool("firecrawl_search", "Search the web via Firecrawl.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "serper" => vec![
            make_tool("serper_search", "Search Google web results via Serper.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "num": { "type": "integer" } } }), false),
            make_tool("serper_news", "Search Google News via Serper.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "num": { "type": "integer" } } }), false),
        ],
        "jina_reader" => vec![
            make_tool("jina_read_url", "Fetch any public URL as clean markdown via r.jina.ai.", json!({ "type": "object", "required": ["url"], "properties": { "url": { "type": "string" } } }), false),
            make_tool("jina_search", "Search the web via s.jina.ai (requires optional Jina API key).", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
        ],
        "wolfram" => vec![
            make_tool("wolfram_query", "Query Wolfram Alpha LLM API for math, science, and computed facts.", json!({ "type": "object", "required": ["input"], "properties": { "input": { "type": "string" } } }), false),
        ],
        "twilio" => vec![
            make_tool("twilio_list_messages", "List recent SMS messages in Twilio.", json!({ "type": "object", "properties": { "page_size": { "type": "integer" } } }), false),
            make_tool("twilio_send_sms", "Send an SMS via Twilio.", json!({ "type": "object", "required": ["from", "to", "body"], "properties": { "from": { "type": "string" }, "to": { "type": "string" }, "body": { "type": "string" } } }), true),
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
        "open_meteo" => Ok(VerificationOutcome { account_label: "Public · Open-Meteo".into(), config: next_config }),
        "frankfurter" => Ok(VerificationOutcome { account_label: "Public · ECB FX Rates".into(), config: next_config }),
        "coingecko" => Ok(VerificationOutcome { account_label: "Public · CoinGecko Demo".into(), config: next_config }),
        "coinbase" => Ok(VerificationOutcome { account_label: "Public · Coinbase v2".into(), config: next_config }),
        "usgs_earthquakes" => Ok(VerificationOutcome { account_label: "Public · USGS Feed".into(), config: next_config }),
        "open_food_facts" => Ok(VerificationOutcome { account_label: "Public · Open Food Facts".into(), config: next_config }),
        "jina_reader" => Ok(VerificationOutcome {
            account_label: if opt_token(secrets).is_some() { "Jina Reader (keyed)" } else { "Public · r.jina.ai" }.into(),
            config: next_config,
        }),
        "stripe" => async {
            let tok = require_token(secrets, "Stripe")?;
            let _ = send_json(client.get("https://api.stripe.com/v1/balance").bearer_auth(tok), "Stripe").await?;
            Ok(VerificationOutcome { account_label: "Stripe verified".into(), config: next_config })
        }.await,
        "hubspot" => async {
            let tok = require_token(secrets, "HubSpot")?;
            let _ = send_json(client.get("https://api.hubapi.com/crm/v3/objects/contacts?limit=1").bearer_auth(tok), "HubSpot").await?;
            Ok(VerificationOutcome { account_label: "HubSpot CRM".into(), config: next_config })
        }.await,
        "brave_search" => async {
            let tok = require_token(secrets, "Brave Search")?;
            let _ = send_json(client.get("https://api.search.brave.com/res/v1/web/search?q=test&count=1").header("X-Subscription-Token", tok), "Brave Search").await?;
            Ok(VerificationOutcome { account_label: "Brave Search API".into(), config: next_config })
        }.await,
        "tavily" => async {
            let tok = require_token(secrets, "Tavily")?;
            let _ = send_json(client.post("https://api.tavily.com/search").json(&json!({ "api_key": tok, "query": "test", "max_results": 1 })), "Tavily").await?;
            Ok(VerificationOutcome { account_label: "Tavily verified".into(), config: next_config })
        }.await,
        "exa" => async {
            let tok = require_token(secrets, "Exa")?;
            let _ = send_json(client.post("https://api.exa.ai/search").header("x-api-key", tok).json(&json!({ "query": "test", "numResults": 1 })), "Exa").await?;
            Ok(VerificationOutcome { account_label: "Exa verified".into(), config: next_config })
        }.await,
        "firecrawl" => async {
            let tok = require_token(secrets, "Firecrawl")?;
            let _ = send_json(client.post("https://api.firecrawl.dev/v1/search").bearer_auth(tok).json(&json!({ "query": "test", "limit": 1 })), "Firecrawl").await?;
            Ok(VerificationOutcome { account_label: "Firecrawl verified".into(), config: next_config })
        }.await,
        "serper" => async {
            let tok = require_token(secrets, "Serper")?;
            let _ = send_json(client.post("https://google.serper.dev/search").header("X-API-KEY", tok).json(&json!({ "q": "test", "num": 1 })), "Serper").await?;
            Ok(VerificationOutcome { account_label: "Serper verified".into(), config: next_config })
        }.await,
        "wolfram" => async {
            let tok = require_token(secrets, "Wolfram App ID")?;
            let _ = send_text(client.get("https://www.wolframalpha.com/api/v1/llm-api").query(&[("input", "2+2"), ("appid", tok)]), "Wolfram Alpha").await?;
            Ok(VerificationOutcome { account_label: "Wolfram Alpha".into(), config: next_config })
        }.await,
        "twilio" => async {
            let sid = require_username(config, "Twilio Account SID")?;
            let tok = require_token(secrets, "Twilio Auth Token")?;
            let body = send_json(client.get(format!("https://api.twilio.com/2010-04-01/Accounts/{sid}.json")).basic_auth(sid, Some(tok)), "Twilio").await?;
            let name = body.get("friendly_name").and_then(|v| v.as_str()).unwrap_or(sid);
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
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
        "weather_geocode" => async {
            let count = int_arg(args, "count", 5, 1, 10);
            let mut url = Url::parse("https://geocoding-api.open-meteo.com/v1/search")?;
            url.query_pairs_mut().append_pair("name", str_arg(args, "name")?).append_pair("count", &count.to_string());
            send_json(client.get(url), "Open-Meteo Geocoding").await
        }.await,
        "weather_forecast" => async {
            let lat = f64_arg(args, "latitude")?;
            let lon = f64_arg(args, "longitude")?;
            let days = int_arg(args, "days", 5, 1, 14);
            let url = format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m,apparent_temperature,precipitation,weather_code,wind_speed_10m&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max,weather_code&forecast_days={days}&timezone=auto");
            send_json(client.get(&url), "Open-Meteo").await
        }.await,
        "weather_air_quality" => async {
            let lat = f64_arg(args, "latitude")?;
            let lon = f64_arg(args, "longitude")?;
            let url = format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={lat}&longitude={lon}&current=european_aqi,pm10,pm2_5,ozone");
            send_json(client.get(&url), "Open-Meteo Air Quality").await
        }.await,
        "fx_currencies" => async { send_json(client.get("https://api.frankfurter.dev/v1/currencies"), "Frankfurter").await }.await,
        "fx_convert" => async {
            let amount = f64_arg_opt(args, "amount").unwrap_or(1.0);
            let from = str_arg(args, "from")?.to_ascii_uppercase();
            let to = str_arg(args, "to")?.to_ascii_uppercase();
            send_json(client.get(format!("https://api.frankfurter.dev/v1/latest?amount={amount}&from={from}&to={to}")), "Frankfurter").await
        }.await,
        "fx_history" => async {
            let date = validate_path_id(str_arg(args, "date")?)?;
            let from = str_arg(args, "from")?.to_ascii_uppercase();
            let to = str_arg(args, "to")?.to_ascii_uppercase();
            send_json(client.get(format!("https://api.frankfurter.dev/v1/{date}?from={from}&to={to}")), "Frankfurter").await
        }.await,
        "crypto_price" => async {
            let vs = str_arg_opt(args, "vs_currencies").unwrap_or("usd,eur");
            let mut url = Url::parse("https://api.coingecko.com/api/v3/simple/price")?;
            url.query_pairs_mut().append_pair("ids", str_arg(args, "ids")?).append_pair("vs_currencies", vs).append_pair("include_24hr_change", "true").append_pair("include_market_cap", "true");
            send_json(client.get(url), "CoinGecko").await
        }.await,
        "crypto_search" => async {
            let mut url = Url::parse("https://api.coingecko.com/api/v3/search")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?);
            let val = send_json(client.get(url), "CoinGecko").await?;
            let coins: Vec<Value> = val.get("coins").and_then(|v| v.as_array()).into_iter().flatten().take(10).cloned().collect();
            Ok(json!({ "coins": coins }))
        }.await,
        "crypto_trending" => async { send_json(client.get("https://api.coingecko.com/api/v3/search/trending"), "CoinGecko").await }.await,
        "coinbase_spot_price" => async {
            let pair = validate_path_id(str_arg(args, "pair")?)?.to_ascii_uppercase();
            send_json(client.get(format!("https://api.coinbase.com/v2/prices/{pair}/spot")), "Coinbase").await
        }.await,
        "coinbase_exchange_rates" => async {
            let cur = encode_path_segment(&str_arg(args, "currency")?.to_ascii_uppercase());
            send_json(client.get(format!("https://api.coinbase.com/v2/exchange-rates?currency={cur}")), "Coinbase").await
        }.await,
        "usgs_recent_earthquakes" => async {
            let mag = f64_arg_opt(args, "min_magnitude").unwrap_or(4.5);
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&minmagnitude={mag}&limit={limit}&orderby=time");
            let val = send_json(client.get(&url), "USGS").await?;
            let items: Vec<Value> = val.get("features").and_then(|v| v.as_array()).into_iter().flatten().map(|f| json!({
                "mag": f.pointer("/properties/mag"), "place": f.pointer("/properties/place"),
                "time_ms": f.pointer("/properties/time"), "url": f.pointer("/properties/url"),
                "coordinates": f.pointer("/geometry/coordinates"),
            })).collect();
            Ok(json!({ "earthquakes": items }))
        }.await,
        "food_search" => async {
            let size = int_arg(args, "page_size", 8, 1, 15);
            let mut url = Url::parse("https://world.openfoodfacts.org/cgi/search.pl")?;
            url.query_pairs_mut().append_pair("search_terms", str_arg(args, "query")?).append_pair("search_simple", "1").append_pair("action", "process").append_pair("json", "1").append_pair("page_size", &size.to_string());
            let val = send_json(client.get(url), "Open Food Facts").await?;
            let items: Vec<Value> = val.get("products").and_then(|v| v.as_array()).into_iter().flatten().map(|p| json!({
                "code": p.get("code"), "product_name": p.get("product_name"), "brands": p.get("brands"),
                "nutriscore_grade": p.get("nutriscore_grade"), "nutriments": p.get("nutriments"),
            })).collect();
            Ok(json!({ "products": items }))
        }.await,
        "food_barcode" => async {
            let code = encode_path_segment(str_arg(args, "barcode")?);
            let val = send_json(client.get(format!("https://world.openfoodfacts.org/api/v2/product/{code}.json")), "Open Food Facts").await?;
            let p = val.get("product").unwrap_or(&Value::Null);
            Ok(json!({ "product_name": p.get("product_name"), "brands": p.get("brands"), "ingredients_text": p.get("ingredients_text"), "nutriscore_grade": p.get("nutriscore_grade"), "nutriments": p.get("nutriments") }))
        }.await,
        "stripe_get_balance" => async { send_json(client.get("https://api.stripe.com/v1/balance").bearer_auth(token.context("Stripe key missing")?), "Stripe").await }.await,
        "stripe_list_customers" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut url = Url::parse("https://api.stripe.com/v1/customers")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("limit", &limit.to_string());
                if let Some(em) = str_arg_opt(args, "email").filter(|s| !s.trim().is_empty()) { q.append_pair("email", em); }
            }
            send_json(client.get(url).bearer_auth(token.context("Stripe key missing")?), "Stripe").await
        }.await,
        "stripe_list_invoices" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            send_json(client.get(format!("https://api.stripe.com/v1/invoices?limit={limit}")).bearer_auth(token.context("Stripe key missing")?), "Stripe").await
        }.await,
        "stripe_list_subscriptions" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            send_json(client.get(format!("https://api.stripe.com/v1/subscriptions?limit={limit}")).bearer_auth(token.context("Stripe key missing")?), "Stripe").await
        }.await,
        "hubspot_search_contacts" => async {
            send_json(client.post("https://api.hubapi.com/crm/v3/objects/contacts/search").bearer_auth(token.context("HubSpot token missing")?).json(&json!({ "query": str_arg(args, "query")?, "limit": 15 })), "HubSpot").await
        }.await,
        "hubspot_list_deals" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            send_json(client.get(format!("https://api.hubapi.com/crm/v3/objects/deals?limit={limit}")).bearer_auth(token.context("HubSpot token missing")?), "HubSpot").await
        }.await,
        "hubspot_list_companies" => async {
            let limit = int_arg(args, "limit", 15, 1, 30);
            send_json(client.get(format!("https://api.hubapi.com/crm/v3/objects/companies?limit={limit}")).bearer_auth(token.context("HubSpot token missing")?), "HubSpot").await
        }.await,
        "hubspot_create_contact" => async {
            let mut props = json!({ "email": str_arg(args, "email")? });
            if let Some(f) = str_arg_opt(args, "firstname").filter(|s| !s.trim().is_empty()) { props["firstname"] = json!(f); }
            if let Some(l) = str_arg_opt(args, "lastname").filter(|s| !s.trim().is_empty()) { props["lastname"] = json!(l); }
            send_json(client.post("https://api.hubapi.com/crm/v3/objects/contacts").bearer_auth(token.context("HubSpot token missing")?).json(&json!({ "properties": props })), "HubSpot").await
        }.await,
        "brave_web_search" => async {
            let count = int_arg(args, "count", 8, 1, 20);
            let mut url = Url::parse("https://api.search.brave.com/res/v1/web/search")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("count", &count.to_string());
            send_json(client.get(url).header("X-Subscription-Token", token.context("Brave key missing")?), "Brave Search").await
        }.await,
        "brave_news_search" => async {
            let count = int_arg(args, "count", 8, 1, 20);
            let mut url = Url::parse("https://api.search.brave.com/res/v1/news/search")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("count", &count.to_string());
            send_json(client.get(url).header("X-Subscription-Token", token.context("Brave key missing")?), "Brave News").await
        }.await,
        "tavily_search" => async {
            let max = int_arg(args, "max_results", 8, 1, 15);
            send_json(client.post("https://api.tavily.com/search").json(&json!({ "api_key": token.context("Tavily key missing")?, "query": str_arg(args, "query")?, "max_results": max })), "Tavily").await
        }.await,
        "tavily_extract" => async {
            send_json(client.post("https://api.tavily.com/extract").json(&json!({ "api_key": token.context("Tavily key missing")?, "urls": [str_arg(args, "url")?] })), "Tavily").await
        }.await,
        "exa_search" => async {
            let num = int_arg(args, "num_results", 8, 1, 15);
            send_json(client.post("https://api.exa.ai/search").header("x-api-key", token.context("Exa key missing")?).json(&json!({ "query": str_arg(args, "query")?, "numResults": num, "contents": { "text": { "maxCharacters": 800 } } })), "Exa").await
        }.await,
        "firecrawl_scrape" => async {
            send_json(client.post("https://api.firecrawl.dev/v1/scrape").bearer_auth(token.context("Firecrawl key missing")?).json(&json!({ "url": str_arg(args, "url")?, "formats": ["markdown"] })), "Firecrawl").await
        }.await,
        "firecrawl_search" => async {
            let limit = int_arg(args, "limit", 8, 1, 15);
            send_json(client.post("https://api.firecrawl.dev/v1/search").bearer_auth(token.context("Firecrawl key missing")?).json(&json!({ "query": str_arg(args, "query")?, "limit": limit })), "Firecrawl").await
        }.await,
        "serper_search" => async {
            let num = int_arg(args, "num", 8, 1, 20);
            send_json(client.post("https://google.serper.dev/search").header("X-API-KEY", token.context("Serper key missing")?).json(&json!({ "q": str_arg(args, "query")?, "num": num })), "Serper").await
        }.await,
        "serper_news" => async {
            let num = int_arg(args, "num", 8, 1, 20);
            send_json(client.post("https://google.serper.dev/news").header("X-API-KEY", token.context("Serper key missing")?).json(&json!({ "q": str_arg(args, "query")?, "num": num })), "Serper").await
        }.await,
        "jina_read_url" => async {
            let target = crate::connectors::http::validate_public_fetch_url(str_arg(args, "url")?)?;
            let mut req = client.get(format!("https://r.jina.ai/{target}"));
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let md = send_text(req, "Jina Reader").await?;
            Ok(json!({ "url": target.to_string(), "markdown": truncate_chars(&md, 8000) }))
        }.await,
        "jina_search" => async {
            let tok = token.context("Jina API key is required for s.jina.ai web search")?;
            let q = encode_path_segment(str_arg(args, "query")?);
            let md = send_text(client.get(format!("https://s.jina.ai/{q}")).bearer_auth(tok), "Jina Search").await?;
            Ok(json!({ "results": truncate_chars(&md, 8000) }))
        }.await,
        "wolfram_query" => async {
            let tok = token.context("Wolfram App ID missing")?;
            let text = send_text(client.get("https://www.wolframalpha.com/api/v1/llm-api").query(&[("input", str_arg(args, "input")?), ("appid", tok)]), "Wolfram Alpha").await?;
            Ok(json!({ "result": truncate_chars(&text, 6000) }))
        }.await,
        "twilio_list_messages" => async {
            let sid = require_username(config, "Twilio Account SID")?;
            let tok = token.context("Twilio auth token missing")?;
            let size = int_arg(args, "page_size", 15, 1, 30);
            send_json(client.get(format!("https://api.twilio.com/2010-04-01/Accounts/{sid}/Messages.json?PageSize={size}")).basic_auth(sid, Some(tok)), "Twilio").await
        }.await,
        "twilio_send_sms" => async {
            let sid = require_username(config, "Twilio Account SID")?;
            let tok = token.context("Twilio auth token missing")?;
            send_json(client.post(format!("https://api.twilio.com/2010-04-01/Accounts/{sid}/Messages.json")).basic_auth(sid, Some(tok)).form(&[
                ("From", str_arg(args, "from")?), ("To", str_arg(args, "to")?), ("Body", str_arg(args, "body")?),
            ]), "Twilio").await
        }.await,
        _ => return None,
    };
    Some(res)
}
