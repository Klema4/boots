use std::time::Duration;

use boots_client::{
    ConnectorCatalogEntry, ConnectorView, CreateConnectorRequest, McpPresetEntry,
    StartOAuthRequest, UpdateConnectorRequest,
};
use gpui::{
    Animation, AnimationExt, ClipboardItem, Context, Focusable, FontWeight, Hsla, IntoElement, ParentElement, Styled,
    Window, div, prelude::*, px,
};

use crate::app::{BootsApp, Overlay};
use crate::icons;
use crate::line_input;
use crate::runtime;
use crate::theme;
use crate::widgets::{
    compact_button, danger_button, modal_close, panel, rail_card, settings_group_title, tab_pill,
    toggle_switch,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ConnectorCategory {
    #[default]
    All,
    Public,
    McpDirectory,
    Knowledge,
    Developer,
    Productivity,
    Email,
    Communication,
    CloudInfra,
    AiSearch,
    FinanceData,
    SocialMedia,
    Business,
    HomeSelfHosted,
    Travel,
    Automation,
    Design,
    Custom,
}

impl ConnectorCategory {
    pub(crate) const ALL: [ConnectorCategory; 18] = [
        ConnectorCategory::All,
        ConnectorCategory::Public,
        ConnectorCategory::McpDirectory,
        ConnectorCategory::Knowledge,
        ConnectorCategory::Developer,
        ConnectorCategory::Productivity,
        ConnectorCategory::Email,
        ConnectorCategory::Communication,
        ConnectorCategory::CloudInfra,
        ConnectorCategory::AiSearch,
        ConnectorCategory::FinanceData,
        ConnectorCategory::SocialMedia,
        ConnectorCategory::Business,
        ConnectorCategory::HomeSelfHosted,
        ConnectorCategory::Travel,
        ConnectorCategory::Automation,
        ConnectorCategory::Design,
        ConnectorCategory::Custom,
    ];

    const SECTIONS: [ConnectorCategory; 15] = [
        ConnectorCategory::Knowledge,
        ConnectorCategory::Developer,
        ConnectorCategory::Productivity,
        ConnectorCategory::Email,
        ConnectorCategory::Communication,
        ConnectorCategory::CloudInfra,
        ConnectorCategory::AiSearch,
        ConnectorCategory::FinanceData,
        ConnectorCategory::SocialMedia,
        ConnectorCategory::Business,
        ConnectorCategory::HomeSelfHosted,
        ConnectorCategory::Travel,
        ConnectorCategory::Automation,
        ConnectorCategory::Design,
        ConnectorCategory::Custom,
    ];

    fn section_for_label(label: &str) -> ConnectorCategory {
        Self::SECTIONS
            .into_iter()
            .find(|cat| cat.label().eq_ignore_ascii_case(label))
            .unwrap_or(ConnectorCategory::Custom)
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            ConnectorCategory::All => "conn-cat-all",
            ConnectorCategory::Public => "conn-cat-public",
            ConnectorCategory::McpDirectory => "conn-cat-mcp-dir",
            ConnectorCategory::Knowledge => "conn-cat-knowledge",
            ConnectorCategory::Developer => "conn-cat-dev",
            ConnectorCategory::Productivity => "conn-cat-prod",
            ConnectorCategory::Email => "conn-cat-email",
            ConnectorCategory::Communication => "conn-cat-comm",
            ConnectorCategory::CloudInfra => "conn-cat-cloud",
            ConnectorCategory::AiSearch => "conn-cat-ai",
            ConnectorCategory::FinanceData => "conn-cat-finance",
            ConnectorCategory::SocialMedia => "conn-cat-social",
            ConnectorCategory::Business => "conn-cat-business",
            ConnectorCategory::HomeSelfHosted => "conn-cat-home",
            ConnectorCategory::Travel => "conn-cat-travel",
            ConnectorCategory::Automation => "conn-cat-automation",
            ConnectorCategory::Design => "conn-cat-design",
            ConnectorCategory::Custom => "conn-cat-custom",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            ConnectorCategory::All => "All",
            ConnectorCategory::Public => "No key",
            ConnectorCategory::McpDirectory => "MCP Directory",
            ConnectorCategory::Knowledge => "Knowledge",
            ConnectorCategory::Developer => "Developer",
            ConnectorCategory::Productivity => "Productivity",
            ConnectorCategory::Email => "Email",
            ConnectorCategory::Communication => "Communication",
            ConnectorCategory::CloudInfra => "Cloud & Infra",
            ConnectorCategory::AiSearch => "AI & Search",
            ConnectorCategory::FinanceData => "Finance & Data",
            ConnectorCategory::SocialMedia => "Social & Media",
            ConnectorCategory::Business => "Business & CRM",
            ConnectorCategory::HomeSelfHosted => "Home & Self-hosted",
            ConnectorCategory::Travel => "Travel",
            ConnectorCategory::Automation => "Automation",
            ConnectorCategory::Design => "Design",
            ConnectorCategory::Custom => "Custom",
        }
    }

    fn matches_entry(self, entry: &ConnectorCatalogEntry) -> bool {
        match self {
            ConnectorCategory::All => true,
            ConnectorCategory::Public => !entry.requires_token && entry.id != "mcp",
            ConnectorCategory::McpDirectory => false,
            other => entry.category.eq_ignore_ascii_case(other.label()),
        }
    }

    fn matches_preset(self, preset: &McpPresetEntry) -> bool {
        match self {
            ConnectorCategory::All | ConnectorCategory::McpDirectory => true,
            ConnectorCategory::Public => matches!(preset.auth_mode.as_str(), "none" | "optional_bearer"),
            other => preset.category.eq_ignore_ascii_case(other.label()),
        }
    }
}

fn group_by_category(
    catalog: &[ConnectorCatalogEntry],
    presets: &[McpPresetEntry],
) -> Vec<(ConnectorCategory, Vec<ConnectorCatalogEntry>, Vec<McpPresetEntry>)> {
    let mut groups: Vec<(ConnectorCategory, Vec<ConnectorCatalogEntry>, Vec<McpPresetEntry>)> =
        ConnectorCategory::SECTIONS
            .into_iter()
            .map(|cat| (cat, Vec::new(), Vec::new()))
            .collect();

    for entry in catalog {
        let target = ConnectorCategory::section_for_label(&entry.category);
        if let Some((_, entries, _)) = groups.iter_mut().find(|(cat, _, _)| *cat == target) {
            entries.push(entry.clone());
        }
    }
    for preset in presets {
        let target = ConnectorCategory::section_for_label(&preset.category);
        if let Some((_, _, group_presets)) = groups.iter_mut().find(|(cat, _, _)| *cat == target) {
            group_presets.push(preset.clone());
        }
    }

    groups
        .into_iter()
        .filter(|(_, entries, group_presets)| !entries.is_empty() || !group_presets.is_empty())
        .collect()
}

fn category_section_header(label: &'static str, count: usize, first: bool) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .pt(px(if first { 6. } else { 14. }))
        .pb(px(8.))
        .border_b_1()
        .border_color(theme::border_subtle())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_primary())
                .child(label),
        )
        .child(
            div()
                .flex_shrink_0()
                .px(px(7.))
                .py(px(1.))
                .rounded_full()
                .bg(theme::text_muted().opacity(0.14))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_secondary())
                .child(format!("{count}")),
        )
}

fn search_matches(query: &str, name: &str, desc: &str, category: &str, id: &str, tags: &[String]) -> bool {
    if query.is_empty() {
        return true;
    }
    name.to_ascii_lowercase().contains(query)
        || desc.to_ascii_lowercase().contains(query)
        || category.to_ascii_lowercase().contains(query)
        || id.to_ascii_lowercase().contains(query)
        || tags.iter().any(|t| t.to_ascii_lowercase().contains(query))
}

