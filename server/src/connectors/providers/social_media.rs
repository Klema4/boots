use anyhow::Context;
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    base_url_or, encode_path_segment, int_arg, opt_token, require_token, send_json, str_arg,
    str_arg_opt, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "bluesky".into(), name: "Bluesky".into(), category: "Social & Media".into(),
            description: "Search public Bluesky posts, inspect user profiles, and read feeds — no account or key needed.".into(),
            accent_hex: "#0085ff".into(), auth_methods: vec!["none".into()],
            supports_write: false, requires_token: false,
            token_label: "Not required".into(), token_placeholder: "No API key needed".into(),
            setup_hint: "Connects to the public Bluesky AppView API (public.api.bsky.app) with zero authentication.".into(),
            capabilities: vec!["Search posts".into(), "Get profile".into(), "Get author feed".into()],
            tags: vec!["public".into(), "no-auth".into(), "social".into(), "atproto".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "mastodon".into(), name: "Mastodon".into(), category: "Social & Media".into(),
            description: "Read public/federated timelines and search accounts on any Mastodon instance; optionally post with a token.".into(),
            accent_hex: "#6364ff".into(), auth_methods: vec!["none".into(), "token".into()],
            supports_write: true, requires_token: false,
            token_label: "Access token (optional)".into(), token_placeholder: "Optional for public timelines".into(),
            optional_base_url: true,
            base_url_label: Some("Mastodon Instance URL (default https://mastodon.social)".into()),
            base_url_placeholder: Some("https://mastodon.social".into()),
            default_base_url: Some("https://mastodon.social".into()),
            setup_hint: "Works without a token for public timelines! Add a token (Preferences → Development) for search/home timeline or posting.".into(),
            capabilities: vec!["Public timeline".into(), "Search accounts & statuses".into()],
            write_capabilities: vec!["Publish statuses".into()],
            tags: vec!["public".into(), "no-auth".into(), "fediverse".into(), "social".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "reddit".into(), name: "Reddit".into(), category: "Social & Media".into(),
            description: "Browse subreddit hot/new posts, search Reddit, and read post comments.".into(),
            accent_hex: "#ff4500".into(), auth_methods: vec!["none".into(), "oauth".into(), "token".into()],
            supports_write: false, requires_token: false,
            token_label: "OAuth token (optional)".into(), token_placeholder: "Optional bearer token".into(),
            setup_hint: "Public JSON mode works with no key (rate-limited). For higher limits, connect via Reddit OAuth.".into(),
            default_scopes: vec!["read".into()],
            capabilities: vec!["Browse subreddits".into(), "Search Reddit".into(), "Read post comments".into()],
            tags: vec!["public".into(), "no-auth".into(), "forum".into(), "news".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "dropbox".into(), name: "Dropbox".into(), category: "Productivity".into(),
            description: "Search and browse files and folders stored in Dropbox.".into(),
            accent_hex: "#0061ff".into(), auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: false, requires_token: true,
            token_label: "Dropbox Access Token".into(), token_placeholder: "sl.…".into(),
            setup_hint: "Create a scoped app in Dropbox App Console or connect via OAuth 2.0.".into(),
            capabilities: vec!["List folder".into(), "Search files".into()],
            tags: vec!["storage".into(), "files".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "spotify".into(), name: "Spotify".into(), category: "Social & Media".into(),
            description: "Search tracks/albums/artists, view currently playing, and list your playlists.".into(),
            accent_hex: "#1db954".into(), auth_methods: vec!["oauth".into(), "token".into()],
            supports_write: false, requires_token: true,
            token_label: "OAuth Access Token".into(), token_placeholder: "BQ…".into(),
            setup_hint: "Connect via Spotify OAuth 2.0 or paste a Web API Bearer token.".into(),
            default_scopes: vec!["user-read-currently-playing".into(), "user-read-recently-played".into(), "playlist-read-private".into()],
            capabilities: vec!["Search catalog".into(), "Currently playing".into(), "List playlists".into()],
            tags: vec!["music".into(), "audio".into(), "playlists".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "tmdb".into(), name: "TMDB (Movies & TV)".into(), category: "Social & Media".into(),
            description: "Search movies & TV shows, inspect cast/ratings, and browse trending titles.".into(),
            accent_hex: "#01b4e4".into(), auth_methods: vec!["token".into()],
            supports_write: false, requires_token: true,
            token_label: "API Read Access Token".into(), token_placeholder: "eyJ…".into(),
            setup_hint: "Copy your free API Read Access Token (v4 Bearer) from themoviedb.org → Settings → API.".into(),
            capabilities: vec!["Search movies & TV".into(), "Trending titles".into(), "Movie details".into()],
            tags: vec!["movies".into(), "tv".into(), "media".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "bluesky" => vec![
            make_tool("bsky_search_posts", "Search public Bluesky posts.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("bsky_get_profile", "Get a Bluesky user profile by handle (e.g. 'bsky.app').", json!({ "type": "object", "required": ["actor"], "properties": { "actor": { "type": "string" } } }), false),
            make_tool("bsky_author_feed", "Get recent posts from a Bluesky handle.", json!({ "type": "object", "required": ["actor"], "properties": { "actor": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "mastodon" => vec![
            make_tool("mastodon_public_timeline", "Read recent public posts on the configured Mastodon instance.", json!({ "type": "object", "properties": { "local": { "type": "boolean" }, "limit": { "type": "integer" } } }), false),
            make_tool("mastodon_search", "Search accounts and statuses on Mastodon.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("mastodon_post_status", "Publish a new status (toot) to Mastodon. Requires token & write access.", json!({ "type": "object", "required": ["status"], "properties": { "status": { "type": "string" }, "visibility": { "type": "string", "enum": ["public", "unlisted", "private"] } } }), true),
        ],
        "reddit" => vec![
            make_tool("reddit_subreddit", "List hot or new posts from a subreddit (without r/ prefix).", json!({ "type": "object", "required": ["subreddit"], "properties": { "subreddit": { "type": "string" }, "sort": { "type": "string", "enum": ["hot", "new", "top"] }, "limit": { "type": "integer" } } }), false),
            make_tool("reddit_search", "Search posts across Reddit.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "subreddit": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "dropbox" => vec![
            make_tool("dropbox_list_folder", "List files and folders inside a Dropbox path ('' for root).", json!({ "type": "object", "properties": { "path": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("dropbox_search", "Search files in Dropbox.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
        ],
        "spotify" => vec![
            make_tool("spotify_search", "Search Spotify tracks, albums, or artists.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "type": { "type": "string", "description": "track, artist, album, playlist" }, "limit": { "type": "integer" } } }), false),
            make_tool("spotify_currently_playing", "Get the user's currently playing Spotify track.", json!({ "type": "object", "properties": {} }), false),
            make_tool("spotify_list_playlists", "List the user's Spotify playlists.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
        ],
        "tmdb" => vec![
            make_tool("tmdb_search", "Search movies and TV shows on TMDB.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("tmdb_trending", "List trending movies and TV shows this week on TMDB.", json!({ "type": "object", "properties": {} }), false),
            make_tool("tmdb_movie_details", "Get detailed info for a TMDB movie ID.", json!({ "type": "object", "required": ["movie_id"], "properties": { "movie_id": { "type": "integer" } } }), false),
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
        "bluesky" => Ok(VerificationOutcome { account_label: "Public · Bluesky AppView".into(), config: next_config }),
        "mastodon" => async {
            let base = base_url_or(config, "https://mastodon.social");
            if let Some(tok) = opt_token(secrets) {
                let body = send_json(client.get(format!("{base}/api/v1/accounts/verify_credentials")).bearer_auth(tok), "Mastodon").await?;
                let acct = body.get("acct").and_then(|v| v.as_str()).unwrap_or("user");
                Ok(VerificationOutcome { account_label: format!("@{acct}"), config: next_config })
            } else {
                Ok(VerificationOutcome { account_label: format!("Public · {base}"), config: next_config })
            }
        }.await,
        "reddit" => async {
            if let Some(tok) = opt_token(secrets) {
                let body = send_json(client.get("https://oauth.reddit.com/api/v1/me").bearer_auth(tok), "Reddit").await?;
                let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("reddit");
                Ok(VerificationOutcome { account_label: format!("u/{name}"), config: next_config })
            } else {
                Ok(VerificationOutcome { account_label: "Public · Reddit JSON".into(), config: next_config })
            }
        }.await,
        "dropbox" => async {
            let tok = require_token(secrets, "Dropbox")?;
            let body = send_json(client.post("https://api.dropboxapi.com/2/users/get_current_account").bearer_auth(tok), "Dropbox").await?;
            let email = body.get("email").and_then(|v| v.as_str()).unwrap_or("Dropbox");
            Ok(VerificationOutcome { account_label: email.to_string(), config: next_config })
        }.await,
        "spotify" => async {
            let tok = require_token(secrets, "Spotify")?;
            let body = send_json(client.get("https://api.spotify.com/v1/me").bearer_auth(tok), "Spotify").await?;
            let name = body.get("display_name").or_else(|| body.get("id")).and_then(|v| v.as_str()).unwrap_or("Spotify");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "tmdb" => async {
            let tok = require_token(secrets, "TMDB")?;
            let _ = send_json(client.get("https://api.themoviedb.org/3/configuration").bearer_auth(tok), "TMDB").await?;
            Ok(VerificationOutcome { account_label: "TMDB verified".into(), config: next_config })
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
        "bsky_search_posts" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let mut url = Url::parse("https://public.api.bsky.app/xrpc/app.bsky.feed.searchPosts")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("limit", &limit.to_string());
            send_json(client.get(url), "Bluesky").await
        }.await,
        "bsky_get_profile" => async {
            let mut url = Url::parse("https://public.api.bsky.app/xrpc/app.bsky.actor.getProfile")?;
            url.query_pairs_mut().append_pair("actor", str_arg(args, "actor")?);
            send_json(client.get(url), "Bluesky").await
        }.await,
        "bsky_author_feed" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let mut url = Url::parse("https://public.api.bsky.app/xrpc/app.bsky.feed.getAuthorFeed")?;
            url.query_pairs_mut().append_pair("actor", str_arg(args, "actor")?).append_pair("limit", &limit.to_string());
            send_json(client.get(url), "Bluesky").await
        }.await,
        "mastodon_public_timeline" => async {
            let base = base_url_or(config, "https://mastodon.social");
            let local = args.get("local").and_then(|v| v.as_bool()).unwrap_or(true);
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut req = client.get(format!("{base}/api/v1/timelines/public?local={local}&limit={limit}"));
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let val = send_json(req, "Mastodon").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().map(|s| json!({
                "id": s.get("id"), "acct": s.pointer("/account/acct"), "url": s.get("url"),
                "created_at": s.get("created_at"), "text": s.get("content").and_then(|v| v.as_str()).map(crate::connectors::http::strip_html_tags),
            })).collect();
            Ok(json!({ "statuses": items }))
        }.await,
        "mastodon_search" => async {
            let base = base_url_or(config, "https://mastodon.social");
            let limit = int_arg(args, "limit", 10, 1, 20);
            let mut url = Url::parse(&format!("{base}/api/v2/search"))?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("limit", &limit.to_string());
            let mut req = client.get(url);
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            send_json(req, "Mastodon").await
        }.await,
        "mastodon_post_status" => async {
            let base = base_url_or(config, "https://mastodon.social");
            let tok = token.context("Mastodon access token required to post")?;
            let vis = str_arg_opt(args, "visibility").unwrap_or("public");
            send_json(client.post(format!("{base}/api/v1/statuses")).bearer_auth(tok).json(&json!({ "status": str_arg(args, "status")?, "visibility": vis })), "Mastodon").await
        }.await,
        "reddit_subreddit" => async {
            let sub = validate_path_id(str_arg(args, "subreddit")?)?;
            let sort = match str_arg_opt(args, "sort").unwrap_or("hot") { "new" => "new", "top" => "top", _ => "hot" };
            let limit = int_arg(args, "limit", 12, 1, 25);
            let host = if token.is_some() { "https://oauth.reddit.com" } else { "https://www.reddit.com" };
            let mut req = client.get(format!("{host}/r/{sub}/{sort}.json?limit={limit}"));
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let val = send_json(req, "Reddit").await?;
            let items: Vec<Value> = val.pointer("/data/children").and_then(|v| v.as_array()).into_iter().flatten().map(|c| {
                let d = c.get("data").unwrap_or(&Value::Null);
                json!({ "id": d.get("id"), "title": d.get("title"), "author": d.get("author"), "score": d.get("score"), "num_comments": d.get("num_comments"), "url": d.get("url"), "permalink": d.get("permalink") })
            }).collect();
            Ok(json!({ "subreddit": sub, "posts": items }))
        }.await,
        "reddit_search" => async {
            let limit = int_arg(args, "limit", 10, 1, 25);
            let host = if token.is_some() { "https://oauth.reddit.com" } else { "https://www.reddit.com" };
            let path = if let Some(sub) = str_arg_opt(args, "subreddit").filter(|s| !s.trim().is_empty()) {
                format!("{host}/r/{}/search.json", validate_path_id(sub)?)
            } else {
                format!("{host}/search.json")
            };
            let mut url = Url::parse(&path)?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("limit", &limit.to_string()).append_pair("restrict_sr", if str_arg_opt(args, "subreddit").is_some() { "1" } else { "0" });
            let mut req = client.get(url);
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            let val = send_json(req, "Reddit").await?;
            let items: Vec<Value> = val.pointer("/data/children").and_then(|v| v.as_array()).into_iter().flatten().map(|c| {
                let d = c.get("data").unwrap_or(&Value::Null);
                json!({ "subreddit": d.get("subreddit"), "title": d.get("title"), "score": d.get("score"), "url": d.get("url"), "permalink": d.get("permalink") })
            }).collect();
            Ok(json!({ "posts": items }))
        }.await,
        "dropbox_list_folder" => async {
            let path = str_arg_opt(args, "path").unwrap_or("");
            let limit = int_arg(args, "limit", 25, 1, 50);
            send_json(client.post("https://api.dropboxapi.com/2/files/list_folder").bearer_auth(token.context("Dropbox token missing")?).json(&json!({ "path": path, "limit": limit })), "Dropbox").await
        }.await,
        "dropbox_search" => async {
            send_json(client.post("https://api.dropboxapi.com/2/files/search_v2").bearer_auth(token.context("Dropbox token missing")?).json(&json!({ "query": str_arg(args, "query")?, "options": { "max_results": 20 } })), "Dropbox").await
        }.await,
        "spotify_search" => async {
            let typ = str_arg_opt(args, "type").unwrap_or("track");
            let limit = int_arg(args, "limit", 10, 1, 25);
            let mut url = Url::parse("https://api.spotify.com/v1/search")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("type", typ).append_pair("limit", &limit.to_string());
            send_json(client.get(url).bearer_auth(token.context("Spotify token missing")?), "Spotify").await
        }.await,
        "spotify_currently_playing" => async {
            let resp = client.get("https://api.spotify.com/v1/me/player/currently-playing").bearer_auth(token.context("Spotify token missing")?).send().await?;
            if resp.status() == reqwest::StatusCode::NO_CONTENT { return Ok(json!({ "playing": false })); }
            if !resp.status().is_success() { return Err(crate::connectors::http::error_text(resp, "Spotify").await); }
            Ok(resp.json().await?)
        }.await,
        "spotify_list_playlists" => async {
            let limit = int_arg(args, "limit", 20, 1, 50);
            send_json(client.get(format!("https://api.spotify.com/v1/me/playlists?limit={limit}")).bearer_auth(token.context("Spotify token missing")?), "Spotify").await
        }.await,
        "tmdb_search" => async {
            let mut url = Url::parse("https://api.themoviedb.org/3/search/multi")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?);
            let val = send_json(client.get(url).bearer_auth(token.context("TMDB token missing")?), "TMDB").await?;
            let items: Vec<Value> = val.get("results").and_then(|v| v.as_array()).into_iter().flatten().take(12).cloned().collect();
            Ok(json!({ "results": items }))
        }.await,
        "tmdb_trending" => async {
            let val = send_json(client.get("https://api.themoviedb.org/3/trending/all/week").bearer_auth(token.context("TMDB token missing")?), "TMDB").await?;
            let items: Vec<Value> = val.get("results").and_then(|v| v.as_array()).into_iter().flatten().take(12).cloned().collect();
            Ok(json!({ "results": items }))
        }.await,
        "tmdb_movie_details" => async {
            let id = args.get("movie_id").and_then(|v| v.as_i64()).context("movie_id required")?;
            let _ = encode_path_segment(&id.to_string());
            send_json(client.get(format!("https://api.themoviedb.org/3/movie/{id}?append_to_response=credits")).bearer_auth(token.context("TMDB token missing")?), "TMDB").await
        }.await,
        _ => return None,
    };
    Some(res)
}
