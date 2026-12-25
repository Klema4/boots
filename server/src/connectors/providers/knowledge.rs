use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    encode_path_segment, extract_xml_attr, extract_xml_tag, int_arg, public_client, send_json, send_text,
    split_xml_blocks, str_arg, str_arg_opt, strip_html_tags, truncate_chars,
    validate_public_fetch_url,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

fn public_entry(
    id: &str,
    name: &str,
    category: &str,
    description: &str,
    accent_hex: &str,
    capabilities: &[&str],
    tags: &[&str],
) -> ConnectorCatalogEntry {
    ConnectorCatalogEntry {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        description: description.into(),
        accent_hex: accent_hex.into(),
        auth_methods: vec!["none".into()],
        supports_write: false,
        requires_token: false,
        token_label: "Not required".into(),
        token_placeholder: "No API key needed".into(),
        setup_hint: "Public zero-auth connector. Click Connect & verify to enable immediately — no API key required.".into(),
        capabilities: capabilities.iter().map(|s| (*s).into()).collect(),
        tags: tags.iter().map(|s| (*s).into()).collect(),
        ..Default::default()
    }
}

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        public_entry("wikipedia", "Wikipedia", "Knowledge", "Search Wikipedia in any language and read concise summaries or full article extracts.", "#e5e5e5", &["Search articles", "Get summary", "Read extract"], &["public", "no-auth", "wiki", "encyclopedia"]),
        public_entry("wikidata", "Wikidata", "Knowledge", "Search structured Wikidata entities (people, orgs, places, IDs) and inspect claims.", "#339966", &["Search entities", "Get entity details"], &["public", "no-auth", "knowledge-graph"]),
        public_entry("arxiv", "arXiv", "Knowledge", "Search scientific preprints (AI, CS, physics, math) and fetch paper abstracts.", "#b31b1b", &["Search preprints", "Get paper by ID"], &["public", "no-auth", "science", "papers", "research"]),
        public_entry("pubmed", "PubMed", "Knowledge", "Search biomedical literature and read paper abstracts via NCBI E-utilities.", "#326599", &["Search PubMed", "Fetch abstracts & metadata"], &["public", "no-auth", "medicine", "science", "papers"]),
        public_entry("openalex", "OpenAlex", "Knowledge", "Search 250M+ scholarly papers, citations, authors, and open-access links.", "#f59e0b", &["Search works", "Search authors"], &["public", "no-auth", "science", "citations", "academic"]),
        public_entry("crossref", "Crossref", "Knowledge", "Resolve academic DOIs and search peer-reviewed journal metadata.", "#00a2e8", &["Search works", "Lookup DOI"], &["public", "no-auth", "doi", "academic", "papers"]),
        public_entry("open_library", "Open Library", "Knowledge", "Search millions of books, authors, editions, and ISBN records.", "#c27c3e", &["Search books", "Lookup ISBN"], &["public", "no-auth", "books", "isbn"]),
        public_entry("hackernews", "Hacker News", "Knowledge", "Read top/new/best/Ask/Show HN stories, search HN via Algolia, and fetch comments.", "#ff6600", &["Top/New/Best stories", "Search HN", "Read item & comments"], &["public", "no-auth", "news", "tech", "hn"]),
        public_entry("lobsters", "Lobsters", "Knowledge", "Browse hottest and newest engineering discussions on lobste.rs.", "#ac130d", &["Hottest stories", "Newest stories", "Filter by tag"], &["public", "no-auth", "news", "tech"]),
        public_entry("dictionary", "Dictionary API", "Knowledge", "Look up English definitions, phonetics, synonyms, and example sentences.", "#8b5cf6", &["Define words"], &["public", "no-auth", "language", "definitions"]),
        public_entry("rest_countries", "REST Countries", "Knowledge", "Get country facts, capitals, currencies, languages, timezones, and populations.", "#14b8a6", &["Search countries", "Lookup by code"], &["public", "no-auth", "geography", "facts"]),
        public_entry("rss", "RSS / Atom Reader", "Knowledge", "Read and parse any public RSS 2.0 or Atom news/blog feed into clean JSON items.", "#f97316", &["Fetch RSS & Atom feeds"], &["public", "no-auth", "news", "feeds", "blogs"]),
        public_entry("web_fetch", "Public Web Fetch", "AI & Search", "Fetch any public HTTPS/HTTP webpage and extract readable text & title (SSRF-safe).", "#06b6d4", &["Fetch webpage text"], &["public", "no-auth", "web", "scrape", "reader"]),
        public_entry("wayback", "Wayback Machine", "Knowledge", "Check Internet Archive Wayback snapshots and archived URLs for any webpage.", "#64748b", &["Lookup latest snapshot"], &["public", "no-auth", "archive", "history"]),
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "wikipedia" => vec![
            make_tool("wiki_search", "Search Wikipedia articles (lang defaults to 'en', e.g. 'cs', 'de', 'fr').", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "lang": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("wiki_summary", "Get the concise summary of a Wikipedia article title.", json!({ "type": "object", "required": ["title"], "properties": { "title": { "type": "string" }, "lang": { "type": "string" } } }), false),
            make_tool("wiki_extract", "Read the plain-text lead/body extract of a Wikipedia article.", json!({ "type": "object", "required": ["title"], "properties": { "title": { "type": "string" }, "lang": { "type": "string" } } }), false),
        ],
        "wikidata" => vec![
            make_tool("wikidata_search", "Search Wikidata entities by name/keyword.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "lang": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("wikidata_get_entity", "Get label, description, aliases, and Wikipedia sitelinks for a Wikidata Q-ID.", json!({ "type": "object", "required": ["id"], "properties": { "id": { "type": "string" }, "lang": { "type": "string" } } }), false),
        ],
        "arxiv" => vec![
            make_tool("arxiv_search", "Search scientific preprints on arXiv.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "max_results": { "type": "integer" } } }), false),
            make_tool("arxiv_get_paper", "Fetch metadata and abstract for a specific arXiv ID (e.g. '2401.00001').", json!({ "type": "object", "required": ["id"], "properties": { "id": { "type": "string" } } }), false),
        ],
        "pubmed" => vec![
            make_tool("pubmed_search", "Search PubMed biomedical literature and return matching PMIDs & summaries.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "retmax": { "type": "integer" } } }), false),
            make_tool("pubmed_fetch_abstract", "Fetch the abstract text for a PubMed ID (PMID).", json!({ "type": "object", "required": ["pmid"], "properties": { "pmid": { "type": "string" } } }), false),
        ],
        "openalex" => vec![
            make_tool("openalex_search_works", "Search scholarly papers in OpenAlex.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "per_page": { "type": "integer" } } }), false),
            make_tool("openalex_search_authors", "Search academic authors in OpenAlex.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "per_page": { "type": "integer" } } }), false),
        ],
        "crossref" => vec![
            make_tool("crossref_search", "Search academic publications in Crossref.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "rows": { "type": "integer" } } }), false),
            make_tool("crossref_lookup_doi", "Look up metadata for a specific DOI.", json!({ "type": "object", "required": ["doi"], "properties": { "doi": { "type": "string" } } }), false),
        ],
        "open_library" => vec![
            make_tool("openlib_search_books", "Search books on Open Library.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("openlib_lookup_isbn", "Look up book metadata by ISBN-10 or ISBN-13.", json!({ "type": "object", "required": ["isbn"], "properties": { "isbn": { "type": "string" } } }), false),
        ],
        "hackernews" => vec![
            make_tool("hn_stories", "List Hacker News stories by feed ('top', 'new', 'best', 'ask', 'show').", json!({ "type": "object", "properties": { "feed": { "type": "string", "enum": ["top", "new", "best", "ask", "show"] }, "limit": { "type": "integer" } } }), false),
            make_tool("hn_search", "Search Hacker News stories and comments via Algolia.", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" }, "hits_per_page": { "type": "integer" } } }), false),
            make_tool("hn_get_item", "Fetch a Hacker News story or comment tree by ID.", json!({ "type": "object", "required": ["id"], "properties": { "id": { "type": "integer" } } }), false),
        ],
        "lobsters" => vec![
            make_tool("lobsters_stories", "List Lobsters stories ('hottest', 'newest', or tag).", json!({ "type": "object", "properties": { "feed": { "type": "string", "enum": ["hottest", "newest"] }, "tag": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "dictionary" => vec![
            make_tool("dictionary_define", "Look up English definitions, pronunciation, and examples for a word.", json!({ "type": "object", "required": ["word"], "properties": { "word": { "type": "string" } } }), false),
        ],
        "rest_countries" => vec![
            make_tool("countries_search", "Look up country info by name or ISO code (e.g. 'Czechia', 'CZ', 'JP').", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
        ],
        "rss" => vec![
            make_tool("rss_fetch_feed", "Fetch and parse a public RSS 2.0 or Atom feed URL into structured items.", json!({ "type": "object", "required": ["url"], "properties": { "url": { "type": "string" }, "limit": { "type": "integer" } } }), false),
        ],
        "web_fetch" => vec![
            make_tool("web_fetch_text", "Fetch a public URL and extract its title and clean readable text.", json!({ "type": "object", "required": ["url"], "properties": { "url": { "type": "string" } } }), false),
        ],
        "wayback" => vec![
            make_tool("wayback_lookup", "Find the closest archived Wayback Machine snapshot for a URL.", json!({ "type": "object", "required": ["url"], "properties": { "url": { "type": "string" }, "timestamp": { "type": "string", "description": "Optional YYYYMMDDhhmmss" } } }), false),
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
        "wikipedia" => "Public · Wikipedia API",
        "wikidata" => "Public · Wikidata API",
        "arxiv" => "Public · arXiv API",
        "pubmed" => "Public · NCBI PubMed",
        "openalex" => "Public · OpenAlex API",
        "crossref" => "Public · Crossref Polite API",
        "open_library" => "Public · Open Library",
        "hackernews" => "Public · HN & Algolia API",
        "lobsters" => "Public · lobste.rs",
        "dictionary" => "Public · dictionaryapi.dev",
        "rest_countries" => "Public · REST Countries",
        "rss" => "Public · RSS/Atom Reader",
        "web_fetch" => "Public · SSRF-safe Fetch",
        "wayback" => "Public · Internet Archive",
        _ => return None,
    };
    Some(Ok(VerificationOutcome {
        account_label: label.into(),
        config: config.clone(),
    }))
}

fn sanitize_lang(raw: Option<&str>) -> String {
    let s = raw.unwrap_or("en").trim().to_ascii_lowercase();
    if !s.is_empty() && s.len() <= 10 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        s
    } else {
        "en".to_string()
    }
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
        "wiki_search" => async {
            let lang = sanitize_lang(str_arg_opt(args, "lang"));
            let limit = int_arg(args, "limit", 8, 1, 20);
            let mut url = Url::parse(&format!("https://{lang}.wikipedia.org/w/api.php"))?;
            url.query_pairs_mut()
                .append_pair("action", "query").append_pair("list", "search")
                .append_pair("srsearch", str_arg(args, "query")?)
                .append_pair("srlimit", &limit.to_string())
                .append_pair("format", "json");
            let val = send_json(client.get(url), "Wikipedia").await?;
            let items: Vec<Value> = val.pointer("/query/search").and_then(|v| v.as_array()).into_iter().flatten().map(|r| json!({
                "title": r.get("title"),
                "pageid": r.get("pageid"),
                "snippet": r.get("snippet").and_then(|v| v.as_str()).map(strip_html_tags),
            })).collect();
            Ok(json!({ "lang": lang, "results": items }))
        }.await,
        "wiki_summary" => async {
            let lang = sanitize_lang(str_arg_opt(args, "lang"));
            let title = encode_path_segment(str_arg(args, "title")?.replace(' ', "_").as_str());
            let val = send_json(client.get(format!("https://{lang}.wikipedia.org/api/rest_v1/page/summary/{title}")), "Wikipedia").await?;
            Ok(json!({
                "title": val.get("title"), "description": val.get("description"),
                "extract": val.get("extract"), "url": val.pointer("/content_urls/desktop/page"),
            }))
        }.await,
        "wiki_extract" => async {
            let lang = sanitize_lang(str_arg_opt(args, "lang"));
            let mut url = Url::parse(&format!("https://{lang}.wikipedia.org/w/api.php"))?;
            url.query_pairs_mut()
                .append_pair("action", "query").append_pair("prop", "extracts")
                .append_pair("explaintext", "1").append_pair("titles", str_arg(args, "title")?)
                .append_pair("format", "json");
            let val = send_json(client.get(url), "Wikipedia").await?;
            let text = val.pointer("/query/pages").and_then(|v| v.as_object()).and_then(|m| m.values().next())
                .and_then(|p| p.get("extract")).and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!({ "title": str_arg(args, "title")?, "extract": truncate_chars(text, 7000) }))
        }.await,
        "wikidata_search" => async {
            let lang = sanitize_lang(str_arg_opt(args, "lang"));
            let limit = int_arg(args, "limit", 8, 1, 20);
            let mut url = Url::parse("https://www.wikidata.org/w/api.php")?;
            url.query_pairs_mut()
                .append_pair("action", "wbsearchentities").append_pair("search", str_arg(args, "query")?)
                .append_pair("language", &lang).append_pair("limit", &limit.to_string()).append_pair("format", "json");
            let val = send_json(client.get(url), "Wikidata").await?;
            Ok(json!({ "results": val.get("search") }))
        }.await,
        "wikidata_get_entity" => async {
            let lang = sanitize_lang(str_arg_opt(args, "lang"));
            let id = str_arg(args, "id")?.to_ascii_uppercase();
            let mut url = Url::parse("https://www.wikidata.org/w/api.php")?;
            url.query_pairs_mut()
                .append_pair("action", "wbgetentities").append_pair("ids", &id)
                .append_pair("props", "labels|descriptions|aliases|sitelinks").append_pair("languages", &lang).append_pair("format", "json");
            send_json(client.get(url), "Wikidata").await
        }.await,
        "arxiv_search" => async {
            let max = int_arg(args, "max_results", 8, 1, 20);
            let mut url = Url::parse("https://export.arxiv.org/api/query")?;
            url.query_pairs_mut().append_pair("search_query", &format!("all:{}", str_arg(args, "query")?)).append_pair("max_results", &max.to_string());
            let xml = send_text(client.get(url), "arXiv").await?;
            Ok(json!({ "papers": parse_arxiv_entries(&xml) }))
        }.await,
        "arxiv_get_paper" => async {
            let mut url = Url::parse("https://export.arxiv.org/api/query")?;
            url.query_pairs_mut().append_pair("id_list", str_arg(args, "id")?);
            let xml = send_text(client.get(url), "arXiv").await?;
            Ok(json!({ "papers": parse_arxiv_entries(&xml) }))
        }.await,
        "pubmed_search" => async {
            let retmax = int_arg(args, "retmax", 8, 1, 20);
            let mut s_url = Url::parse("https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi")?;
            s_url.query_pairs_mut()
                .append_pair("db", "pubmed").append_pair("term", str_arg(args, "query")?)
                .append_pair("retmax", &retmax.to_string()).append_pair("retmode", "json");
            let s_val = send_json(client.get(s_url), "PubMed").await?;
            let ids: Vec<&str> = s_val.pointer("/esearchresult/idlist").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str()).collect();
            if ids.is_empty() { return Ok(json!({ "results": [] })); }
            let mut sum_url = Url::parse("https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi")?;
            sum_url.query_pairs_mut().append_pair("db", "pubmed").append_pair("id", &ids.join(",")).append_pair("retmode", "json");
            let sum_val = send_json(client.get(sum_url), "PubMed").await?;
            let results: Vec<Value> = ids.iter().filter_map(|id| {
                let item = sum_val.pointer(&format!("/result/{id}"))?;
                Some(json!({
                    "pmid": id, "title": item.get("title"), "pubdate": item.get("pubdate"),
                    "source": item.get("source"), "authors": item.get("authors"),
                    "url": format!("https://pubmed.ncbi.nlm.nih.gov/{id}/"),
                }))
            }).collect();
            Ok(json!({ "results": results }))
        }.await,
        "pubmed_fetch_abstract" => async {
            let mut url = Url::parse("https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi")?;
            url.query_pairs_mut().append_pair("db", "pubmed").append_pair("id", str_arg(args, "pmid")?).append_pair("retmode", "xml");
            let xml = send_text(client.get(url), "PubMed").await?;
            let title = extract_xml_tag(&xml, "ArticleTitle");
            let abs = extract_xml_tag(&xml, "AbstractText");
            Ok(json!({ "pmid": str_arg(args, "pmid")?, "title": title, "abstract": abs.unwrap_or_default() }))
        }.await,
        "openalex_search_works" => async {
            let per = int_arg(args, "per_page", 8, 1, 20);
            let mut url = Url::parse("https://api.openalex.org/works")?;
            url.query_pairs_mut().append_pair("search", str_arg(args, "query")?).append_pair("per-page", &per.to_string());
            let val = send_json(client.get(url), "OpenAlex").await?;
            let items: Vec<Value> = val.get("results").and_then(|v| v.as_array()).into_iter().flatten().map(|w| json!({
                "id": w.get("id"), "title": w.get("title"), "year": w.get("publication_year"),
                "doi": w.get("doi"), "cited_by_count": w.get("cited_by_count"),
                "open_access_url": w.pointer("/open_access/oa_url"),
            })).collect();
            Ok(json!({ "works": items }))
        }.await,
        "openalex_search_authors" => async {
            let per = int_arg(args, "per_page", 8, 1, 20);
            let mut url = Url::parse("https://api.openalex.org/authors")?;
            url.query_pairs_mut().append_pair("search", str_arg(args, "query")?).append_pair("per-page", &per.to_string());
            let val = send_json(client.get(url), "OpenAlex").await?;
            let items: Vec<Value> = val.get("results").and_then(|v| v.as_array()).into_iter().flatten().map(|a| json!({
                "id": a.get("id"), "display_name": a.get("display_name"), "works_count": a.get("works_count"),
                "cited_by_count": a.get("cited_by_count"), "orcid": a.get("orcid"),
            })).collect();
            Ok(json!({ "authors": items }))
        }.await,
        "crossref_search" => async {
            let rows = int_arg(args, "rows", 8, 1, 20);
            let mut url = Url::parse("https://api.crossref.org/works")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?).append_pair("rows", &rows.to_string());
            let val = send_json(client.get(url), "Crossref").await?;
            let items: Vec<Value> = val.pointer("/message/items").and_then(|v| v.as_array()).into_iter().flatten().map(|w| json!({
                "doi": w.get("DOI"), "title": w.get("title"), "url": w.get("URL"),
                "publisher": w.get("publisher"), "published": w.get("published"),
            })).collect();
            Ok(json!({ "works": items }))
        }.await,
        "crossref_lookup_doi" => async {
            let doi = encode_path_segment(str_arg(args, "doi")?);
            let val = send_json(client.get(format!("https://api.crossref.org/works/{doi}")), "Crossref").await?;
            Ok(val.get("message").cloned().unwrap_or(val))
        }.await,
        "openlib_search_books" => async {
            let limit = int_arg(args, "limit", 8, 1, 20);
            let mut url = Url::parse("https://openlibrary.org/search.json")?;
            url.query_pairs_mut().append_pair("q", str_arg(args, "query")?).append_pair("limit", &limit.to_string());
            let val = send_json(client.get(url), "Open Library").await?;
            let docs: Vec<Value> = val.get("docs").and_then(|v| v.as_array()).into_iter().flatten().map(|b| json!({
                "title": b.get("title"), "author_name": b.get("author_name"),
                "first_publish_year": b.get("first_publish_year"), "key": b.get("key"),
                "edition_count": b.get("edition_count"),
            })).collect();
            Ok(json!({ "books": docs }))
        }.await,
        "openlib_lookup_isbn" => async {
            let isbn = encode_path_segment(str_arg(args, "isbn")?);
            send_json(client.get(format!("https://openlibrary.org/isbn/{isbn}.json")), "Open Library").await
        }.await,
        "hn_stories" => async {
            let feed = str_arg_opt(args, "feed").unwrap_or("top");
            let ep = match feed { "new" => "newstories", "best" => "beststories", "ask" => "askstories", "show" => "showstories", _ => "topstories" };
            let limit = int_arg(args, "limit", 10, 1, 20) as usize;
            let ids = send_json(client.get(format!("https://hacker-news.firebaseio.com/v0/{ep}.json")), "Hacker News").await?;
            let mut stories = Vec::new();
            for id in ids.as_array().into_iter().flatten().filter_map(|v| v.as_i64()).take(limit) {
                if let Ok(item) = send_json(client.get(format!("https://hacker-news.firebaseio.com/v0/item/{id}.json")), "Hacker News").await {
                    stories.push(json!({
                        "id": item.get("id"), "title": item.get("title"), "url": item.get("url"),
                        "score": item.get("score"), "by": item.get("by"), "descendants": item.get("descendants"),
                    }));
                }
            }
            Ok(json!({ "feed": feed, "stories": stories }))
        }.await,
        "hn_search" => async {
            let hits = int_arg(args, "hits_per_page", 10, 1, 25);
            let mut url = Url::parse("https://hn.algolia.com/api/v1/search")?;
            url.query_pairs_mut().append_pair("query", str_arg(args, "query")?).append_pair("hitsPerPage", &hits.to_string());
            let val = send_json(client.get(url), "HN Algolia").await?;
            let items: Vec<Value> = val.get("hits").and_then(|v| v.as_array()).into_iter().flatten().map(|h| json!({
                "id": h.get("objectID"), "title": h.get("title"), "url": h.get("url"),
                "points": h.get("points"), "author": h.get("author"), "num_comments": h.get("num_comments"),
            })).collect();
            Ok(json!({ "hits": items }))
        }.await,
        "hn_get_item" => async {
            let id = args.get("id").and_then(|v| v.as_i64()).ok_or_else(|| anyhow::anyhow!("id required"))?;
            send_json(client.get(format!("https://hn.algolia.com/api/v1/items/{id}")), "HN Algolia").await
        }.await,
        "lobsters_stories" => async {
            let limit = int_arg(args, "limit", 15, 1, 25) as usize;
            let url = if let Some(tag) = str_arg_opt(args, "tag").filter(|s| !s.trim().is_empty()) {
                format!("https://lobste.rs/t/{}.json", encode_path_segment(tag))
            } else if str_arg_opt(args, "feed") == Some("newest") {
                "https://lobste.rs/newest.json".to_string()
            } else {
                "https://lobste.rs/hottest.json".to_string()
            };
            let val = send_json(client.get(&url), "Lobsters").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().take(limit).map(|s| json!({
                "title": s.get("title"), "url": s.get("url"), "score": s.get("score"),
                "comment_count": s.get("comment_count"), "tags": s.get("tags"), "comments_url": s.get("comments_url"),
            })).collect();
            Ok(json!({ "stories": items }))
        }.await,
        "dictionary_define" => async {
            let word = encode_path_segment(str_arg(args, "word")?);
            send_json(client.get(format!("https://api.dictionaryapi.dev/api/v2/entries/en/{word}")), "Dictionary API").await
        }.await,
        "countries_search" => async {
            let q = str_arg(args, "query")?;
            let encoded = encode_path_segment(q);
            let url = if q.len() == 2 || q.len() == 3 {
                format!("https://restcountries.com/v3.1/alpha/{encoded}")
            } else {
                format!("https://restcountries.com/v3.1/name/{encoded}")
            };
            let val = send_json(client.get(&url), "REST Countries").await?;
            let items: Vec<Value> = val.as_array().into_iter().flatten().take(5).map(|c| json!({
                "name": c.pointer("/name/common"), "official": c.pointer("/name/official"),
                "capital": c.get("capital"), "region": c.get("region"), "subregion": c.get("subregion"),
                "population": c.get("population"), "currencies": c.get("currencies"),
                "languages": c.get("languages"), "timezones": c.get("timezones"),
            })).collect();
            Ok(json!({ "countries": items }))
        }.await,
        "rss_fetch_feed" => async {
            let url = validate_public_fetch_url(str_arg(args, "url")?)?;
            let limit = int_arg(args, "limit", 15, 1, 30) as usize;
            let xml = send_text(public_client().get(url), "RSS feed").await?;
            let mut items = Vec::new();
            let rss_items = split_xml_blocks(&xml, "item");
            if !rss_items.is_empty() {
                for block in rss_items.into_iter().take(limit) {
                    items.push(json!({
                        "title": extract_xml_tag(block, "title"),
                        "link": extract_xml_tag(block, "link"),
                        "pubDate": extract_xml_tag(block, "pubDate"),
                        "description": extract_xml_tag(block, "description").map(|d| truncate_chars(&strip_html_tags(&d), 400)),
                    }));
                }
            } else {
                for block in split_xml_blocks(&xml, "entry").into_iter().take(limit) {
                    let link = extract_xml_attr(block, "link", "href").or_else(|| extract_xml_tag(block, "link"));
                    let summary = extract_xml_tag(block, "summary").or_else(|| extract_xml_tag(block, "content"));
                    items.push(json!({
                        "title": extract_xml_tag(block, "title"),
                        "link": link,
                        "updated": extract_xml_tag(block, "updated"),
                        "summary": summary.map(|d| truncate_chars(&strip_html_tags(&d), 400)),
                    }));
                }
            }
            Ok(json!({ "items": items }))
        }.await,
        "web_fetch_text" => async {
            let url = validate_public_fetch_url(str_arg(args, "url")?)?;
            let body = send_text(public_client().get(url.clone()), "Web Fetch").await?;
            let title = extract_xml_tag(&body, "title");
            let text = truncate_chars(&strip_html_tags(&body), 8000);
            Ok(json!({ "url": url.to_string(), "title": title, "text": text }))
        }.await,
        "wayback_lookup" => async {
            let mut url = Url::parse("https://archive.org/wayback/available")?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("url", str_arg(args, "url")?);
                if let Some(ts) = str_arg_opt(args, "timestamp").filter(|s| !s.trim().is_empty()) { q.append_pair("timestamp", ts); }
            }
            send_json(client.get(url), "Wayback Machine").await
        }.await,
        _ => return None,
    };
    Some(res)
}

fn parse_arxiv_entries(xml: &str) -> Vec<Value> {
    split_xml_blocks(xml, "entry")
        .into_iter()
        .map(|block| {
            let authors: Vec<String> = split_xml_blocks(block, "author")
                .into_iter()
                .filter_map(|a| extract_xml_tag(a, "name"))
                .collect();
            json!({
                "id": extract_xml_tag(block, "id"),
                "title": extract_xml_tag(block, "title").map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")),
                "published": extract_xml_tag(block, "published"),
                "authors": authors,
                "summary": extract_xml_tag(block, "summary").map(|s| truncate_chars(&s.split_whitespace().collect::<Vec<_>>().join(" "), 600)),
            })
        })
        .collect()
}
