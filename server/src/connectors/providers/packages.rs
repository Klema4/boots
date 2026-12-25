use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{encode_path_segment, int_arg, send_json, str_arg, str_arg_opt};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

fn public_dev(id: &str, name: &str, description: &str, accent_hex: &str, caps: &[&str], tags: &[&str]) -> ConnectorCatalogEntry {
    ConnectorCatalogEntry {
        id: id.into(),
        name: name.into(),
        category: "Developer".into(),
        description: description.into(),
        accent_hex: accent_hex.into(),
        auth_methods: vec!["none".into()],
        supports_write: false,
        requires_token: false,
        token_label: "Not required".into(),
        token_placeholder: "No API key needed".into(),
        setup_hint: "Public developer registry API. Click Connect & verify — no API key required.".into(),
        capabilities: caps.iter().map(|s| (*s).into()).collect(),
        tags: tags.iter().map(|s| (*s).into()).collect(),
        ..Default::default()
    }
}

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        public_dev("npm", "npm Registry", "Search npm packages, inspect latest versions/deps, and check download stats.", "#cb3837", &["Search packages", "Get package info", "Weekly downloads"], &["public", "no-auth", "javascript", "node", "packages"]),
        public_dev("pypi", "PyPI", "Inspect Python packages, versions, descriptions, and dependencies on PyPI.", "#3775a9", &["Get package info & releases"], &["public", "no-auth", "python", "packages"]),
        public_dev("crates_io", "crates.io", "Search Rust crates, check download counts, versions, and documentation links.", "#dea584", &["Search crates", "Get crate metadata"], &["public", "no-auth", "rust", "cargo", "packages"]),
        public_dev("rubygems", "RubyGems", "Search Ruby gems and inspect latest versions, licenses, and dependencies.", "#e9573f", &["Search gems", "Get gem details"], &["public", "no-auth", "ruby", "packages"]),
        public_dev("packagist", "Packagist (PHP)", "Search PHP Composer packages and inspect release versions.", "#f28d1a", &["Search packages", "Get package info"], &["public", "no-auth", "php", "composer", "packages"]),
        public_dev("nuget", "NuGet (.NET)", "Search .NET NuGet packages and inspect versions and descriptions.", "#004880", &["Search NuGet packages"], &["public", "no-auth", "dotnet", "csharp", "packages"]),
        public_dev("maven_central", "Maven Central", "Search Java & Kotlin artifacts and latest versions on Maven Central.", "#c71a36", &["Search artifacts"], &["public", "no-auth", "java", "kotlin", "maven"]),
        public_dev("dockerhub", "Docker Hub", "Search public container repositories and inspect available image tags.", "#2496ed", &["Search repos", "List tags"], &["public", "no-auth", "docker", "containers"]),
        public_dev("osv", "OSV.dev Security", "Query open-source security advisories & CVEs for any package/version across ecosystems.", "#ef4444", &["Check vulnerabilities", "Lookup CVE/OSV ID"], &["public", "no-auth", "security", "cve", "advisories"]),
        public_dev("stackexchange", "Stack Exchange", "Search Stack Overflow (or any Stack Exchange site) questions and top answers.", "#f48024", &["Search questions", "Read top answers"], &["public", "no-auth", "stackoverflow", "qa"]),
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "npm" => vec![
            make_tool("npm_search", "Search npm packages.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "size": { "type": "integer" } } }), false),
            make_tool("npm_package_info", "Get latest version, license, repository, and description for an npm package.", json!({ "type": "object", "required": ["package"], "properties": { "package": { "type": "string" } } }), false),
            make_tool("npm_downloads", "Get weekly download count for an npm package.", json!({ "type": "object", "required": ["package"], "properties": { "package": { "type": "string" } } }), false),
        ],
        "pypi" => vec![
            make_tool("pypi_package_info", "Get metadata, latest version, and requirements for a PyPI package.", json!({ "type": "object", "required": ["package"], "properties": { "package": { "type": "string" } } }), false),
        ],
        "crates_io" => vec![
            make_tool("crates_search", "Search Rust crates on crates.io.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "per_page": { "type": "integer" } } }), false),
            make_tool("crates_get_info", "Get crate metadata, latest version, and recent downloads from crates.io.", json!({ "type": "object", "required": ["name"], "properties": { "name": { "type": "string" } } }), false),
        ],
        "rubygems" => vec![
            make_tool("rubygems_search", "Search Ruby gems.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("rubygems_info", "Get metadata for a RubyGem.", json!({ "type": "object", "required": ["name"], "properties": { "name": { "type": "string" } } }), false),
        ],
        "packagist" => vec![
            make_tool("packagist_search", "Search PHP Composer packages on Packagist.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("packagist_info", "Get metadata for a vendor/package on Packagist.", json!({ "type": "object", "required": ["package"], "properties": { "package": { "type": "string" } } }), false),
        ],
        "nuget" => vec![
            make_tool("nuget_search", "Search .NET NuGet packages.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "take": { "type": "integer" } } }), false),
        ],
        "maven_central" => vec![
            make_tool("maven_search", "Search Java/Kotlin artifacts on Maven Central.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "rows": { "type": "integer" } } }), false),
        ],
        "dockerhub" => vec![
            make_tool("dockerhub_search", "Search Docker Hub repositories.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "page_size": { "type": "integer" } } }), false),
            make_tool("dockerhub_list_tags", "List recent tags for a Docker Hub image (e.g. 'library/nginx' or 'owner/repo').", json!({ "type": "object", "required": ["repo"], "properties": { "repo": { "type": "string" }, "page_size": { "type": "integer" } } }), false),
        ],
        "osv" => vec![
            make_tool("osv_query_package", "Check OSV.dev vulnerabilities for a package (ecosystem e.g. 'npm', 'PyPI', 'crates.io', 'Go', 'Maven').", json!({ "type": "object", "required": ["ecosystem", "name"], "properties": { "ecosystem": { "type": "string" }, "name": { "type": "string" }, "version": { "type": "string" } } }), false),
            make_tool("osv_get_vuln", "Fetch full advisory details for an OSV/GHSA/CVE ID.", json!({ "type": "object", "required": ["id"], "properties": { "id": { "type": "string" } } }), false),
        ],
        "stackexchange" => vec![
            make_tool("se_search", "Search Stack Overflow (or another Stack Exchange site, default 'stackoverflow').", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "site": { "type": "string" }, "pagesize": { "type": "integer" } } }), false),
            make_tool("se_get_answers", "Get answers for a Stack Exchange question ID.", json!({ "type": "object", "required": ["question_id"], "properties": { "question_id": { "type": "integer" }, "site": { "type": "string" } } }), false),
        ],
        _ => return None,
    })
}

pub async fn verify(
    _client: &Client,
    provider: &str,
    _secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> Option<anyhow::Result<VerificationOutcome>> {
    let label = match provider {
        "npm" => "Public · npm Registry",
        "pypi" => "Public · PyPI JSON API",
        "crates_io" => "Public · crates.io API",
        "rubygems" => "Public · RubyGems API",
        "packagist" => "Public · Packagist API",
        "nuget" => "Public · NuGet Search API",
        "maven_central" => "Public · Maven Central",
        "dockerhub" => "Public · Docker Hub",
        "osv" => "Public · OSV.dev Advisories",
        "stackexchange" => "Public · Stack Exchange",
        _ => return None,
    };
    Some(Ok(VerificationOutcome {
        account_label: label.into(),
        config: config.clone(),
    }))
}

pub async fn execute(
    client: &Client,
    _provider: &str,
    tool_name: &str,
    _secrets: &ConnectorSecrets,
    _config: &ConnectorConfig,
    args: &Value,
) -> Option<anyhow::Result<Value>> {
    let res = match tool_name {
        "npm_search" => async {
            let size = int_arg(args, "size", 10, 1, 20);
            let mut url = Url::parse("https://registry.npmjs.org/-/v1/search")?;
            url.query_pairs_mut().append_pair("text", str_arg(args, "query")?).append_pair("size", &size.to_string());
            let val = send_json(client.get(url), "npm").await?;
            let items: Vec<Value> = val.get("objects").and_then(|v| v.as_array()).into_iter().flatten().map(|o| {
                let p = o.get("package").unwrap_or(&Value::Null);
                json!({ "name": p.get("name"), "version": p.get("version"), "description": p.get("description"), "npm": p.pointer("/links/npm") })
            }).collect();
            Ok(json!({ "packages": items }))
        }.await,
        "npm_package_info" => async {
            let pkg = encode_path_segment(str_arg(args, "package")?);
            let val = send_json(client.get(format!("https://registry.npmjs.org/{pkg}/latest")), "npm").await?;
            Ok(json!({ "name": val.get("name"), "version": val.get("version"), "description": val.get("description"), "license": val.get("license"), "homepage": val.get("homepage"), "dependencies": val.get("dependencies") }))
        }.await,
        "npm_downloads" => async {
            let pkg = encode_path_segment(str_arg(args, "package")?);
            send_json(client.get(format!("https://api.npmjs.org/downloads/point/last-week/{pkg}")), "npm").await
        }.await,
        "pypi_package_info" => async {
            let pkg = encode_path_segment(str_arg(args, "package")?);
            let val = send_json(client.get(format!("https://pypi.org/pypi/{pkg}/json")), "PyPI").await?;
            let info = val.get("info").unwrap_or(&Value::Null);
            Ok(json!({
                "name": info.get("name"), "version": info.get("version"), "summary": info.get("summary"),
                "license": info.get("license"), "requires_python": info.get("requires_python"),
                "home_page": info.get("home_page"), "requires_dist": info.get("requires_dist"),
            }))
        }.await,
        "crates_search" => async {
            let per = int_arg(args, "per_page", 10, 1, 20);
            let mut url = Url::parse("https://crates.io/api/v1/crates")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("per_page", &per.to_string());
            let val = send_json(client.get(url), "crates.io").await?;
            let items: Vec<Value> = val.get("crates").and_then(|v| v.as_array()).into_iter().flatten().map(|c| json!({
                "name": c.get("name"), "max_stable_version": c.get("max_stable_version"),
                "downloads": c.get("downloads"), "description": c.get("description"), "repository": c.get("repository"),
            })).collect();
            Ok(json!({ "crates": items }))
        }.await,
        "crates_get_info" => async {
            let name = encode_path_segment(str_arg(args, "name")?);
            let val = send_json(client.get(format!("https://crates.io/api/v1/crates/{name}")), "crates.io").await?;
            Ok(val.get("crate").cloned().unwrap_or(val))
        }.await,
        "rubygems_search" => async {
            let mut url = Url::parse("https://rubygems.org/api/v1/search.json")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?);
            let val = send_json(client.get(url), "RubyGems").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().take(12).cloned().collect();
            Ok(json!({ "gems": items }))
        }.await,
        "rubygems_info" => async {
            let name = encode_path_segment(str_arg(args, "name")?);
            send_json(client.get(format!("https://rubygems.org/api/v1/gems/{name}.json")), "RubyGems").await
        }.await,
        "packagist_search" => async {
            let mut url = Url::parse("https://packagist.org/search.json")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("per_page", "12");
            send_json(client.get(url), "Packagist").await
        }.await,
        "packagist_info" => async {
            let pkg = str_arg(args, "package")?;
            let (vendor, name) = pkg.split_once('/').ok_or_else(|| anyhow::anyhow!("package must be 'vendor/name'"))?;
            send_json(client.get(format!("https://repo.packagist.org/p2/{}/{}.json", encode_path_segment(vendor), encode_path_segment(name))), "Packagist").await
        }.await,
        "nuget_search" => async {
            let take = int_arg(args, "take", 10, 1, 20);
            let mut url = Url::parse("https://azuresearch-usnc.nuget.org/query")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("take", &take.to_string());
            let val = send_json(client.get(url), "NuGet").await?;
            let items: Vec<Value> = val.get("data").and_then(|v| v.as_array()).into_iter().flatten().map(|p| json!({
                "id": p.get("id"), "version": p.get("version"), "description": p.get("description"), "totalDownloads": p.get("totalDownloads"),
            })).collect();
            Ok(json!({ "packages": items }))
        }.await,
        "maven_search" => async {
            let rows = int_arg(args, "rows", 10, 1, 20);
            let mut url = Url::parse("https://search.maven.org/solrsearch/select")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("rows", &rows.to_string()).append_pair("wt", "json");
            let val = send_json(client.get(url), "Maven Central").await?;
            Ok(json!({ "artifacts": val.pointer("/response/docs") }))
        }.await,
        "dockerhub_search" => async {
            let size = int_arg(args, "page_size", 10, 1, 25);
            let mut url = Url::parse("https://hub.docker.com/v2/search/repositories/")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?).append_pair("page_size", &size.to_string());
            send_json(client.get(url), "Docker Hub").await
        }.await,
        "dockerhub_list_tags" => async {
            let repo = crate::connectors::http::validate_github_repo(str_arg(args, "repo")?)?;
            let size = int_arg(args, "page_size", 15, 1, 30);
            send_json(client.get(format!("https://hub.docker.com/v2/repositories/{repo}/tags?page_size={size}")), "Docker Hub").await
        }.await,
        "osv_query_package" => async {
            let mut body = json!({ "package": { "ecosystem": str_arg(args, "ecosystem")?, "name": str_arg(args, "name")? } });
            if let Some(ver) = str_arg_opt(args, "version").filter(|s| !s.trim().is_empty()) { body["version"] = json!(ver); }
            send_json(client.post("https://api.osv.dev/v1/query").json(&body), "OSV.dev").await
        }.await,
        "osv_get_vuln" => async {
            let id = encode_path_segment(str_arg(args, "id")?);
            send_json(client.get(format!("https://api.osv.dev/v1/vulns/{id}")), "OSV.dev").await
        }.await,
        "se_search" => async {
            let site = str_arg_opt(args, "site").unwrap_or("stackoverflow");
            let size = int_arg(args, "pagesize", 8, 1, 20);
            let mut url = Url::parse("https://api.stackexchange.com/2.3/search/advanced")?;
            url.query_pairs_mut().append_pair("order", "desc").append_pair("sort", "relevance").append_pair("q", str_arg(args, "query")?).append_pair("site", site).append_pair("pagesize", &size.to_string());
            let val = send_json(client.get(url), "Stack Exchange").await?;
            let items: Vec<Value> = val.get("items").and_then(|v| v.as_array()).into_iter().flatten().map(|q| json!({
                "question_id": q.get("question_id"), "title": q.get("title"), "score": q.get("score"),
                "is_answered": q.get("is_answered"), "answer_count": q.get("answer_count"), "link": q.get("link"),
            })).collect();
            Ok(json!({ "questions": items }))
        }.await,
        "se_get_answers" => async {
            let qid = args.get("question_id").and_then(|v| v.as_i64()).ok_or_else(|| anyhow::anyhow!("question_id required"))?;
            let site = str_arg_opt(args, "site").unwrap_or("stackoverflow");
            let mut url = Url::parse(&format!("https://api.stackexchange.com/2.3/questions/{qid}/answers"))?;
            url.query_pairs_mut().append_pair("order", "desc").append_pair("sort", "votes").append_pair("site", site).append_pair("filter", "withbody").append_pair("pagesize", "5");
            send_json(client.get(url), "Stack Exchange").await
        }.await,
        _ => return None,
    };
    Some(res)
}