/// Boots registers itself with these servers, so the user only signs in.
fn signs_in(preset: &McpPresetEntry) -> bool {
    preset.auth_mode == "oauth"
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ConnectorAuthMode {
    #[default]
    Token,
    OAuth,
}

#[derive(Clone, Debug)]
pub(crate) struct ToolActivity {
    pub(crate) connector: String,
    pub(crate) tool: String,
    pub(crate) summary: String,
    pub(crate) done: bool,
    pub(crate) ok: bool,
}

fn provider_image(provider: &str) -> Option<std::sync::Arc<gpui::Image>> {
    use gpui::{Image, ImageFormat};
    use std::sync::{Arc, LazyLock};

    macro_rules! logo {
        ($name:literal) => {{
            static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Svg,
                    include_bytes!(concat!("../assets/", $name, ".svg")).to_vec(),
                ))
            });
            IMAGE.clone()
        }};
    }
    macro_rules! plogo {
        ($name:literal) => {{
            static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Svg,
                    include_bytes!(concat!("../assets/providers/", $name, ".svg")).to_vec(),
                ))
            });
            IMAGE.clone()
        }};
    }
    let image = match provider {
        // Original bundled marks (assets/)
        "gmail" => logo!("google-gmail"),
        "outlook" => logo!("outlook"),
        "github" | "mcp_github" | "mcp_gitmcp" => logo!("github-icon"),
        "google_calendar" => logo!("google-calendar"),
        "google_drive" => logo!("google-drive"),
        "notion" | "mcp_notion" => logo!("notion-icon"),
        "linear" | "mcp_linear" => logo!("linear-icon"),
        "slack" => logo!("slack-icon"),
        "mcp" => logo!("model-context-protocol-icon"),

        // Google suite
        "google_tasks" => plogo!("google_tasks"),
        "google_contacts" => plogo!("google_contacts"),
        "google_docs" => plogo!("google_docs"),
        "google_sheets" => plogo!("google_sheets"),
        "youtube" => plogo!("youtube"),

        // Microsoft suite
        "outlook_calendar" => plogo!("outlook_calendar"),
        "onedrive" => plogo!("onedrive"),
        "microsoft_todo" => plogo!("microsoft_todo"),
        "mcp_microsoft_learn" => plogo!("microsoft_learn"),

        // Code hosts
        "gitlab" | "mcp_gitlab" => plogo!("gitlab"),
        "gitea" => plogo!("gitea"),
        "bitbucket" => plogo!("bitbucket"),

        // Project management & design
        "jira" => plogo!("jira"),
        "confluence" => plogo!("confluence"),
        "mcp_atlassian" => plogo!("atlassian"),
        "asana" | "mcp_asana" => plogo!("asana"),
        "trello" => plogo!("trello"),
        "clickup" | "mcp_clickup" => plogo!("clickup"),
        "todoist" => plogo!("todoist"),
        "airtable" | "mcp_airtable" => plogo!("airtable"),
        "monday" | "mcp_monday" => plogo!("monday"),
        "shortcut" => plogo!("shortcut"),
        "coda" => plogo!("coda"),
        "mcp_figma" => plogo!("figma"),
        "mcp_canva" => plogo!("canva"),
        "mcp_miro" => plogo!("miro"),

        // Communication & email
        "discord" => plogo!("discord"),
        "telegram" => plogo!("telegram"),
        "mattermost" => plogo!("mattermost"),
        "zulip" => plogo!("zulip"),
        "ntfy" => plogo!("ntfy"),
        "pushover" => plogo!("pushover"),
        "resend" | "mcp_resend" => plogo!("resend"),
        "sendgrid" => plogo!("sendgrid"),
        "mailgun" => plogo!("mailgun"),
        "zendesk" => plogo!("zendesk"),
        "twilio" | "mcp_twilio_docs" => plogo!("twilio"),
        "mcp_intercom" => plogo!("intercom"),
        "mcp_zoom" => plogo!("zoom"),

        // Cloud, infra, DBs & observability
        "cloudflare" | "mcp_cloudflare" | "mcp_cloudflare_docs" => plogo!("cloudflare"),
        "mcp_aws_knowledge" => plogo!("aws"),
        "vercel" | "mcp_vercel" => plogo!("vercel"),
        "netlify" | "mcp_netlify" => plogo!("netlify"),
        "sentry" | "mcp_sentry" => plogo!("sentry"),
        "datadog" | "mcp_datadog" => plogo!("datadog"),
        "pagerduty" | "mcp_pagerduty" => plogo!("pagerduty"),
        "grafana" | "mcp_grafana" => plogo!("grafana"),
        "digitalocean" | "mcp_digitalocean" => plogo!("digitalocean"),
        "render" | "mcp_render" => plogo!("render"),
        "railway" | "mcp_railway" => plogo!("railway"),
        "supabase" => plogo!("supabase"),
        "neon" | "mcp_neon" => plogo!("neon"),
        "mcp_prisma" => plogo!("prisma"),
        "mcp_planetscale" => plogo!("planetscale"),
        "turso" | "mcp_turso" => plogo!("turso"),
        "mcp_upstash" => plogo!("upstash"),
        "posthog" | "mcp_posthog" => plogo!("posthog"),
        "launchdarkly" | "mcp_launchdarkly" => plogo!("launchdarkly"),
        "mcp_amplitude" => plogo!("amplitude"),
        "mcp_clerk" => plogo!("clerk"),
        "mcp_webflow" => plogo!("webflow"),
        "mcp_sanity" => plogo!("sanity"),
        "mcp_algolia" => plogo!("algolia"),
        "home_assistant" => plogo!("home_assistant"),
        "huggingface" | "mcp_huggingface" => plogo!("huggingface"),

        // Knowledge & public APIs
        "wikipedia" => plogo!("wikipedia"),
        "wikidata" => plogo!("wikidata"),
        "arxiv" => plogo!("arxiv"),
        "pubmed" => plogo!("pubmed"),
        "openalex" => plogo!("openalex"),
        "crossref" => plogo!("crossref"),
        "open_library" => plogo!("open_library"),
        "hackernews" => plogo!("hackernews"),
        "lobsters" => plogo!("lobsters"),
        "dictionary" => plogo!("dictionary"),
        "rest_countries" => plogo!("rest_countries"),
        "rss" => plogo!("rss"),
        "web_fetch" => plogo!("web_fetch"),
        "wayback" => plogo!("wayback"),
        "mcp_deepwiki" => plogo!("deepwiki"),
        "mcp_context7" => plogo!("context7"),
        "mcp_parallel" => plogo!("parallel"),

        // Dev package registries
        "npm" => plogo!("npm"),
        "pypi" => plogo!("pypi"),
        "crates_io" => plogo!("crates_io"),
        "rubygems" => plogo!("rubygems"),
        "packagist" => plogo!("packagist"),
        "nuget" => plogo!("nuget"),
        "maven_central" => plogo!("maven_central"),
        "dockerhub" => plogo!("dockerhub"),
        "osv" => plogo!("osv"),
        "stackexchange" => plogo!("stackexchange"),

        // Finance, commerce, data & AI search
        "open_meteo" => plogo!("open_meteo"),
        "frankfurter" => plogo!("frankfurter"),
        "coingecko" => plogo!("coingecko"),
        "coinbase" => plogo!("coinbase"),
        "usgs_earthquakes" => plogo!("usgs_earthquakes"),
        "open_food_facts" => plogo!("open_food_facts"),
        "stripe" | "mcp_stripe" => plogo!("stripe"),
        "mcp_paypal" => plogo!("paypal"),
        "hubspot" | "mcp_hubspot" => plogo!("hubspot"),
        "mcp_shopify_catalog" | "mcp_shopify_store" => plogo!("shopify"),
        "brave_search" => plogo!("brave_search"),
        "tavily" | "mcp_tavily" => plogo!("tavily"),
        "exa" | "mcp_exa" => plogo!("exa"),
        "firecrawl" | "mcp_firecrawl" => plogo!("firecrawl"),
        "serper" => plogo!("serper"),
        "jina_reader" | "mcp_jina" => plogo!("jina_reader"),
        "wolfram" => plogo!("wolfram"),

        // Social, media & storage
        "bluesky" => plogo!("bluesky"),
        "mastodon" => plogo!("mastodon"),
        "reddit" => plogo!("reddit"),
        "dropbox" => plogo!("dropbox"),
        "spotify" => plogo!("spotify"),
        "tmdb" => plogo!("tmdb"),

        _ => return None,
    };
    Some(image)
}

pub(crate) fn connector_logo(provider: &str, size: f32) -> gpui::AnyElement {
    use gpui::{ObjectFit, img};
    let Some(image) = provider_image(provider) else {
        return icons::icon(icons::IconName::Plug, size, theme::text_secondary())
            .into_any_element();
    };
    img(image)
        .size(px(size))
        .object_fit(ObjectFit::Contain)
        .flex_shrink_0()
        .into_any_element()
}

fn connector_card_badge(id: &str, name: &str, accent_hex: &str, size: f32) -> gpui::AnyElement {
    if provider_image(id).is_some() {
        return connector_logo(id, size);
    }
    let color = theme::parse_hex_color(accent_hex).unwrap_or_else(theme::accent_primary);
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    let label = if initials.is_empty() {
        id.chars().take(2).collect::<String>().to_ascii_uppercase()
    } else {
        initials
    };
    div()
        .flex_shrink_0()
        .size(px(size))
        .rounded(px((size * 0.28).round()))
        .bg(color.opacity(0.16))
        .border_1()
        .border_color(color.opacity(0.32))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px((size * 0.38).round()))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(label)
        .into_any_element()
}

fn catalog_placeholders() -> impl IntoElement {
    let bar = |width: f32, height| {
        div().w(gpui::relative(width)).h(px(height)).rounded_full().bg(theme::elevated())
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(bar(0.14, 12.))
        .child(
            div().grid().grid_cols(2).gap(px(12.))
                .children([0.38, 0.52, 0.32, 0.47, 0.55, 0.4].map(|width| {
                    div()
                        .flex()
                        .gap(px(14.))
                        .p(px(16.))
                        .rounded(theme::radius_card())
                        .bg(theme::surface_card())
                        .child(div().size(px(30.)).rounded(theme::radius_md()).bg(theme::elevated()))
                        .child(
                            div().flex_1().flex().flex_col().gap(px(9.)).pt(px(3.))
                                .child(bar(width, 12.))
                                .child(bar(0.93, 9.))
                                .child(bar(1. - width, 9.)),
                        )
                })),
        )
        .with_animation(
            "catalog-loading",
            Animation::new(Duration::from_millis(1500)).repeat().with_max_fps(24.),
            |grid, t| grid.opacity(0.8 + 0.2 * (std::f32::consts::TAU * t).cos()),
        )
}

fn status_pill(label: &'static str, fg: Hsla) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(fg.opacity(0.14))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label)
}

pub(crate) fn open_url_in_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg(url)
            .spawn()?;
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "cannot open browser on this platform",
        ))
    }
}

fn is_google_provider(provider: &str) -> bool {
    matches!(
        provider,
        "gmail"
            | "google_calendar"
            | "google_drive"
            | "google_tasks"
            | "google_contacts"
            | "google_docs"
            | "google_sheets"
            | "youtube"
    )
}

impl BootsApp {
    pub(crate) fn active_connectors_count(&self) -> usize {
        self.connectors
            .iter()
            .filter(|c| c.enabled && c.enabled_for_bot && c.status == "connected")
            .count()
    }

