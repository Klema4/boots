use super::*;
use std::collections::HashSet;

fn find(tool: &str) -> (&'static Connector, &'static Tool) {
    CONNECTORS
        .iter()
        .find_map(|c| c.tools.iter().find(|t| t.name == tool).map(|t| (c, t)))
        .unwrap_or_else(|| panic!("no tool {tool}"))
}

fn url(tool: &str, args: Value) -> anyhow::Result<String> {
    let (connector, tool) = find(tool);
    Ok(prepare(connector, tool, &Default::default(), &args)?.url.to_string())
}

#[test]
fn embedded_catalog_is_complete_and_consistent() {
    assert!(CONNECTORS.len() >= 110, "got {}", CONNECTORS.len());
    let ids: HashSet<_> = CONNECTORS.iter().map(|c| &c.id).collect();
    assert_eq!(ids.len(), CONNECTORS.len());
    for c in CONNECTORS.iter() {
        let entry = c.entry();
        assert!(!c.tools.is_empty(), "{}", c.id);
        assert!(entry.description.ends_with('.') && entry.setup_hint.ends_with('.'), "{}", c.id);
        assert_eq!(entry.accent_hex.len(), 7, "{}", c.id);
        assert_eq!(entry.requires_username, entry.username_label.is_some(), "{}", c.id);
        assert_eq!(entry.requires_secondary_secret, entry.secondary_secret_label.is_some(), "{}", c.id);
        assert_eq!(c.base_url == BaseUrl::Fixed, entry.base_url_placeholder.is_none(), "{}", c.id);
        if let Some(base) = &c.base {
            assert!(base.starts_with("https://"), "{}", c.id);
        }
        for t in &c.tools {
            assert!(t.name.len() <= 64 && t.description.ends_with('.'), "{}", t.name);
            assert!(!t.use_second || c.second == Some(Second::Tool), "{}", t.name);
            // A token must never be sent to a host other than the connector's own.
            if t.path.starts_with("https://") {
                let host = |s: &str| Url::parse(s).unwrap().host_str().unwrap().to_owned();
                assert_eq!(host(&t.path), host(c.base.as_ref().unwrap()), "{}", t.name);
            }
            assert!(
                t.params.iter().all(|p| t.schema()["properties"][&p.name].is_object()),
                "{}",
                t.name
            );
        }
    }
}

#[test]
fn arguments_become_encoded_urls_and_cannot_leave_the_endpoint() {
    assert_eq!(
        url("osm_search_places", json!({"query":"Karlův most", "limit":"99"})).unwrap(),
        "https://nominatim.openstreetmap.org/search?addressdetails=1&format=jsonv2&q=Karl%C5%AFv+most&limit=20"
    );
    assert_eq!(
        url("go_module_latest", json!({"module":"github.com/BurntSushi/toml"})).unwrap(),
        "https://proxy.golang.org/github.com/%21burnt%21sushi/toml/@latest"
    );
    assert_eq!(
        url("front_search", json!({"query":"from:a b/c?x"})).unwrap(),
        "https://api2.frontapp.com/conversations/search/from%3Aa%20b%2Fc%3Fx?limit=15"
    );
    for evil in ["..", ".", " ", "a\nb"] {
        assert!(url("rdap_domain", json!({"domain":evil})).is_err(), "{evil:?}");
    }
    assert!(url("circleci_pipelines", json!({"project":"gh/../../me"})).is_err());
    assert!(url("rdap_domain", json!({})).is_err());
    assert!(url("dns_resolve", json!({"name":"example.com","type":"ANY"})).is_err());
}

#[test]
fn writes_build_nested_bodies() {
    let body = |tool: &str, args: Value| {
        let (c, t) = find(tool);
        Value::Object(prepare(c, t, &Default::default(), &args).unwrap().body)
    };
    assert_eq!(
        body("line_push", json!({"to":"U1","text":"Ahoj"})),
        json!({"to":"U1","messages":[{"type":"text","text":"Ahoj"}]})
    );
    let toggl = body("toggl_start_timer", json!({"workspace_id":7,"description":"Boots"}));
    assert_eq!(toggl["workspace_id"], 7);
    assert_eq!(toggl["duration"], -1);
    assert!(chrono::DateTime::parse_from_rfc3339(toggl["start"].as_str().unwrap()).is_ok());
}

