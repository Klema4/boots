use anyhow::Context;
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    base_url_or, encode_path_segment, int_arg, opt_token, require_base_url, require_token,
    send_json, str_arg, str_arg_opt, truncate_chars, validate_github_repo,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "github".into(),
            name: "GitHub".into(),
            category: "Developer".into(),
            description: "Browse repositories, search code, inspect pull requests, and manage issues.".into(),
            accent_hex: "#f0f0f0".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Personal Access Token".into(),
            token_placeholder: "ghp_… or github_pat_…".into(),
            setup_hint: "Create a fine-grained or classic GitHub PAT with repo read access (add Issues write if needed), or connect with a GitHub OAuth app.".into(),
            default_scopes: vec!["repo".into(), "read:user".into()],
            capabilities: vec!["List repositories".into(), "List issues & PRs".into(), "Read issue/PR details".into(), "Search code".into()],
            write_capabilities: vec!["Create issues".into()],
            tags: vec!["git".into(), "code".into(), "repos".into(), "pr".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "gitlab".into(),
            name: "GitLab".into(),
            category: "Developer".into(),
            description: "GitLab.com or self-hosted: browse projects, issues, merge requests, and create issues.".into(),
            accent_hex: "#fc6d26".into(),
            auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Personal Access Token".into(),
            token_placeholder: "glpat-…".into(),
            optional_base_url: true,
            base_url_label: Some("GitLab URL (optional, defaults to https://gitlab.com)".into()),
            base_url_placeholder: Some("https://gitlab.com".into()),
            default_base_url: Some("https://gitlab.com".into()),
            setup_hint: "Create a Personal Access Token with read_api (plus api for write actions). Leave URL blank for gitlab.com or enter your self-hosted GitLab URL.".into(),
            default_scopes: vec!["read_api".into(), "api".into()],
            capabilities: vec!["List projects".into(), "List issues & MRs".into()],
            write_capabilities: vec!["Create issues".into()],
            tags: vec!["git".into(), "code".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "gitea".into(),
            name: "Gitea / Forgejo / Codeberg".into(),
            category: "Developer".into(),
            description: "Connect Gitea, Forgejo, or Codeberg instances to browse repos, issues, and PRs.".into(),
            accent_hex: "#609926".into(),
            auth_methods: vec!["token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Access Token".into(),
            token_placeholder: "Token from Settings → Applications".into(),
            requires_base_url: true,
            base_url_label: Some("Instance URL".into()),
            base_url_placeholder: Some("https://codeberg.org or https://gitea.example.com".into()),
            default_base_url: Some("https://codeberg.org".into()),
            setup_hint: "Generate an access token in User Settings → Applications on your Gitea, Forgejo, or Codeberg instance.".into(),
            capabilities: vec!["List repos".into(), "List issues & PRs".into()],
            write_capabilities: vec!["Create issues".into()],
            tags: vec!["git".into(), "forgejo".into(), "codeberg".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "bitbucket".into(),
            name: "Bitbucket".into(),
            category: "Developer".into(),
            description: "List Bitbucket repositories, pull requests, and issues via REST API 2.0.".into(),
            accent_hex: "#0052cc".into(),
            auth_methods: vec!["token".into()],
            supports_write: true,
            allow_multiple: false,
            requires_token: true,
            token_label: "Access token or App password".into(),
            token_placeholder: "ATCTT… or app password".into(),
            username_label: Some("Bitbucket username (only for App password)".into()),
            username_placeholder: Some("Optional if using Bearer token".into()),
            setup_hint: "Paste a Bitbucket workspace/repo access token, or provide your username plus an App password.".into(),
            capabilities: vec!["List repositories".into(), "List pull requests".into()],
            write_capabilities: vec!["Create issues".into()],
            tags: vec!["atlassian".into(), "git".into(), "code".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "github" => vec![
            make_tool("github_list_repos", "List the authenticated GitHub user's repositories sorted by recent updates.", json!({ "type": "object", "properties": { "limit": { "type": "integer", "description": "Max repos (1-30, default 15)" } } }), false),
            make_tool("github_list_issues", "List issues in a GitHub repository (owner/repo). Excludes pull requests.", json!({ "type": "object", "required": ["repo"], "properties": { "repo": { "type": "string" }, "state": { "type": "string", "enum": ["open", "closed", "all"] }, "limit": { "type": "integer" } } }), false),
            make_tool("github_list_prs", "List pull requests in a GitHub repository (owner/repo).", json!({ "type": "object", "required": ["repo"], "properties": { "repo": { "type": "string" }, "state": { "type": "string", "enum": ["open", "closed", "all"] }, "limit": { "type": "integer" } } }), false),
            make_tool("github_get_issue_or_pr", "Fetch details for a specific GitHub issue or pull request number.", json!({ "type": "object", "required": ["repo", "number"], "properties": { "repo": { "type": "string" }, "number": { "type": "integer" } } }), false),
            make_tool("github_search_code", "Search code on GitHub using GitHub code search syntax.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("github_create_issue", "Create a new issue in a GitHub repository (owner/repo).", json!({ "type": "object", "required": ["repo", "title"], "properties": { "repo": { "type": "string" }, "title": { "type": "string" }, "body": { "type": "string" } } }), true),
        ],
        "gitlab" => vec![
            make_tool("gitlab_list_projects", "List GitLab projects accessible to the authenticated user.", json!({ "type": "object", "properties": { "search": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("gitlab_list_issues", "List issues in a GitLab project (id or group/repo).", json!({ "type": "object", "required": ["project"], "properties": { "project": { "type": "string" }, "state": { "type": "string", "enum": ["opened", "closed", "all"] }, "limit": { "type": "integer" } } }), false),
            make_tool("gitlab_list_mrs", "List merge requests in a GitLab project (id or group/repo).", json!({ "type": "object", "required": ["project"], "properties": { "project": { "type": "string" }, "state": { "type": "string", "enum": ["opened", "closed", "merged", "all"] }, "limit": { "type": "integer" } } }), false),
            make_tool("gitlab_create_issue", "Create a new issue in a GitLab project.", json!({ "type": "object", "required": ["project", "title"], "properties": { "project": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" } } }), true),
        ],
        "gitea" => vec![
            make_tool("gitea_list_repos", "List repositories for the authenticated Gitea/Forgejo user.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("gitea_list_issues", "List issues in a Gitea/Forgejo repository (owner/repo).", json!({ "type": "object", "required": ["repo"], "properties": { "repo": { "type": "string" }, "state": { "type": "string", "enum": ["open", "closed", "all"] }, "limit": { "type": "integer" } } }), false),
            make_tool("gitea_list_prs", "List pull requests in a Gitea/Forgejo repository (owner/repo).", json!({ "type": "object", "required": ["repo"], "properties": { "repo": { "type": "string" }, "state": { "type": "string", "enum": ["open", "closed", "all"] }, "limit": { "type": "integer" } } }), false),
            make_tool("gitea_create_issue", "Create an issue in a Gitea/Forgejo repository (owner/repo).", json!({ "type": "object", "required": ["repo", "title"], "properties": { "repo": { "type": "string" }, "title": { "type": "string" }, "body": { "type": "string" } } }), true),
        ],
        "bitbucket" => vec![
            make_tool("bitbucket_list_repos", "List repositories inside a Bitbucket workspace (defaults to user's workspaces).", json!({ "type": "object", "properties": { "workspace": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("bitbucket_list_prs", "List pull requests in a Bitbucket repo (workspace/repo_slug).", json!({ "type": "object", "required": ["repo"], "properties": { "repo": { "type": "string" }, "state": { "type": "string" } } }), false),
            make_tool("bitbucket_create_issue", "Create an issue in a Bitbucket repository (workspace/repo_slug).", json!({ "type": "object", "required": ["repo", "title"], "properties": { "repo": { "type": "string" }, "title": { "type": "string" }, "content": { "type": "string" } } }), true),
        ],
        _ => return None,
    })
}

fn bitbucket_auth(req: reqwest::RequestBuilder, token: &str, config: &ConnectorConfig) -> reqwest::RequestBuilder {
    if let Some(user) = config.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        req.basic_auth(user, Some(token))
    } else {
        req.bearer_auth(token)
    }
}

pub async fn verify(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> Option<anyhow::Result<VerificationOutcome>> {
    let next_config = config.clone();
    let res = match provider {
        "github" => async {
            let token = require_token(secrets, "GitHub")?;
            let body = send_json(
                client
                    .get("https://api.github.com/user")
                    .bearer_auth(token)
                    .header("Accept", "application/vnd.github+json"),
                "GitHub",
            )
            .await?;
            let login = body.get("login").and_then(|v| v.as_str()).unwrap_or("github-user");
            Ok(VerificationOutcome { account_label: format!("@{login}"), config: next_config })
        }
        .await,
        "gitlab" => async {
            let token = require_token(secrets, "GitLab")?;
            let base = base_url_or(config, "https://gitlab.com");
            let body = send_json(
                client.get(format!("{base}/api/v4/user")).bearer_auth(token),
                "GitLab",
            )
            .await?;
            let username = body.get("username").and_then(|v| v.as_str()).unwrap_or("gitlab-user");
            Ok(VerificationOutcome { account_label: format!("@{username}"), config: next_config })
        }
        .await,
        "gitea" => async {
            let token = require_token(secrets, "Gitea")?;
            let base = require_base_url(config, "Gitea instance")?;
            let body = send_json(
                client
                    .get(format!("{base}/api/v1/user"))
                    .header("Authorization", format!("token {token}")),
                "Gitea",
            )
            .await?;
            let login = body.get("login").and_then(|v| v.as_str()).unwrap_or("user");
            Ok(VerificationOutcome { account_label: format!("@{login}"), config: next_config })
        }
        .await,
        "bitbucket" => async {
            let token = require_token(secrets, "Bitbucket")?;
            let body = send_json(
                bitbucket_auth(client.get("https://api.bitbucket.org/2.0/user"), token, config),
                "Bitbucket",
            )
            .await?;
            let label = body
                .get("username")
                .or_else(|| body.get("display_name"))
                .and_then(|v| v.as_str())
                .unwrap_or("Bitbucket user");
            Ok(VerificationOutcome { account_label: label.to_string(), config: next_config })
        }
        .await,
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
        "github_list_repos" => async {
            let token = token.context("GitHub token missing")?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://api.github.com/user/repos?sort=updated&per_page={limit}");
            let arr = send_json(client.get(&url).bearer_auth(token).header("Accept", "application/vnd.github+json"), "GitHub").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().map(|r| json!({
                "full_name": r.get("full_name"), "description": r.get("description"),
                "private": r.get("private"), "language": r.get("language"),
                "updated_at": r.get("updated_at"), "html_url": r.get("html_url"),
                "open_issues_count": r.get("open_issues_count"),
            })).collect();
            Ok(json!({ "repositories": items }))
        }
        .await,
        "github_list_issues" => async {
            let token = token.context("GitHub token missing")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("open");
            let state = if matches!(state, "open" | "closed" | "all") { state } else { "open" };
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://api.github.com/repos/{repo}/issues?state={state}&per_page={limit}");
            let arr = send_json(client.get(&url).bearer_auth(token).header("Accept", "application/vnd.github+json"), "GitHub").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().filter(|i| i.get("pull_request").is_none()).map(|i| json!({
                "number": i.get("number"), "title": i.get("title"), "state": i.get("state"),
                "author": i.pointer("/user/login"), "created_at": i.get("created_at"), "html_url": i.get("html_url"),
            })).collect();
            Ok(json!({ "repo": repo, "issues": items }))
        }
        .await,
        "github_list_prs" => async {
            let token = token.context("GitHub token missing")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("open");
            let state = if matches!(state, "open" | "closed" | "all") { state } else { "open" };
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("https://api.github.com/repos/{repo}/pulls?state={state}&per_page={limit}");
            let arr = send_json(client.get(&url).bearer_auth(token).header("Accept", "application/vnd.github+json"), "GitHub").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().map(|pr| json!({
                "number": pr.get("number"), "title": pr.get("title"), "state": pr.get("state"),
                "draft": pr.get("draft"), "author": pr.pointer("/user/login"),
                "head": pr.pointer("/head/ref"), "base": pr.pointer("/base/ref"),
                "updated_at": pr.get("updated_at"), "html_url": pr.get("html_url"),
            })).collect();
            Ok(json!({ "repo": repo, "pull_requests": items }))
        }
        .await,
        "github_get_issue_or_pr" => async {
            let token = token.context("GitHub token missing")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let number = args.get("number").and_then(|v| v.as_i64()).filter(|&n| n > 0).context("positive 'number' is required")?;
            let url = format!("https://api.github.com/repos/{repo}/issues/{number}");
            let i = send_json(client.get(&url).bearer_auth(token).header("Accept", "application/vnd.github+json"), "GitHub").await?;
            Ok(json!({
                "number": i.get("number"), "title": i.get("title"), "state": i.get("state"),
                "is_pr": i.get("pull_request").is_some(), "author": i.pointer("/user/login"),
                "body": i.get("body").and_then(|v| v.as_str()).map(|b| truncate_chars(b, 4000)),
                "html_url": i.get("html_url"), "comments": i.get("comments"),
            }))
        }
        .await,
        "github_search_code" => async {
            let token = token.context("GitHub token missing")?;
            let limit = int_arg(args, "limit", 10, 1, 15);
            let mut url = Url::parse("https://api.github.com/search/code")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("per_page", &limit.to_string());
            let val = send_json(client.get(url).bearer_auth(token).header("Accept", "application/vnd.github+json"), "GitHub search").await?;
            let items: Vec<Value> = val.get("items").and_then(|v| v.as_array()).into_iter().flatten().map(|item| json!({
                "repo": item.pointer("/repository/full_name"), "path": item.get("path"), "html_url": item.get("html_url"),
            })).collect();
            Ok(json!({ "total_count": val.get("total_count"), "items": items }))
        }
        .await,
        "github_create_issue" => async {
            let token = token.context("GitHub token missing")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let url = format!("https://api.github.com/repos/{repo}/issues");
            let i = send_json(
                client.post(&url).bearer_auth(token).header("Accept", "application/vnd.github+json")
                    .json(&json!({ "title": str_arg(args, "title")?, "body": str_arg_opt(args, "body").unwrap_or("") })),
                "GitHub",
            ).await?;
            Ok(json!({ "number": i.get("number"), "title": i.get("title"), "html_url": i.get("html_url") }))
        }
        .await,
        "gitlab_list_projects" => async {
            let token = token.context("GitLab token missing")?;
            let base = base_url_or(config, "https://gitlab.com");
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut url = Url::parse(&format!("{base}/api/v4/projects"))?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("membership", "true").append_pair("order_by", "last_activity_at").append_pair("per_page", &limit.to_string());
                if let Some(s) = str_arg_opt(args, "search").filter(|s| !s.trim().is_empty()) {
                    q.append_pair("search", s);
                }
            }
            let arr = send_json(client.get(url).bearer_auth(token), "GitLab").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().map(|p| json!({
                "id": p.get("id"), "path_with_namespace": p.get("path_with_namespace"),
                "description": p.get("description"), "web_url": p.get("web_url"),
            })).collect();
            Ok(json!({ "projects": items }))
        }
        .await,
        "gitlab_list_issues" => async {
            let token = token.context("GitLab token missing")?;
            let base = base_url_or(config, "https://gitlab.com");
            let proj = encode_path_segment(str_arg(args, "project")?);
            let state = str_arg_opt(args, "state").unwrap_or("opened");
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("{base}/api/v4/projects/{proj}/issues?state={state}&per_page={limit}");
            let arr = send_json(client.get(&url).bearer_auth(token), "GitLab").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().map(|i| json!({
                "iid": i.get("iid"), "title": i.get("title"), "state": i.get("state"),
                "author": i.pointer("/author/username"), "web_url": i.get("web_url"),
            })).collect();
            Ok(json!({ "issues": items }))
        }
        .await,
        "gitlab_list_mrs" => async {
            let token = token.context("GitLab token missing")?;
            let base = base_url_or(config, "https://gitlab.com");
            let proj = encode_path_segment(str_arg(args, "project")?);
            let state = str_arg_opt(args, "state").unwrap_or("opened");
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("{base}/api/v4/projects/{proj}/merge_requests?state={state}&per_page={limit}");
            let arr = send_json(client.get(&url).bearer_auth(token), "GitLab").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().map(|m| json!({
                "iid": m.get("iid"), "title": m.get("title"), "state": m.get("state"),
                "source_branch": m.get("source_branch"), "target_branch": m.get("target_branch"),
                "web_url": m.get("web_url"),
            })).collect();
            Ok(json!({ "merge_requests": items }))
        }
        .await,
        "gitlab_create_issue" => async {
            let token = token.context("GitLab token missing")?;
            let base = base_url_or(config, "https://gitlab.com");
            let proj = encode_path_segment(str_arg(args, "project")?);
            let url = format!("{base}/api/v4/projects/{proj}/issues");
            send_json(
                client.post(&url).bearer_auth(token).json(&json!({
                    "title": str_arg(args, "title")?,
                    "description": str_arg_opt(args, "description").unwrap_or("")
                })),
                "GitLab",
            ).await
        }
        .await,
        "gitea_list_repos" => async {
            let token = token.context("Gitea token missing")?;
            let base = require_base_url(config, "Gitea instance")?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("{base}/api/v1/user/repos?limit={limit}");
            let arr = send_json(client.get(&url).header("Authorization", format!("token {token}")), "Gitea").await?;
            let items: Vec<Value> = arr.as_array().into_iter().flatten().map(|r| json!({
                "full_name": r.get("full_name"), "description": r.get("description"),
                "private": r.get("private"), "html_url": r.get("html_url"),
            })).collect();
            Ok(json!({ "repositories": items }))
        }
        .await,
        "gitea_list_issues" => async {
            let token = token.context("Gitea token missing")?;
            let base = require_base_url(config, "Gitea instance")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("open");
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("{base}/api/v1/repos/{repo}/issues?type=issues&state={state}&limit={limit}");
            send_json(client.get(&url).header("Authorization", format!("token {token}")), "Gitea").await
        }
        .await,
        "gitea_list_prs" => async {
            let token = token.context("Gitea token missing")?;
            let base = require_base_url(config, "Gitea instance")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("open");
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = format!("{base}/api/v1/repos/{repo}/pulls?state={state}&limit={limit}");
            send_json(client.get(&url).header("Authorization", format!("token {token}")), "Gitea").await
        }
        .await,
        "gitea_create_issue" => async {
            let token = token.context("Gitea token missing")?;
            let base = require_base_url(config, "Gitea instance")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let url = format!("{base}/api/v1/repos/{repo}/issues");
            send_json(
                client.post(&url).header("Authorization", format!("token {token}"))
                    .json(&json!({ "title": str_arg(args, "title")?, "body": str_arg_opt(args, "body").unwrap_or("") })),
                "Gitea",
            ).await
        }
        .await,
        "bitbucket_list_repos" => async {
            let token = token.context("Bitbucket token missing")?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let url = if let Some(ws) = str_arg_opt(args, "workspace").filter(|s| !s.trim().is_empty()) {
                format!("https://api.bitbucket.org/2.0/repositories/{}?pagelen={limit}", encode_path_segment(ws))
            } else {
                format!("https://api.bitbucket.org/2.0/repositories?role=member&pagelen={limit}")
            };
            send_json(bitbucket_auth(client.get(&url), token, config), "Bitbucket").await
        }
        .await,
        "bitbucket_list_prs" => async {
            let token = token.context("Bitbucket token missing")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let state = str_arg_opt(args, "state").unwrap_or("OPEN");
            let url = format!("https://api.bitbucket.org/2.0/repositories/{repo}/pullrequests?state={state}");
            send_json(bitbucket_auth(client.get(&url), token, config), "Bitbucket").await
        }
        .await,
        "bitbucket_create_issue" => async {
            let token = token.context("Bitbucket token missing")?;
            let repo = validate_github_repo(str_arg(args, "repo")?)?;
            let url = format!("https://api.bitbucket.org/2.0/repositories/{repo}/issues");
            send_json(
                bitbucket_auth(client.post(&url), token, config).json(&json!({
                    "title": str_arg(args, "title")?,
                    "content": { "raw": str_arg_opt(args, "content").unwrap_or("") }
                })),
                "Bitbucket",
            ).await
        }
        .await,
        _ => return None,
    };
    Some(res)
}