    pub(crate) fn fetch_connectors(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = self.selected_bot_id.clone();
        self.connector_error = None;
        // Replacing the task cancels delivery of results for the previous bot.
        self.connector_fetch = Some(cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                Ok(futures::join!(
                    client.list_connector_catalog(),
                    client.list_connectors(bot_id.as_deref())
                ))
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                app.connector_fetch = None;
                app.connector_error = match result {
                    Ok((catalog, list)) => {
                        let mut error = None;
                        match catalog {
                            Ok(cat) => {
                                app.connector_catalog = cat.providers;
                                app.connector_mcp_presets = cat.mcp_presets;
                                app.oauth_redirect_uri = cat.oauth_redirect_uri;
                                app.google_oauth_status = cat.google_oauth;
                            }
                            Err(e) => error = Some(format!("Could not load app catalog: {e}")),
                        }
                        match list {
                            Ok(list) => {
                                app.connectors = list;
                                app.discord = None;
                                if app.connectors.iter().any(|c| c.provider == "discord") {
                                    app.fetch_discord(cx);
                                }
                            }
                            Err(e) => error = Some(format!("Could not load connectors: {e}")),
                        }
                        error
                    }
                    Err(e) => Some(format!("Could not load connectors: {e}")),
                };
                cx.notify();
            });
        }));
    }

    pub(crate) fn open_connectors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_modal();
        self.close_connector_form(cx);
        self.connector_confirm_delete_id = None;
        self.overlay = Overlay::Connectors;
        self.connector_drag = None;
        self.connector_scroll = Default::default();
        self.connected_tab = false;
        self.expanded_connector_id = None;
        self.connector_category = ConnectorCategory::All;
        self.conn_search_field.update(cx, |f, cx| f.clear(cx));
        window.focus(&self.conn_search_field.read(cx).focus_handle(cx), cx);
        self.fetch_connectors(cx);
        cx.notify();
    }

    pub(crate) fn manage_connectors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_connectors(window, cx);
        self.connected_tab = !self.connectors.is_empty();
    }

    pub(crate) fn open_mcp_preset_form(
        &mut self,
        preset: McpPresetEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.connector_form_provider = Some("mcp".into());
        self.connector_form_preset = Some(preset.clone());
        self.connector_form_editing_id = None;
        self.connector_form_error = None;
        self.connector_form_saving = false;
        self.connector_oauth_waiting = false;
        self.connector_oauth_manual = false;
        self.connector_confirm_delete_id = None;
        self.connector_override_google_oauth = false;
        self.connector_form_allow_write = false;
        self.connector_auth_mode = ConnectorAuthMode::Token;

        self.conn_label_field.update(cx, |f, cx| {
            f.set_content(preset.name.clone(), cx);
        });
        self.conn_mcp_url_field.update(cx, |f, cx| {
            f.set_content(preset.url.clone(), cx);
        });
        self.conn_token_field.update(cx, |f, cx| {
            f.clear(cx);
            f.set_placeholder(preset.token_placeholder.clone(), cx);
        });
        self.conn_base_url_field.update(cx, |f, cx| f.clear(cx));
        self.conn_username_field.update(cx, |f, cx| f.clear(cx));
        self.conn_secondary_secret_field
            .update(cx, |f, cx| f.clear(cx));
        self.conn_client_id_field.update(cx, |f, cx| f.clear(cx));
        self.conn_client_secret_field
            .update(cx, |f, cx| f.clear(cx));
        self.conn_tenant_field.update(cx, |f, cx| f.clear(cx));

        let focus_target = if preset.url_template {
            self.conn_mcp_url_field.read(cx).focus_handle(cx)
        } else if matches!(preset.auth_mode.as_str(), "bearer" | "bearer_or_oauth") {
            self.conn_token_field.read(cx).focus_handle(cx)
        } else {
            self.settings_focus.clone()
        };
        window.focus(&focus_target, cx);
        cx.notify();
    }

    pub(crate) fn open_connector_form(
        &mut self,
        provider_id: String,
        editing: Option<ConnectorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = self
            .connector_catalog
            .iter()
            .find(|e| e.id == provider_id)
            .cloned();

        self.connector_form_provider = Some(provider_id.clone());
        self.connector_form_preset = None;
        self.connector_form_editing_id = editing.as_ref().map(|c| c.id.clone());
        self.connector_form_error = None;
        self.connector_form_saving = false;
        self.connector_oauth_waiting = false;
        self.connector_oauth_manual = false;
        self.connector_confirm_delete_id = None;
        self.connector_override_google_oauth = false;
        self.connector_form_allow_write = editing.as_ref().is_some_and(|c| c.allow_write);

        let default_mode = match entry
            .as_ref()
            .and_then(|e| e.auth_methods.first())
            .map(String::as_str)
        {
            Some("oauth") => ConnectorAuthMode::OAuth,
            _ => ConnectorAuthMode::Token,
        };
        self.connector_auth_mode = default_mode;

        let placeholder = entry
            .as_ref()
            .map(|e| e.token_placeholder.clone())
            .unwrap_or_else(|| "Paste token…".into());
        self.conn_token_field.update(cx, |f, cx| {
            f.clear(cx);
            f.set_placeholder(placeholder, cx);
        });
        self.conn_label_field.update(cx, |f, cx| {
            if let Some(ref c) = editing {
                f.set_content(c.label.clone(), cx);
            } else {
                f.clear(cx);
            }
        });
        self.conn_mcp_url_field.update(cx, |f, cx| {
            if let Some(url) = editing.as_ref().and_then(|c| c.mcp_url.clone()) {
                f.set_content(url, cx);
            } else {
                f.clear(cx);
            }
        });
        let base_ph = entry
            .as_ref()
            .and_then(|e| e.base_url_placeholder.clone())
            .unwrap_or_else(|| "https://instance.example.com".into());
        let base_init = editing
            .as_ref()
            .and_then(|c| c.base_url.clone())
            .or_else(|| entry.as_ref().and_then(|e| e.default_base_url.clone()))
            .unwrap_or_default();
        self.conn_base_url_field.update(cx, |f, cx| {
            f.set_placeholder(base_ph, cx);
            if base_init.is_empty() {
                f.clear(cx);
            } else {
                f.set_content(base_init, cx);
            }
        });
        let user_ph = entry
            .as_ref()
            .and_then(|e| e.username_placeholder.clone())
            .unwrap_or_else(|| "Username or email".into());
        self.conn_username_field.update(cx, |f, cx| {
            f.set_placeholder(user_ph, cx);
            if let Some(u) = editing.as_ref().and_then(|c| c.username.clone()) {
                f.set_content(u, cx);
            } else {
                f.clear(cx);
            }
        });
        let sec_ph = entry
            .as_ref()
            .and_then(|e| e.secondary_secret_placeholder.clone())
            .unwrap_or_else(|| "Secondary key / token".into());
        self.conn_secondary_secret_field.update(cx, |f, cx| {
            f.clear(cx);
            f.set_placeholder(sec_ph, cx);
        });
        self.conn_client_id_field.update(cx, |f, cx| f.clear(cx));
        self.conn_client_secret_field
            .update(cx, |f, cx| f.clear(cx));
        self.conn_tenant_field.update(cx, |f, cx| f.clear(cx));

        let shared_google_ready = is_google_provider(&provider_id)
            && self
                .google_oauth_status
                .as_ref()
                .is_some_and(|s| s.configured);
        let focus_target = if provider_id == "mcp" {
            self.conn_mcp_url_field.read(cx).focus_handle(cx)
        } else if default_mode == ConnectorAuthMode::OAuth {
            if shared_google_ready {
                self.settings_focus.clone()
            } else {
                self.conn_client_id_field.read(cx).focus_handle(cx)
            }
        } else if entry.as_ref().is_some_and(|e| e.requires_base_url) {
            self.conn_base_url_field.read(cx).focus_handle(cx)
        } else if entry.as_ref().is_some_and(|e| !e.requires_token) {
            self.settings_focus.clone()
        } else {
            self.conn_token_field.read(cx).focus_handle(cx)
        };
        window.focus(&focus_target, cx);
        cx.notify();
    }

    pub(crate) fn close_connector_form(&mut self, cx: &mut Context<Self>) {
        self.connector_form_provider = None;
        self.connector_form_preset = None;
        self.connector_form_editing_id = None;
        self.connector_form_error = None;
        self.connector_form_saving = false;
        self.connector_oauth_waiting = false;
        self.connector_oauth_manual = false;
        self.connector_override_google_oauth = false;
        self.connector_oauth_poll_seq = self.connector_oauth_poll_seq.wrapping_add(1);
        cx.notify();
    }

    pub(crate) fn submit_connector_form(&mut self, cx: &mut Context<Self>) {
        if self.connector_form_saving {
            return;
        }
        let Some(provider) = self.connector_form_provider.clone() else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        let entry = self
            .connector_catalog
            .iter()
            .find(|e| e.id == provider)
            .cloned();
        let preset = self.connector_form_preset.clone();
        let label = self.conn_label_field.read(cx).text().trim().to_string();
        let token = self.conn_token_field.read(cx).text().trim().to_string();
        let mcp_url = self.conn_mcp_url_field.read(cx).text().trim().to_string();
        let base_url = self.conn_base_url_field.read(cx).text().trim().to_string();
        let username = self.conn_username_field.read(cx).text().trim().to_string();
        let secondary_secret = self
            .conn_secondary_secret_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        let tenant = self.conn_tenant_field.read(cx).text().trim().to_string();
        let allow_write = self.connector_form_allow_write;
        let editing_id = self.connector_form_editing_id.clone();

        if provider == "mcp" && mcp_url.is_empty() && editing_id.is_none() {
            self.connector_form_error = Some("Enter the MCP server HTTP URL.".into());
            cx.notify();
            return;
        }
        let needs_token = entry.as_ref().is_none_or(|e| e.requires_token);
        if provider != "mcp" && needs_token && token.is_empty() && editing_id.is_none() {
            self.connector_form_error = Some("Paste your access token or API key.".into());
            cx.notify();
            return;
        }

        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();

        let mcp_auth_header = preset.as_ref().and_then(|p| p.auth_header.clone());
        let mcp_preset_id = preset.as_ref().map(|p| p.id.clone());

        cx.spawn(async move |this, cx| {
            let res = if let Some(cid) = editing_id {
                let req = UpdateConnectorRequest {
                    label: (!label.is_empty()).then_some(label),
                    allow_write: Some(allow_write),
                    access_token: (provider != "mcp" && !token.is_empty()).then(|| token.clone()),
                    secondary_secret: (!secondary_secret.is_empty()).then_some(secondary_secret),
                    bearer_token: (provider == "mcp" && !token.is_empty()).then_some(token),
                    mcp_url: (provider == "mcp" && !mcp_url.is_empty()).then_some(mcp_url),
                    mcp_auth_header,
                    base_url: (!base_url.is_empty()).then_some(base_url),
                    username: (!username.is_empty()).then_some(username),
                    ..Default::default()
                };
                runtime::block_on(client.update_connector(&cid, &req))
            } else {
                let req = CreateConnectorRequest {
                    provider: provider.clone(),
                    label: (!label.is_empty()).then_some(label),
                    access_token: (provider != "mcp" && !token.is_empty()).then(|| token.clone()),
                    secondary_secret: (!secondary_secret.is_empty()).then_some(secondary_secret),
                    bearer_token: (provider == "mcp" && !token.is_empty()).then_some(token),
                    mcp_url: (provider == "mcp" && !mcp_url.is_empty()).then_some(mcp_url),
                    mcp_auth_header,
                    mcp_preset_id,
                    base_url: (!base_url.is_empty()).then_some(base_url),
                    username: (!username.is_empty()).then_some(username),
                    tenant_id: (!tenant.is_empty()).then_some(tenant),
                    allow_write,
                    ..Default::default()
                };
                runtime::block_on(client.create_connector(&req))
            };

            let _ = this.update(cx, |app, cx| {
                app.connector_form_saving = false;
                match res {
                    Ok(view) => {
                        let name = view.label.clone();
                        app.connected_tab = true;
                        app.close_connector_form(cx);
                        app.fetch_connectors(cx);
                        app.show_toast(format!("{name} connected"), cx);
                    }
                    Err(e) => {
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn clear_saved_google_oauth(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.delete_google_oauth()) {
                Ok(status) => {
                    let _ = this.update(cx, |app, cx| {
                        app.google_oauth_status = Some(status);
                        app.connector_override_google_oauth = false;
                        app.show_toast("Saved Google OAuth credentials cleared", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("Failed to clear: {e}"), cx);
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn save_google_oauth_only(&mut self, cx: &mut Context<Self>) {
        let client_id = self.conn_client_id_field.read(cx).text().trim().to_string();
        let client_secret = self
            .conn_client_secret_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        if client_id.is_empty() || client_secret.is_empty() {
            self.connector_form_error = Some("Enter both Client ID and Client Secret.".into());
            cx.notify();
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.save_google_oauth(&client_id, &client_secret)) {
                Ok(status) => {
                    let _ = this.update(cx, |app, cx| {
                        app.connector_form_saving = false;
                        app.google_oauth_status = Some(status);
                        app.connector_override_google_oauth = false;
                        app.conn_client_id_field.update(cx, |f, cx| f.clear(cx));
                        app.conn_client_secret_field.update(cx, |f, cx| f.clear(cx));
                        app.show_toast("Shared Google OAuth app saved", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.connector_form_saving = false;
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn start_connector_oauth_flow(&mut self, cx: &mut Context<Self>) {
        if self.connector_form_saving {
            return;
        }
        let Some(provider) = self.connector_form_provider.clone() else {
            return;
        };
        let is_mcp = provider == "mcp";
        let mcp_url = self.conn_mcp_url_field.read(cx).text().trim().to_string();
        let label = self.conn_label_field.read(cx).text().trim().to_string();
        let preset_id = self.connector_form_preset.as_ref().map(|p| p.id.clone());
        let is_google = is_google_provider(&provider);
        let shared_ready = is_google
            && self
                .google_oauth_status
                .as_ref()
                .is_some_and(|s| s.configured);
        let use_shared = shared_ready && !self.connector_override_google_oauth;

        let client_id = self.conn_client_id_field.read(cx).text().trim().to_string();
        let client_secret = self
            .conn_client_secret_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        if is_mcp && mcp_url.is_empty() {
            self.connector_form_error = Some("Enter the MCP server HTTP URL.".into());
            cx.notify();
            return;
        }
        if !is_mcp && !use_shared && (client_id.is_empty() || client_secret.is_empty()) {
            self.connector_form_error = Some("Enter both Client ID and Client Secret.".into());
            cx.notify();
            return;
        }
        let tenant = self.conn_tenant_field.read(cx).text().trim().to_string();
        let allow_write = self.connector_form_allow_write;
        let Ok(client) = self.client() else {
            return;
        };

        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();

        let prev_updated = self
            .connectors
            .iter()
            .find(|c| c.provider == provider && (!is_mcp || c.mcp_url.as_deref() == Some(&mcp_url)))
            .map(|c| c.updated_at);
        let refresh_google_status = is_google && !use_shared;

        cx.spawn(async move |this, cx| {
            let req = StartOAuthRequest {
                client_id: (!use_shared && !is_mcp).then_some(client_id),
                client_secret: (!use_shared && !is_mcp).then_some(client_secret),
                mcp_url: is_mcp.then(|| mcp_url.clone()),
                mcp_preset_id: preset_id,
                label: (is_mcp && !label.is_empty()).then_some(label),
                redirect_uri: None,
                tenant_id: (!tenant.is_empty()).then_some(tenant),
                allow_write,
            };
            let res = runtime::block_on(client.start_connector_oauth(&provider, &req));
            let _ = this.update(cx, |app, cx| {
                app.connector_form_saving = false;
                match res {
                    Ok(resp) => {
                        if !is_mcp {
                            app.oauth_redirect_uri = resp.redirect_uri;
                        }
                        app.connector_oauth_manual = resp.manual_callback;
                        app.conn_token_field.update(cx, |f, cx| f.clear(cx));
                        if refresh_google_status {
                            app.connector_override_google_oauth = false;
                            app.fetch_connectors(cx);
                        }
                        if let Err(e) = open_url_in_browser(&resp.authorization_url) {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                resp.authorization_url.clone(),
                            ));
                            app.connector_form_error = Some(format!(
                                "Could not open browser ({e}). Authorization URL copied to clipboard."
                            ));
                        } else {
                            app.show_toast("Finish sign-in in your browser", cx);
                        }
                        app.connector_oauth_waiting = true;
                        let mcp_url = is_mcp.then_some(mcp_url);
                        app.poll_oauth_completion(provider.clone(), mcp_url, prev_updated, cx);
                        cx.notify();
                    }
                    Err(e) => {
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// The browser could not open the callback address. The user copies it here instead.
    fn finish_connector_oauth(&mut self, cx: &mut Context<Self>) {
        let url = self.conn_token_field.read(cx).text().trim().to_string();
        if url.is_empty() {
            self.connector_form_error = Some("Paste the address from the browser.".into());
            cx.notify();
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = runtime::block_on(client.complete_connector_oauth(&url));
            let _ = this.update(cx, |app, cx| {
                app.connector_form_saving = false;
                match res {
                    Ok(view) => {
                        app.connected_tab = true;
                        app.close_connector_form(cx);
                        app.fetch_connectors(cx);
                        app.show_toast(format!("{} connected", view.label), cx);
                    }
                    Err(e) => {
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn poll_oauth_completion(
        &mut self,
        provider: String,
        mcp_url: Option<String>,
        prev_updated: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = self.selected_bot_id.clone();
        self.connector_oauth_poll_seq = self.connector_oauth_poll_seq.wrapping_add(1);
        let seq = self.connector_oauth_poll_seq;

        cx.spawn(async move |this, cx| {
            for _ in 0..40 {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let still_active = this
                    .update(cx, |app, _| {
                        app.connector_oauth_waiting
                            && app.connector_oauth_poll_seq == seq
                            && app.overlay == Overlay::Connectors
                    })
                    .unwrap_or(false);
                if !still_active {
                    break;
                }
                if let Ok(list) = runtime::block_on(client.list_connectors(bot_id.as_deref())) {
                    let completed = list.iter().find(|c| {
                        c.provider == provider
                            && (mcp_url.is_none() || c.mcp_url == mcp_url)
                            && c.status == "connected"
                            && Some(c.updated_at) != prev_updated
                    });
                    if let Some(conn) = completed {
                        let name = conn.label.clone();
                        let _ = this.update(cx, |app, cx| {
                            if app.connector_oauth_poll_seq == seq {
                                app.connectors = list;
                                app.connected_tab = true;
                                app.close_connector_form(cx);
                                app.show_toast(format!("{name} connected"), cx);
                            }
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    pub(crate) fn test_connector_by_id(&mut self, id: String, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_testing_id = Some(id.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = runtime::block_on(client.test_connector(&id));
            let _ = this.update(cx, |app, cx| {
                app.connector_testing_id = None;
                match res {
                    Ok(updated) => {
                        let status = updated.status.clone();
                        let name = updated.label.clone();
                        let err = updated.last_error.clone();
                        if let Some(slot) = app.connectors.iter_mut().find(|c| c.id == updated.id) {
                            *slot = updated;
                        }
                        if status == "connected" {
                            app.show_toast(format!("{name} is healthy"), cx);
                        } else {
                            app.show_error(
                                format!("{name}: {}", err.unwrap_or_else(|| "check failed".into())),
                                cx,
                            );
                        }
                    }
                    Err(e) => {
                        app.show_error(format!("Test failed: {e}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_connector_enabled(
        &mut self,
        id: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        if let Some(c) = self.connectors.iter_mut().find(|c| c.id == id) {
            c.enabled = enabled;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let req = UpdateConnectorRequest {
                enabled: Some(enabled),
                ..Default::default()
            };
            match runtime::block_on(client.update_connector(&id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(slot) = app.connectors.iter_mut().find(|c| c.id == updated.id) {
                            *slot = updated;
                        }
                        if app.discord.is_some() {
                            app.fetch_discord(cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.fetch_connectors(cx);
                        app.show_error(format!("Update failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_connector_write(
        &mut self,
        id: String,
        allow_write: bool,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        if let Some(c) = self.connectors.iter_mut().find(|c| c.id == id) {
            c.allow_write = allow_write;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let req = UpdateConnectorRequest {
                allow_write: Some(allow_write),
                ..Default::default()
            };
            match runtime::block_on(client.update_connector(&id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(slot) = app.connectors.iter_mut().find(|c| c.id == updated.id) {
                            *slot = updated;
                        }
                        app.show_toast(
                            if allow_write {
                                "Write access enabled"
                            } else {
                                "Set to read-only"
                            },
                            cx,
                        );
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.fetch_connectors(cx);
                        app.show_error(format!("Update failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn disconnect_connector(&mut self, id: String, cx: &mut Context<Self>) {
        if self.connector_confirm_delete_id.as_deref() != Some(id.as_str()) {
            self.connector_confirm_delete_id = Some(id);
            self.show_toast("Click Disconnect again to confirm", cx);
            cx.notify();
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_confirm_delete_id = None;
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.delete_connector(&id)) {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.connectors.retain(|c| c.id != id);
                        app.show_toast("Connector disconnected", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("Disconnect failed: {e}"), cx);
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn toggle_bot_connector(
        &mut self,
        connector_id: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        if let Some(c) = self.connectors.iter_mut().find(|c| c.id == connector_id) {
            c.enabled_for_bot = enabled;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            if let Err(e) =
                runtime::block_on(client.set_bot_connector_enabled(&bot_id, &connector_id, enabled))
            {
                let _ = this.update(cx, |app, cx| {
                    app.fetch_connectors(cx);
                    app.show_error(format!("Update failed: {e}"), cx);
                });
            }
        })
        .detach();
    }

    // -----------------------------------------------------------------------
    // Connectors
    // -----------------------------------------------------------------------
    fn close_connectors(&mut self, cx: &mut Context<Self>) {
        // Preserve the form through the exit. Reset it on the next open so
        // the catalog never flashes underneath a closing account editor.
        self.connector_oauth_poll_seq = self.connector_oauth_poll_seq.wrapping_add(1);
        self.overlay = Overlay::None;
        cx.notify();
    }

    fn drag_connector_scroll(&mut self, y: f32, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.connector_drag else {
            return;
        };
        match drag {
            ScrollDrag::Thumb { index, grab } => {
                let handle = &self.connector_scroll[*index];
                if let Some((_, _, travel)) = thumb(handle) {
                    let ratio =
                        ((y - handle.bounds().top().as_f32() - *grab) / travel).clamp(0., 1.);
                    handle.set_offset(gpui::point(px(0.), -handle.max_offset().y * ratio));
                }
            }
            ScrollDrag::Cards {
                index,
                start,
                initial,
                moved,
                ..
            } => {
                let dy = y - *start;
                if !*moved && dy.abs() < 5. {
                    return;
                }
                *moved = true;
                let handle = &self.connector_scroll[*index];
                let offset = px(*initial + dy).clamp(-handle.max_offset().y, px(0.));
                handle.set_offset(gpui::point(px(0.), offset));
            }
        }
        cx.notify();
    }

    fn grab_cards(&mut self, ev: &gpui::MouseDownEvent, _: &mut Window, _: &mut Context<Self>) {
        let index = usize::from(self.connected_tab);
        let handle = &self.connector_scroll[index];
        if handle.max_offset().y > px(0.) {
            self.connector_drag = Some(ScrollDrag::Cards {
                index,
                button: ev.button,
                start: ev.position.y.as_f32(),
                initial: handle.offset().y.as_f32(),
                moved: false,
            });
        }
    }

    pub(crate) fn render_connectors_modal(
        &mut self,
        frame: crate::motion::Frame,
        page: crate::motion::Page,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let accent = self.effective_accent();
        let managing = self.connected_tab;
        let editing = self.connector_form_provider.is_some();
        let focus = self.settings_focus.clone();
        let body = self.render_connectors(accent, cx);
        let index = if editing { 2 } else { usize::from(managing) };
        let scroll = self.connector_scroll[index].clone();

        let backdrop = div()
            .id("connectors-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::modal_backdrop())
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.))
            // The modal occludes the root, so keep tracking over the whole
            // backdrop even when the pointer leaves the narrow scrollbar.
            .on_mouse_move(cx.listener(|app, ev: &gpui::MouseMoveEvent, _, cx| {
                let Some(drag) = &app.connector_drag else { return };
                if ev.pressed_button == Some(drag.button()) && app.overlay == Overlay::Connectors {
                    app.drag_connector_scroll(ev.position.y.as_f32(), cx);
                } else {
                    app.connector_drag = None;
                }
            }))
            .capture_any_mouse_up(cx.listener(|app, ev: &gpui::MouseUpEvent, _, cx| {
                let Some(drag) = app.connector_drag.take_if(|drag| drag.button() == ev.button) else {
                    return;
                };
                if matches!(drag, ScrollDrag::Cards { moved: true, .. }) {
                    cx.stop_propagation();
                }
            }))
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_connectors(cx);
                cx.stop_propagation();
            }))
            .child(frame.panel(
                div()
                    .id("connectors-modal")
                    // Route wheel events over the header, cards and track to
                    // one handle. Keep pixel deltas intact on trackpads.
                    .on_scroll(cx.listener(move |app, ev: &gpui::ScrollEvent, _, cx| {
                        cx.stop_propagation();
                        let handle = &app.connector_scroll[index];
                        let next = wheel_offset(handle.offset().y, handle.max_offset().y, &ev.delta);
                        if next != handle.offset().y {
                            handle.set_offset(gpui::point(px(0.), next));
                            cx.notify();
                        }
                    }))
                    .track_focus(&focus)
                    .size_full()
                    .max_w(px(860.))
                    .max_h(px(700.))
                    .shadow_xl()
                    .rounded(px(20.))
                    .bg(theme::modal_bg())
                    .text_color(theme::text_primary())
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .p(px(22.))
                            .flex_shrink_0()
                            .child(
                                div()
                                    .text_size(px(21.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Connectors"),
                            )
                            .child(modal_close(
                                "connectors-close",
                                cx.listener(|this, _, _, cx| this.close_connectors(cx)),
                            )),
                    )
                    .when(!editing, |el| {
                        el.child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .px(px(22.))
                                .pb(px(16.))
                                .flex_shrink_0()
                                .children(
                                    [
                                        ("apps-available", "Available", false),
                                        ("apps-connected", "Connected", true),
                                    ]
                                    .into_iter()
                                    .map(|(id, label, tab)| {
                                        tab_pill(
                                            id,
                                            label,
                                            managing == tab,
                                            true,
                                            cx.listener(move |this, _, _, cx| {
                                                this.connected_tab = tab;
                                                this.expanded_connector_id = None;
                                                this.connector_confirm_delete_id = None;
                                                cx.notify();
                                            }),
                                        )
                                    }),
                                ),
                        )
                    })
                    .child(page.content(
                        div().relative().flex_1().min_h(px(0.))
                            .child(div()
                                .id(["catalog-scroll", "connected-scroll", "connector-form-scroll"][index])
                                .size_full()
                                .track_scroll(&scroll)
                                .overflow_hidden()
                                .when(!editing, |list| list.on_mouse_down(
                                    gpui::MouseButton::Middle, cx.listener(Self::grab_cards),
                                ))
                                .px(px(22.))
                                .pb(px(22.))
                                .child(body))
                            .child(div()
                                .id("connector-scrollbar")
                                .absolute().right(px(2.)).top_0().bottom_0().w(px(16.))
                                .cursor_pointer()
                                .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |app, ev: &gpui::MouseDownEvent, _, cx| {
                                    let handle = &app.connector_scroll[index];
                                    if let Some((top, height, _)) = thumb(handle) {
                                        let y = ev.position.y.as_f32();
                                        let grab = y - handle.bounds().top().as_f32() - top;
                                        let offset = if (0.0..=height).contains(&grab) { grab } else { height / 2. };
                                        app.connector_drag = Some(ScrollDrag::Thumb { index, grab: offset });
                                        app.drag_connector_scroll(y, cx);
                                        cx.stop_propagation();
                                    }
                                }))
                                .child(gpui::canvas(|_, _, _| (), move |bounds, _, window, _| {
                                    if let Some((top, height, _)) = thumb(&scroll) {
                                        let rect = gpui::Bounds::new(
                                            gpui::point(bounds.left() + px(5.), bounds.top() + px(top)),
                                            gpui::size(px(6.), px(height)),
                                        );
                                        window.paint_quad(gpui::fill(rect, theme::text_muted()).corner_radii(px(3.)));
                                    }
                                }).size_full())))),
            ));
        frame.surface(backdrop)
    }

    fn render_connectors(&mut self, accent: Hsla, cx: &mut Context<Self>) -> gpui::AnyElement {
        let category = self.connector_category;
        let catalog = self.connector_catalog.clone();
        let mcp_presets = self.connector_mcp_presets.clone();
        let connected = self.connectors.clone();
        let load_error = self.connector_error.clone();
        let empty = catalog.is_empty() && mcp_presets.is_empty();
        let loading = empty && self.connector_fetch.is_some();
        let failed = empty && load_error.is_some();
        let query = self
            .conn_search_field
            .read(cx)
            .text()
            .trim()
            .to_ascii_lowercase();

        let filtered_catalog: Vec<ConnectorCatalogEntry> = catalog
            .iter()
            .filter(|e| {
                category.matches_entry(e)
                    && !connected.iter().any(|c| c.provider == e.id && e.id != "mcp")
                    && search_matches(&query, &e.name, &e.description, &e.category, &e.id, &e.tags)
            })
            .cloned()
            .collect();

        let filtered_presets: Vec<McpPresetEntry> = mcp_presets
            .iter()
            .filter(|p| {
                category.matches_preset(p)
                    && !connected
                        .iter()
                        .any(|c| c.mcp_preset_id.as_deref() == Some(p.id.as_str()))
                    && search_matches(&query, &p.name, &p.description, &p.category, &p.id, &p.tags)
            })
            .cloned()
            .collect();

        let form_el = self
            .connector_form_provider
            .clone()
            .and_then(|pid| catalog.iter().find(|e| e.id == pid).cloned())
            .map(|entry| {
                self.render_connector_form(entry, accent, cx)
                    .into_any_element()
            });

        let content = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .when_some(load_error, |el, msg| {
                el.child(
                    div()
                        .mx(px(14.))
                        .mt(px(6.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(theme::radius_md())
                        .bg(theme::danger_bg())
                        .text_size(px(12.5))
                        .text_color(theme::danger_text())
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().flex_1().child(msg))
                        .child(compact_button(
                            "retry-connectors",
                            "Retry",
                            Some(accent),
                            true,
                            cx.listener(|this, _, _, cx| this.fetch_connectors(cx)),
                        )),
                )
            });
        if let Some(form) = form_el {
            return content.child(form).into_any_element();
        }
        if self.connected_tab {
            if connected.is_empty() {
                return content.child("No apps connected yet.").into_any_element();
            }
            return content
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .on_mouse_down(gpui::MouseButton::Left, cx.listener(Self::grab_cards))
                        .items_start()
                        .gap(px(12.))
                        .children(
                            connected
                                .iter()
                                .map(|conn| self.connected_card(conn, accent, cx)),
                        ),
                )
                .children(
                    catalog
                        .iter()
                        .filter(|e| {
                            e.allow_multiple && connected.iter().any(|c| c.provider == e.id)
                        })
                        .map(|entry| {
                            let provider = entry.id.clone();
                            compact_button(
                                format!("add-{}", entry.id),
                                "Add MCP server",
                                Some(accent),
                                true,
                                cx.listener(move |this, _, window, cx| {
                                    this.open_connector_form(provider.clone(), None, window, cx)
                                }),
                            )
                        }),
                )
                .into_any_element();
        }
        let search_focus = self.conn_search_field.read(cx).focus_handle(cx);
        let total_shown = filtered_catalog.len() + filtered_presets.len();
        content
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("connector-search")
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(12.))
                            .py(px(3.))
                            .rounded(theme::radius_lg())
                            .bg(theme::input_bg())
                            .border_1()
                            .border_color(theme::border_subtle())
                            .hover(|style| style.border_color(theme::border_focus()))
                            .cursor_text()
                            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                                window.focus(&search_focus, cx);
                            })
                            .child(icons::icon(icons::IconName::Search, 18., theme::text_secondary()))
                            .child(div().flex_1().min_w_0().child(self.conn_search_field.clone()))
                            .when(!query.is_empty(), |row| {
                                row.child(
                                    div()
                                        .id("clear-connector-search")
                                        .size(px(24.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .hover(|style| style.bg(theme::hover_strong()))
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            app.conn_search_field.update(cx, |field, cx| field.clear(cx));
                                        }))
                                        .child(icons::icon(icons::IconName::X, 15., theme::text_secondary())),
                                )
                            }),
                    )
                    .when(!loading && !failed, |row| row.child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .text_color(theme::text_muted())
                            .child(format!("{total_shown} available")),
                    )),
            )
            .child(
                div()
                    .pb(px(4.))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(ConnectorCategory::ALL.iter().copied().map(|cat| {
                        let selected = category == cat;
                        tab_pill(
                            cat.id(),
                            cat.label(),
                            selected,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.connector_category = cat;
                                cx.notify();
                            }),
                        )
                    })),
            )
            .when(loading, |el| el.child(catalog_placeholders()))
            .when(!loading && !failed && total_shown == 0, |el| {
                el.child(
                    div()
                        .text_color(theme::text_secondary())
                        .child(if empty {
                            "No connectors available."
                        } else {
                            "No matching connectors or MCP servers."
                        }),
                )
            })
            .when(total_shown > 0 && category == ConnectorCategory::All, |el| {
                let grouped = group_by_category(&filtered_catalog, &filtered_presets);
                el.children(grouped.into_iter().enumerate().map(|(idx, (cat, entries, presets))| {
                    let count = entries.len() + presets.len();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(category_section_header(cat.label(), count, idx == 0))
                        .child(
                            div()
                                .grid()
                                .grid_cols(2)
                                .on_mouse_down(gpui::MouseButton::Left, cx.listener(Self::grab_cards))
                                .gap(px(12.))
                                .children(
                                    entries
                                        .into_iter()
                                        .map(|entry| self.render_catalog_card(entry, accent, cx)),
                                )
                                .children(
                                    presets
                                        .into_iter()
                                        .map(|preset| self.render_preset_card(preset, accent, cx)),
                                ),
                        )
                }))
            })
            .when(total_shown > 0 && category != ConnectorCategory::All, |el| {
                el.when(!filtered_catalog.is_empty(), |el| {
                    el.child(div().grid().grid_cols(2)
                        .on_mouse_down(gpui::MouseButton::Left, cx.listener(Self::grab_cards)).gap(px(12.)).children(
                        filtered_catalog
                            .into_iter()
                            .map(|entry| self.render_catalog_card(entry, accent, cx)),
                    ))
                })
                .when(!filtered_presets.is_empty(), |el| {
                    el.child(settings_group_title("Remote MCP Server Directory"))
                        .child(div().grid().grid_cols(2)
                        .on_mouse_down(gpui::MouseButton::Left, cx.listener(Self::grab_cards)).gap(px(12.)).children(
                            filtered_presets
                                .into_iter()
                                .map(|preset| self.render_preset_card(preset, accent, cx)),
                        ))
                })
            })
            .into_any_element()
    }

    fn render_catalog_card(
        &self,
        entry: ConnectorCatalogEntry,
        accent: Hsla,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let provider = entry.id.clone();
        let badge_label = if entry.id == "mcp" {
            Some(("MCP", accent))
        } else if !entry.requires_token {
            Some(("No key", theme::pr_open_green()))
        } else if entry.auth_methods.iter().any(|m| m == "oauth") {
            Some(("OAuth", Hsla::from(gpui::rgb(0x60a5fa))))
        } else {
            None
        };
        div()
            .id(format!("add-{}", entry.id))
            .flex()
            .items_start()
            .gap(px(14.))
            .p(px(16.))
            .rounded(theme::radius_card())
            .bg(theme::surface_card())
            .cursor_pointer()
            .hover(|s| s.bg(theme::surface_card_hover()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_connector_form(provider.clone(), None, window, cx);
            }))
            .child(connector_card_badge(
                &entry.id,
                &entry.name,
                &entry.accent_hex,
                30.,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(entry.name),
                            )
                            .when_some(badge_label, |row, (lbl, col)| {
                                row.child(status_pill(lbl, col))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(theme::text_secondary())
                            .child(entry.description),
                    ),
            )
            .into_any_element()
    }

    fn render_preset_card(
        &self,
        preset: McpPresetEntry,
        accent: Hsla,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let clicked = preset.clone();
        let pill = match preset.auth_mode.as_str() {
            "none" => ("No key", theme::pr_open_green()),
            "optional_bearer" => ("Optional key", theme::pr_open_green()),
            "oauth" => ("Sign in", Hsla::from(gpui::rgb(0x60a5fa))),
            _ => ("Remote MCP", accent),
        };
        div()
            .id(format!("add-preset-{}", preset.id))
            .flex()
            .items_start()
            .gap(px(14.))
            .p(px(16.))
            .rounded(theme::radius_card())
            .bg(theme::surface_card())
            .cursor_pointer()
            .hover(|s| s.bg(theme::surface_card_hover()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_mcp_preset_form(clicked.clone(), window, cx);
            }))
            .child(connector_card_badge(
                &preset.id,
                &preset.name,
                &preset.accent_hex,
                30.,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::text_primary())
                                    .child(preset.name),
                            )
                            .child(status_pill(pill.0, pill.1)),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(theme::text_secondary())
                            .child(preset.description),
                    ),
            )
            .into_any_element()
    }

    fn connected_card(
        &self,
        conn: &ConnectorView,
        accent: Hsla,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let expanded = self.expanded_connector_id.as_ref() == Some(&conn.id);
        let enabled = conn.enabled;
        let toggle_id = conn.id.clone();
        let manage_id = conn.id.clone();
        let access = if conn.supports_write && conn.allow_write {
            "Read & write"
        } else {
            "Read only"
        };
        let tools = format!(
            "{} tool{}",
            conn.tools_count,
            if conn.tools_count == 1 { "" } else { "s" }
        );
        let (subtitle, info) = match conn
            .account_label
            .as_deref()
            .filter(|label| !label.is_empty())
        {
            Some(label) => (label.to_owned(), format!("{access} · {tools}")),
            None => (tools, access.to_owned()),
        };
        let badge_id = conn.mcp_preset_id.as_deref().unwrap_or(&conn.provider);
        let accent_hex = self
            .connector_mcp_presets
            .iter()
            .find(|p| conn.mcp_preset_id.as_deref() == Some(p.id.as_str()))
            .map(|p| p.accent_hex.as_str())
            .or_else(|| {
                self.connector_catalog
                    .iter()
                    .find(|e| e.id == conn.provider)
                    .map(|e| e.accent_hex.as_str())
            })
            .unwrap_or("#ff9310");
        div()
            .id(format!("connected-{}", conn.id))
            .min_w(px(0.))
            .flex()
            .flex_col()
            .rounded(theme::radius_card())
            .bg(theme::surface_card())
            .p(px(16.))
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(connector_card_badge(badge_id, &conn.label, accent_hex, 30.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .when(!expanded, |text| text.truncate())
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(conn.label.clone()),
                            )
                            .child(
                                div()
                                    .when(!expanded, |text| text.truncate())
                                    .text_size(px(13.))
                                    .text_color(theme::text_secondary())
                                    .child(subtitle),
                            ),
                    )
                    .child(toggle_switch(
                        format!("conn-en-{}", conn.id),
                        enabled,
                        accent,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_connector_enabled(toggle_id.clone(), !enabled, cx)
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(if conn.status != "connected" || conn.last_error.is_some() {
                        status_pill("Error", theme::danger_text()).into_any_element()
                    } else if !enabled {
                        status_pill("Paused", theme::text_secondary()).into_any_element()
                    } else {
                        div()
                            .text_size(px(13.))
                            .text_color(theme::text_secondary())
                            .child(info)
                            .into_any_element()
                    })
                    .child(compact_button(
                        format!("manage-{}", conn.id),
                        if expanded { "Done" } else { "Manage" },
                        None,
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.expanded_connector_id = (!expanded).then(|| manage_id.clone());
                            this.connector_confirm_delete_id = None;
                            cx.notify();
                        }),
                    )),
            )
            .when(expanded, |card| {
                card.child(crate::motion::reveal("connector-actions", self.connector_actions(conn, accent, cx)))
            })
            .into_any_element()
    }

    fn connector_actions(
        &self,
        conn: &ConnectorView,
        accent: Hsla,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let testing = self.connector_testing_id.as_ref() == Some(&conn.id);
        let confirming = self.connector_confirm_delete_id.as_ref() == Some(&conn.id);
        let write_id = conn.id.clone();
        let test_id = conn.id.clone();
        let delete_id = conn.id.clone();
        let edit = conn.clone();
        let write = conn.allow_write;
        let discord = (conn.provider == "discord").then(|| self.render_discord(accent, cx)).flatten();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .pt(px(12.))
            .border_t_1()
            .border_color(theme::border_subtle())
            .when_some(conn.last_error.clone(), |el, msg| {
                el.child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme::danger_text())
                        .child(msg),
                )
            })
            .when(conn.supports_write, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(13.))
                        .child("Allow write")
                        .child(toggle_switch(
                            format!("conn-wr-{}", conn.id),
                            write,
                            accent,
                            cx.listener(move |this, _, _, cx| {
                                this.toggle_connector_write(write_id.clone(), !write, cx)
                            }),
                        )),
                )
            })
            .children(discord)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(compact_button(
                        format!("conn-test-{}", conn.id),
                        if testing { "Testing…" } else { "Test" },
                        None,
                        !testing,
                        cx.listener(move |this, _, _, cx| {
                            this.test_connector_by_id(test_id.clone(), cx)
                        }),
                    ))
                    .child(compact_button(
                        format!("conn-edit-{}", conn.id),
                        "Configure",
                        None,
                        true,
                        cx.listener(move |this, _, window, cx| {
                            this.open_connector_form(
                                edit.provider.clone(),
                                Some(edit.clone()),
                                window,
                                cx,
                            )
                        }),
                    ))
                    .child(danger_button(
                        format!("conn-del-{}", conn.id),
                        if confirming { "Confirm" } else { "Disconnect" },
                        cx.listener(move |this, _, _, cx| {
                            this.disconnect_connector(delete_id.clone(), cx)
                        }),
                    )),
            )
    }

    fn render_connector_form(
        &mut self,
        entry: ConnectorCatalogEntry,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_mcp = entry.id == "mcp";
        let preset = self.connector_form_preset.clone();
        let display_name = preset
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| entry.name.clone());
        let display_category = preset
            .as_ref()
            .map(|p| p.category.clone())
            .unwrap_or_else(|| entry.category.clone());
        let setup_hint = preset
            .as_ref()
            .map(|p| p.setup_hint.clone())
            .unwrap_or_else(|| entry.setup_hint.clone());
        let supports_oauth = entry.auth_methods.iter().any(|m| m == "oauth");
        let supports_token = entry
            .auth_methods
            .iter()
            .any(|m| m == "token" || m == "mcp_http");
        let is_keyless_native = !is_mcp && !entry.requires_token && !supports_token && !supports_oauth;
        let show_token_input = is_mcp
            || (!is_keyless_native && auth_mode_is_token(self.connector_auth_mode));
        let auth_mode = self.connector_auth_mode;
        let allow_write = self.connector_form_allow_write;
        let saving = self.connector_form_saving;
        let waiting_oauth = self.connector_oauth_waiting;
        let waiting_manual = waiting_oauth && self.connector_oauth_manual;
        let signs_in = preset.as_ref().is_some_and(signs_in);
        let has_token = !self.conn_token_field.read(cx).text().trim().is_empty();
        let form_err = self.connector_form_error.clone();
        let is_editing = self.connector_form_editing_id.is_some();
        let redirect_uri = self.oauth_redirect_uri.clone();
        let redirect_copy = redirect_uri.clone();
        let token_label = preset
            .as_ref()
            .map(|p| p.token_label.clone())
            .unwrap_or_else(|| entry.token_label.clone());
        let is_google = is_google_provider(&entry.id);
        let google_status = self.google_oauth_status.clone();
        let google_configured = is_google && google_status.as_ref().is_some_and(|s| s.configured);
        let use_shared_google = google_configured && !self.connector_override_google_oauth;
        let google_source = google_status
            .as_ref()
            .map(|s| s.source.clone())
            .unwrap_or_default();
        let google_preview = google_status
            .as_ref()
            .and_then(|s| s.client_id_preview.clone())
            .unwrap_or_else(|| "Google OAuth app".into());

        let label_field = self.conn_label_field.clone();
        let mcp_url_field = self.conn_mcp_url_field.clone();
        let base_url_field = self.conn_base_url_field.clone();
        let username_field = self.conn_username_field.clone();
        let secondary_field = self.conn_secondary_secret_field.clone();
        let token_field = self.conn_token_field.clone();
        let cid_field = self.conn_client_id_field.clone();
        let csec_field = self.conn_client_secret_field.clone();
        let tenant_field = self.conn_tenant_field.clone();
        let show_base_url = !is_mcp && (entry.requires_base_url || entry.optional_base_url);
        let show_username = !is_mcp && (entry.requires_username || entry.username_label.is_some());
        let show_secondary = !is_mcp && entry.requires_secondary_secret;
        let badge_id = preset.as_ref().map(|p| p.id.as_str()).unwrap_or(&entry.id);
        let badge_hex = preset
            .as_ref()
            .map(|p| p.accent_hex.as_str())
            .unwrap_or(&entry.accent_hex);

        let show_save = if is_mcp {
            !waiting_manual && (!signs_in || has_token || is_editing)
        } else {
            auth_mode == ConnectorAuthMode::Token
        };

        div()
            .pt(px(14.))
            .child(
                panel()
                    .p(px(16.))
                    .gap(px(12.))
                    .border_color(theme::border_subtle())
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(connector_card_badge(badge_id, &display_name, badge_hex, 26.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(15.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child(if is_editing {
                                                        format!("Configure {display_name}")
                                                    } else {
                                                        format!("Connect {display_name}")
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(theme::text_muted())
                                                    .child(display_category),
                                            ),
                                    ),
                            )
                            .child(modal_close(
                                "conn-form-close",
                                cx.listener(|this, _, _, cx| {
                                    this.close_connector_form(cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(theme::radius_md())
                            .bg(theme::surface_recessed())
                            .border_1()
                            .border_color(theme::border_card())
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(theme::text_secondary())
                            .child(setup_hint),
                    )
                    .when(supports_oauth && supports_token, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.))
                                .child(tab_pill(
                                    "conn-auth-oauth",
                                    "OAuth 2.0",
                                    auth_mode == ConnectorAuthMode::OAuth,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.connector_auth_mode = ConnectorAuthMode::OAuth;
                                        this.connector_form_error = None;
                                        cx.notify();
                                    }),
                                ))
                                .child(tab_pill(
                                    "conn-auth-token",
                                    "Access Token / Key",
                                    auth_mode == ConnectorAuthMode::Token,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.connector_auth_mode = ConnectorAuthMode::Token;
                                        this.connector_form_error = None;
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .when(is_mcp && waiting_manual, |el| {
                        el.child(line_input::labeled_field(
                            "Address from the browser",
                            token_field.clone(),
                        ))
                    })
                    .when(is_mcp && !waiting_manual, |el| {
                        el.child(line_input::labeled_field("Display name", label_field))
                            .child(line_input::labeled_field("MCP Endpoint URL", mcp_url_field))
                            .child(line_input::labeled_field(
                                token_label.as_str(),
                                token_field.clone(),
                            ))
                    })
                    .when(!is_mcp && (is_keyless_native || auth_mode == ConnectorAuthMode::Token), |el| {
                        el.when(show_base_url, |el| {
                            el.child(line_input::labeled_field(
                                entry
                                    .base_url_label
                                    .as_deref()
                                    .unwrap_or("Instance URL"),
                                base_url_field.clone(),
                            ))
                        })
                        .when(show_username, |el| {
                            el.child(line_input::labeled_field(
                                entry
                                    .username_label
                                    .as_deref()
                                    .unwrap_or("Username / Email"),
                                username_field.clone(),
                            ))
                        })
                        .when(show_token_input, |el| {
                            el.child(line_input::labeled_field(
                                if is_editing {
                                    "New token (leave blank to keep current)"
                                } else {
                                    token_label.as_str()
                                },
                                token_field.clone(),
                            ))
                        })
                        .when(show_secondary, |el| {
                            el.child(line_input::labeled_field(
                                entry
                                    .secondary_secret_label
                                    .as_deref()
                                    .unwrap_or("Secondary key / token"),
                                secondary_field.clone(),
                            ))
                        })
                        .when(entry.id == "outlook", |el| {
                            el.child(line_input::labeled_field(
                                "Tenant ID (optional, defaults to 'common')",
                                tenant_field.clone(),
                            ))
                        })
                    })
                    .when(!is_mcp && auth_mode == ConnectorAuthMode::OAuth, |el| {
                        el.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(theme::radius_md())
                                .bg(theme::surface_recessed())
                                .border_1()
                                .border_color(theme::border_card())
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme::text_muted())
                                                .child("OAuth Redirect URI"),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(12.))
                                                .text_color(theme::code_chip_text())
                                                .child(redirect_uri),
                                        ),
                                )
                                .child(compact_button(
                                    "conn-copy-redirect",
                                    "Copy",
                                    None,
                                    true,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            redirect_copy.clone(),
                                        ));
                                        this.show_toast("Redirect URI copied", cx);
                                    }),
                                )),
                        )
                        .when(use_shared_google, |el| {
                            let is_saved = google_source == "saved";
                            el.child(
                                div()
                                    .px(px(12.))
                                    .py(px(9.))
                                    .rounded(theme::radius_md())
                                    .bg(theme::pr_open_green().opacity(0.08))
                                    .border_1()
                                    .border_color(theme::pr_open_green().opacity(0.24))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::text_primary())
                                                            .child("Using shared Google OAuth app"),
                                                    )
                                                    .child(status_pill(
                                                        if is_saved { "Saved" } else { "Env" },
                                                        theme::pr_open_green(),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.5))
                                                    .text_color(theme::text_secondary())
                                                    .child(google_preview.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(compact_button(
                                                "conn-google-change",
                                                "Change",
                                                None,
                                                true,
                                                cx.listener(|this, _, window, cx| {
                                                    this.connector_override_google_oauth = true;
                                                    let focus = this
                                                        .conn_client_id_field
                                                        .read(cx)
                                                        .focus_handle(cx);
                                                    window.focus(&focus, cx);
                                                    cx.notify();
                                                }),
                                            ))
                                            .when(is_saved, |el| {
                                                el.child(danger_button(
                                                    "conn-google-clear",
                                                    "Clear",
                                                    cx.listener(|this, _, _, cx| {
                                                        this.clear_saved_google_oauth(cx);
                                                    }),
                                                ))
                                            }),
                                    ),
                            )
                        })
                        .when(!use_shared_google, |el| {
                            el.when(is_google, |el| {
                                el.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(theme::text_muted())
                                        .child("Saved once on the server and reused automatically for Gmail, Google Calendar, and Google Drive."),
                                )
                            })
                            .child(line_input::labeled_field("Client ID", cid_field))
                            .child(line_input::labeled_field("Client Secret", csec_field))
                            .when(is_google, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_end()
                                        .gap(px(6.))
                                        .when(google_configured, |el| {
                                            el.child(compact_button(
                                                "conn-google-cancel-change",
                                                "Use saved",
                                                None,
                                                true,
                                                cx.listener(|this, _, _, cx| {
                                                    this.connector_override_google_oauth = false;
                                                    cx.notify();
                                                }),
                                            ))
                                        })
                                        .child(compact_button(
                                            "conn-google-save-only",
                                            "Save for all Google apps",
                                            None,
                                            !saving,
                                            cx.listener(|this, _, _, cx| {
                                                this.save_google_oauth_only(cx);
                                            }),
                                        )),
                                )
                            })
                        })
                        .when(entry.id == "outlook", |el| {
                            el.child(line_input::labeled_field(
                                "Tenant ID (optional, defaults to 'common')",
                                tenant_field,
                            ))
                        })
                    })
                    .when(entry.supports_write, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .pt(px(2.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::text_primary())
                                                .child("Allow write actions"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(theme::text_muted())
                                                .child(if entry.write_capabilities.is_empty() {
                                                    "Let bots perform write operations".into()
                                                } else {
                                                    entry.write_capabilities.join(" · ")
                                                }),
                                        ),
                                )
                                .child(toggle_switch(
                                    "conn-form-write",
                                    allow_write,
                                    accent,
                                    cx.listener(|this, _, _, cx| {
                                        this.connector_form_allow_write =
                                            !this.connector_form_allow_write;
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .when(waiting_oauth, |el| {
                        el.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(theme::radius_md())
                                .bg(accent.opacity(0.14))
                                .text_size(px(12.5))
                                .text_color(theme::text_primary())
                                .child(if waiting_manual {
                                    "Approve access in the browser. It then shows a page that cannot be opened. Copy the address of that page and paste it above."
                                } else {
                                    "Waiting for browser authorization…"
                                }),
                        )
                    })
                    .when_some(form_err, |el, msg| {
                        el.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(theme::radius_md())
                                .bg(theme::danger_bg())
                                .text_size(px(12.5))
                                .text_color(theme::danger_text())
                                .child(msg),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .pt(px(2.))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.))
                            .child(compact_button(
                                "conn-form-cancel",
                                "Cancel",
                                None,
                                true,
                                cx.listener(|this, _, _, cx| {
                                    this.close_connector_form(cx);
                                }),
                            ))
                            .when(!is_mcp && auth_mode == ConnectorAuthMode::OAuth, |el| {
                                el.child(compact_button(
                                    "conn-form-oauth",
                                    if saving {
                                        "Opening…"
                                    } else {
                                        "Continue in browser"
                                    },
                                    Some(accent),
                                    !saving,
                                    cx.listener(|this, _, _, cx| {
                                        this.start_connector_oauth_flow(cx);
                                    }),
                                ))
                            })
                            .when(is_mcp && !waiting_manual && !has_token, |el| {
                                el.child(compact_button(
                                    "conn-form-sign-in",
                                    if saving && signs_in { "Opening…" } else { "Sign in" },
                                    signs_in.then_some(accent),
                                    !saving,
                                    cx.listener(|this, _, _, cx| {
                                        this.start_connector_oauth_flow(cx);
                                    }),
                                ))
                            })
                            .when(waiting_manual, |el| {
                                el.child(compact_button(
                                    "conn-form-finish",
                                    if saving { "Connecting…" } else { "Finish" },
                                    Some(accent),
                                    !saving,
                                    cx.listener(|this, _, _, cx| {
                                        this.finish_connector_oauth(cx);
                                    }),
                                ))
                            })
                            .when(show_save, |el| {
                                el.child(compact_button(
                                    "conn-form-save",
                                    if saving {
                                        "Verifying…"
                                    } else if is_editing {
                                        "Save & verify"
                                    } else {
                                        "Connect & verify"
                                    },
                                    Some(accent),
                                    !saving,
                                    cx.listener(|this, _, _, cx| {
                                        this.submit_connector_form(cx);
                                    }),
                                ))
                            }),
                    ),
            )
    }

    // -----------------------------------------------------------------------
    // Bot profile → Connectors tab
    // -----------------------------------------------------------------------
    pub(crate) fn render_bot_connectors_tab(
        &mut self,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let connected = self.connectors.clone();

        div()
            .flex()
            .flex_col()
            .child(settings_group_title("Connected apps for this bot"))
            .child(rail_card(if connected.is_empty() {
                vec![
                    div()
                        .w_full()
                        .px(px(16.))
                        .py(px(16.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_size(px(theme::CAPTION))
                                .text_color(theme::text_muted())
                                .child("No apps connected yet. Connect Gmail, GitHub, and more in Connectors."),
                        )
                        .child(compact_button(
                            "bp-open-connectors",
                            "Open Connectors",
                            Some(accent),
                            true,
                            cx.listener(|this, _, window, cx| {
                                this.open_connectors(window, cx);
                            }),
                        ))
                        .into_any_element(),
                ]
            } else {
                connected
                    .iter()
                    .enumerate()
                    .map(|(i, conn)| {
                        let cid = conn.id.clone();
                        let cur = conn.enabled_for_bot;
                        let mode = if conn.allow_write && conn.supports_write {
                            "Read & write"
                        } else {
                            "Read-only"
                        };
                        let acct = conn
                            .account_label
                            .as_deref()
                            .map(|a| format!("{a} · {mode}"))
                            .unwrap_or_else(|| mode.into());

                        div()
                            .w_full()
                            .px(px(14.))
                            .py(px(12.))
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(theme::border_card())
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(connector_card_badge(
                                        conn.mcp_preset_id.as_deref().unwrap_or(&conn.provider),
                                        &conn.label,
                                        self.connector_mcp_presets
                                            .iter()
                                            .find(|p| conn.mcp_preset_id.as_deref() == Some(p.id.as_str()))
                                            .map(|p| p.accent_hex.as_str())
                                            .or_else(|| {
                                                self.connector_catalog
                                                    .iter()
                                                    .find(|e| e.id == conn.provider)
                                                    .map(|e| e.accent_hex.as_str())
                                            })
                                            .unwrap_or("#ff9310"),
                                        26.,
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(theme::LABEL))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child(conn.label.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(12.))
                                                    .text_color(theme::text_secondary())
                                                    .child(acct),
                                            ),
                                    ),
                            )
                            .child(toggle_switch(
                                format!("bp-conn-{}", conn.id),
                                cur && conn.enabled,
                                accent,
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_bot_connector(cid.clone(), !cur, cx);
                                }),
                            ))
                            .into_any_element()
                    })
                    .collect()
            }))
            .child(
                div().pt(px(12.)).flex().justify_end().child(compact_button(
                    "bp-manage-connectors",
                    "Manage connectors",
                    None,
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.manage_connectors(window, cx);
                    }),
                )),
            )
    }
}

fn auth_mode_is_token(mode: ConnectorAuthMode) -> bool {
    mode == ConnectorAuthMode::Token
}

#[test]
fn group_by_category_orders_and_preserves_items() {
    let entry = |id: &str, category: &str| ConnectorCatalogEntry {
        id: id.into(),
        name: id.into(),
        category: category.into(),
        description: String::new(),
        accent_hex: "#000000".into(),
        auth_methods: Vec::new(),
        supports_write: false,
        allow_multiple: false,
        requires_token: false,
        requires_base_url: false,
        optional_base_url: false,
        default_base_url: None,
        base_url_label: None,
        base_url_placeholder: None,
        requires_username: false,
        username_label: None,
        username_placeholder: None,
        requires_secondary_secret: false,
        secondary_secret_label: None,
        secondary_secret_placeholder: None,
        token_label: String::new(),
        token_placeholder: String::new(),
        setup_hint: String::new(),
        capabilities: Vec::new(),
        write_capabilities: Vec::new(),
        default_scopes: Vec::new(),
        docs_url: None,
        tags: Vec::new(),
    };
    let preset = |id: &str, category: &str| McpPresetEntry {
        id: id.into(),
        name: id.into(),
        category: category.into(),
        description: String::new(),
        url: "https://example.com/mcp".into(),
        url_template: false,
        auth_mode: "none".into(),
        auth_header: None,
        token_label: String::new(),
        token_placeholder: String::new(),
        setup_hint: String::new(),
        docs_url: String::new(),
        accent_hex: "#000000".into(),
        tags: Vec::new(),
    };

    let catalog = vec![
        entry("stripe", "Finance & Data"),
        entry("wikipedia", "Knowledge"),
        entry("mystery", "Unlisted"),
    ];
    let presets = vec![
        preset("mcp_deepwiki", "Knowledge"),
        preset("mcp_github", "Developer"),
    ];

    let groups = group_by_category(&catalog, &presets);
    let summary: Vec<(&str, Vec<&str>, Vec<&str>)> = groups
        .iter()
        .map(|(cat, e, p)| {
            (
                cat.label(),
                e.iter().map(|x| x.id.as_str()).collect(),
                p.iter().map(|x| x.id.as_str()).collect(),
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            ("Knowledge", vec!["wikipedia"], vec!["mcp_deepwiki"]),
            ("Developer", vec![], vec!["mcp_github"]),
            ("Finance & Data", vec!["stripe"], vec![]),
            ("Custom", vec!["mystery"], vec![]),
        ]
    );
}

#[test]
fn provider_logos_render_in_gpui() {
    let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(()));
    for id in [
        // Native catalog (103)
        "gmail", "google_calendar", "google_drive", "google_tasks", "google_contacts",
        "google_docs", "google_sheets", "youtube",
        "outlook", "outlook_calendar", "onedrive", "microsoft_todo",
        "github", "gitlab", "gitea", "bitbucket",
        "notion", "linear", "jira", "confluence", "asana", "trello", "clickup",
        "todoist", "airtable", "monday", "shortcut", "coda",
        "slack", "discord", "telegram", "mattermost", "zulip", "ntfy", "pushover",
        "resend", "sendgrid", "mailgun", "zendesk",
        "cloudflare", "vercel", "netlify", "sentry", "datadog", "pagerduty", "grafana",
        "digitalocean", "render", "railway", "supabase", "neon", "turso", "posthog",
        "launchdarkly", "home_assistant", "huggingface",
        "wikipedia", "wikidata", "arxiv", "pubmed", "openalex", "crossref", "open_library",
        "hackernews", "lobsters", "dictionary", "rest_countries", "rss", "web_fetch", "wayback",
        "npm", "pypi", "crates_io", "rubygems", "packagist", "nuget", "maven_central",
        "dockerhub", "osv", "stackexchange",
        "open_meteo", "frankfurter", "coingecko", "coinbase", "usgs_earthquakes",
        "open_food_facts", "stripe", "hubspot", "brave_search", "tavily", "exa",
        "firecrawl", "serper", "jina_reader", "wolfram", "twilio",
        "bluesky", "mastodon", "reddit", "dropbox", "spotify", "tmdb", "mcp",
        // MCP directory presets (55)
        "mcp_deepwiki", "mcp_context7", "mcp_microsoft_learn", "mcp_cloudflare_docs",
        "mcp_aws_knowledge", "mcp_huggingface", "mcp_exa", "mcp_parallel", "mcp_jina",
        "mcp_twilio_docs", "mcp_gitmcp", "mcp_shopify_catalog", "mcp_github", "mcp_gitlab",
        "mcp_sentry", "mcp_vercel", "mcp_cloudflare", "mcp_netlify", "mcp_render",
        "mcp_railway", "mcp_digitalocean", "mcp_neon", "mcp_prisma", "mcp_planetscale",
        "mcp_turso", "mcp_upstash", "mcp_datadog", "mcp_grafana", "mcp_pagerduty",
        "mcp_posthog", "mcp_launchdarkly", "mcp_amplitude", "mcp_notion", "mcp_linear",
        "mcp_atlassian", "mcp_asana", "mcp_clickup", "mcp_monday", "mcp_airtable",
        "mcp_figma", "mcp_canva", "mcp_miro", "mcp_webflow", "mcp_sanity", "mcp_stripe",
        "mcp_paypal", "mcp_hubspot", "mcp_intercom", "mcp_clerk", "mcp_resend", "mcp_zoom",
        "mcp_tavily", "mcp_firecrawl", "mcp_algolia", "mcp_shopify_store",
    ] {
        provider_image(id)
            .unwrap_or_else(|| panic!("missing logo mapping for {id}"))
            .to_image_data(renderer.clone())
            .unwrap_or_else(|e| panic!("failed to render logo for {id}: {e}"));
    }
}

pub(crate) enum ScrollDrag {
    Thumb {
        index: usize,
        grab: f32,
    },
    Cards {
        index: usize,
        button: gpui::MouseButton,
        start: f32,
        initial: f32,
        moved: bool,
    },
}

impl ScrollDrag {
    fn button(&self) -> gpui::MouseButton {
        match self {
            Self::Thumb { .. } => gpui::MouseButton::Left,
            Self::Cards { button, .. } => *button,
        }
    }
}

fn wheel_offset(offset: gpui::Pixels, max: gpui::Pixels, delta: &gpui::ScrollDelta) -> gpui::Pixels {
    (offset + delta.pixel_delta(px(28.)).y).clamp(-max, px(0.))
}

#[test]
fn connector_wheel_moves_once_and_clamps_at_both_ends() {
    use gpui::{ScrollDelta, point};
    let wheel = ScrollDelta::Lines(point(0., -3.));
    let trackpad = ScrollDelta::Pixels(point(px(8.), px(12.5)));
    assert_eq!(wheel_offset(px(0.), px(500.), &wheel), px(-84.));
    assert_eq!(wheel_offset(px(-480.), px(500.), &wheel), px(-500.));
    assert_eq!(wheel_offset(px(-40.), px(500.), &trackpad), px(-27.5));
    assert_eq!(wheel_offset(px(-8.), px(500.), &trackpad), px(0.));
    assert_eq!(wheel_offset(px(0.), px(0.), &wheel), px(0.));
}

// Use the same geometry for painting, track clicks and dragging.
fn thumb(handle: &gpui::ScrollHandle) -> Option<(f32, f32, f32)> {
    let viewport = handle.bounds().size.height.as_f32();
    thumb_geometry(
        viewport,
        handle.max_offset().y.as_f32(),
        -handle.offset().y.as_f32(),
    )
}

fn thumb_geometry(viewport: f32, max: f32, offset: f32) -> Option<(f32, f32, f32)> {
    if max <= 0. || viewport <= 28. {
        return None;
    }
    let height = (viewport * viewport / (viewport + max)).max(28.);
    let travel = viewport - height;
    Some(((offset / max).clamp(0., 1.) * travel, height, travel))
}

#[test]
fn connector_scrollbar_tracks_the_entire_catalog() {
    assert_eq!(thumb_geometry(500., 0., 0.), None);
    assert_eq!(thumb_geometry(500., 1500., 750.), Some((187.5, 125., 375.)));
    assert_eq!(
        thumb_geometry(500., 30000., 30000.),
        Some((472., 28., 472.))
    );
}