#[test]
fn searches_are_reads_and_side_effects_are_writes() {
    for (tool, write) in [
        ("ares_search_companies", false),
        ("deepl_translate", false),
        ("coolify_deploy", true),
        ("heroku_restart", true),
        ("vikunja_complete_task", true),
    ] {
        assert_eq!(find(tool).1.is_write, write, "{tool}");
    }
}

#[test]
fn results_are_projected_but_errors_stay_visible() {
    let (_, tool) = find("cnb_daily_rates");
    let row = json!({"currencyCode":"EUR","amount":1,"rate":25.1,"order":5});
    assert_eq!(
        tool.shape(json!({"rates":[row]})),
        json!([{"currencyCode":"EUR","amount":1,"rate":25.1}])
    );
    let error = json!({"errorCode":"BAD_DATE"});
    assert_eq!(tool.shape(error.clone()), error);
}

#[test]
fn credentials_go_where_the_service_expects_them() {
    let secrets = ConnectorSecrets {
        access_token: Some("tok".into()),
        secondary_secret: Some("two".into()),
        ..Default::default()
    };
    let config = ConnectorConfig {
        base_url: Some("http://10.0.0.2:81/".into()),
        username: Some("admin".into()),
        ..Default::default()
    };
    let request = |id: &str, second: bool| {
        let c = BY_ID[id];
        let url = c.base(&config).unwrap();
        authorize(&Client::new(), c, &secrets, &config, second, |h| h.get(url))
            .unwrap()
            .build()
            .unwrap()
    };
    let header = |r: &reqwest::Request, name: &str| r.headers()[name].to_str().unwrap().to_owned();
    assert_eq!(header(&request("hetzner", false), "authorization"), "Bearer tok");
    assert_eq!(header(&request("readwise", false), "authorization"), "Token tok");
    assert_eq!(header(&request("discogs", false), "authorization"), "Discogs token=tok");
    assert_eq!(header(&request("harvest", false), "harvest-account-id"), "two");
    assert_eq!(header(&request("adguard_home", false), "authorization"), "Basic YWRtaW46dG9r");
    assert_eq!(header(&request("gotify", true), "x-gotify-key"), "two");
    assert_eq!(request("omdb", false).url().query(), Some("apikey=tok"));
    // A fixed service ignores a custom URL, so the token cannot be redirected by configuration.
    assert_eq!(request("hetzner", false).url().host_str(), Some("api.hetzner.cloud"));
    assert_eq!(request("gotify", false).url().as_str(), "http://10.0.0.2:81/");
}

/// Calls the real services. Run with `cargo test -p boots-server live_ -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs internet access"]
async fn live_keyless_connectors_answer() {
    let cases = [
        ("ares_get_company", json!({"ico":"27082440"})),
        ("ares_search_companies", json!({"name":"Alza"})),
        ("cnb_daily_rates", json!({})),
        ("osm_search_places", json!({"query":"Karlův most, Praha"})),
        ("osm_reverse_geocode", json!({"lat":50.0865,"lon":14.4114})),
        ("osrm_driving_route", json!({"from_lat":50.08,"from_lon":14.43,"to_lat":49.19,"to_lon":16.6})),
        ("holidays_list", json!({"year":"2026","country":"CZ"})),
        ("holidays_next", json!({"country":"CZ"})),
        ("worldbank_indicator", json!({"country":"CZ","indicator":"SP.POP.TOTL"})),
        ("europepmc_search", json!({"query":"malaria vaccine","limit":2})),
        ("clinicaltrials_search", json!({"query":"asthma","limit":2})),
        ("clinicaltrials_get", json!({"nct_id":"NCT04280705"})),
        ("openfda_drug_label", json!({"query":"openfda.generic_name:ibuprofen","limit":1})),
        ("openfda_food_recalls", json!({"query":"product_description:peanut"})),
        ("gutenberg_search", json!({"query":"Shakespeare"})),
        ("archive_search", json!({"query":"mediatype:audio AND jazz"})),
        ("archive_get_item", json!({"identifier":"gd77-05-08.sbd.hicks.4982.sbeok.shnf"})),
        ("met_search", json!({"query":"sunflowers"})),
        ("met_get_object", json!({"object_id":"436535"})),
        ("artic_search", json!({"query":"monet"})),
        ("datamuse_words", json!({"means_like":"happy"})),
        ("inaturalist_species", json!({"query":"Lynx lynx"})),
        ("inaturalist_observations", json!({"taxon":"Lynx lynx","limit":2})),
        ("nasa_picture_of_the_day", json!({})),
        ("nasa_near_earth_objects", json!({"start_date":"2026-12-24","end_date":"2026-12-25"})),
        ("launches_upcoming", json!({"limit":2})),
        ("recipes_search", json!({"query":"goulash"})),
        ("recipes_by_ingredient", json!({"ingredient":"chicken_breast"})),
        ("recipes_random", json!({})),
        ("rdap_domain", json!({"domain":"github.com"})),
        ("dns_resolve", json!({"name":"github.com","type":"MX"})),
        ("homebrew_formula", json!({"name":"ripgrep"})),
        ("homebrew_cask", json!({"token":"firefox"})),
        ("go_module_latest", json!({"module":"github.com/BurntSushi/toml"})),
        ("go_module_versions", json!({"module":"github.com/gin-gonic/gin"})),
        ("pubdev_search", json!({"query":"http"})),
        ("pubdev_package", json!({"package":"http"})),
        ("hex_search", json!({"query":"phoenix"})),
        ("cdnjs_search", json!({"query":"react"})),
        ("endoflife_product", json!({"product":"nodejs"})),
        ("mdn_search", json!({"query":"flexbox"})),
        ("nvd_get_cve", json!({"cve_id":"CVE-2021-44228"})),
        ("nvd_search_cves", json!({"query":"openssl","limit":1})),
        ("devto_articles", json!({"tag":"rust"})),
        ("tvmaze_search", json!({"query":"Severance"})),
        ("tvmaze_episodes", json!({"show_id":"44933"})),
        ("tvmaze_next_episode", json!({"show_id":"44933"})),
        ("anime_search", json!({"query":"Frieren"})),
        ("manga_search", json!({"query":"Berserk"})),
        ("musicbrainz_artists", json!({"query":"Radiohead"})),
        ("musicbrainz_albums", json!({"query":"artist:Radiohead AND primarytype:album"})),
        ("itunes_search", json!({"query":"Lex Fridman","type":"podcast"})),
        ("deezer_search", json!({"query":"Karel Gott"})),
        ("deezer_chart", json!({})),
        ("lichess_player", json!({"username":"DrNykterstein"})),
        ("lichess_daily_puzzle", json!({})),
        ("pokemon_get", json!({"name":"pikachu"})),
        ("kraken_ticker", json!({"pair":"XBTEUR"})),
    ];
    let client = crate::connectors::http::http_client();
    let runs = cases.map(|(name, args)| {
        let client = client.clone();
        async move {
            let (c, t) = find(name);
            let result = call(&client, c, t, &Default::default(), &Default::default(), &args).await;
            let problem = match result {
                Ok(v) if v.as_array().is_some_and(Vec::is_empty) || v.is_null() => Some("empty".into()),
                Ok(v) => {
                    println!("OK   {name}: {:.150}", v.to_string());
                    None
                }
                Err(e) => Some(format!("{e:#}")),
            };
            problem.map(|p| format!("{name}: {p}"))
        }
    });
    let failed: Vec<_> = futures::future::join_all(runs).await.into_iter().flatten().collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

/// A rejected fake key proves that the endpoint exists and really checks credentials.
#[tokio::test]
#[ignore = "needs internet access"]
async fn live_keyed_connectors_reject_a_fake_key() {
    let secrets = ConnectorSecrets {
        access_token: Some("boots-invalid-key".into()),
        secondary_secret: Some("1".into()),
        ..Default::default()
    };
    let client = crate::connectors::http::http_client();
    let runs = CONNECTORS
        .iter()
        .filter(|c| c.auth.required() && c.base.is_some() && c.verify.is_some())
        .map(|c| {
            let (client, secrets) = (client.clone(), secrets.clone());
            async move {
                let message = match check(&client, c, &secrets, &Default::default()).await {
                    Ok(o) => format!("accepted as {}", o.account_label),
                    Err(e) => format!("{e:#}"),
                };
                let rejected = ["HTTP 401", "HTTP 403", "HTTP 400"].iter().any(|s| message.contains(s));
                println!("{} {}: {message:.170}", if rejected { "OK  " } else { "FAIL" }, c.id);
                (!rejected).then(|| c.id.clone())
            }
        });
    let failed: Vec<_> = futures::future::join_all(runs).await.into_iter().flatten().collect();
    assert!(failed.is_empty(), "{failed:?}");
}
