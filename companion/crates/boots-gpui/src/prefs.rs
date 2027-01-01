//! Settings kept on this computer, in `ui_prefs.json`.

mod sidebar;
pub(crate) use sidebar::Sidebar;
use anyhow::Context as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use gpui::{Pixels, Size, px, size};
use serde::{Deserialize, Serialize};

pub const MIN_WINDOW_SIZE: Size<Pixels> = size(px(820.), px(540.));

pub const DEFAULT_SIDEBAR_WIDTH: f32 = 276.0;
pub const MIN_SIDEBAR_WIDTH: f32 = 200.0;
pub const MAX_SIDEBAR_WIDTH: f32 = 420.0;

pub const DEFAULT_RIGHT_RAIL_WIDTH: f32 = 318.0;
pub const MIN_RIGHT_RAIL_WIDTH: f32 = 228.0;
pub const MAX_RIGHT_RAIL_WIDTH: f32 = 440.0;
const MIN_CHAT_WIDTH: f32 = 390.0;

/// Use saved panel widths whenever possible. A temporary resize of the window
/// must not overwrite those preferences or push message actions out of view.
pub struct PaneWidths {
    pub sidebar: f32,
    pub chat: f32,
    pub rail: f32,
    /// Space in the row, including the divider. The panel inside stays full size.
    pub left_space: f32,
    pub right_space: f32,
}

impl PaneWidths {
    pub fn fit(window: f32, sidebar: f32, rail: f32, left: f32, right: f32) -> Self {
        let panel_budget = window - 2. - MIN_CHAT_WIDTH;
        let (both_left, both_right) = if sidebar + rail > panel_budget {
            // Share the space above both minimums proportionally. Round only
            // one side so the two panels never take a pixel from the chat.
            let extra = sidebar + rail - MIN_SIDEBAR_WIDTH - MIN_RIGHT_RAIL_WIDTH;
            let available = (panel_budget - MIN_SIDEBAR_WIDTH - MIN_RIGHT_RAIL_WIDTH).max(0.);
            let share = (sidebar - MIN_SIDEBAR_WIDTH) / extra.max(1.);
            let left = (available * share).round();
            (MIN_SIDEBAR_WIDTH + left, MIN_RIGHT_RAIL_WIDTH + available - left)
        } else {
            (sidebar, rail)
        };
        // A narrow window gives each panel more room as its neighbour leaves.
        // Interpolate between the fitted layouts, never a sub-minimum panel.
        let solo = |width: f32| width.min(panel_budget + 1.);
        let sidebar = solo(sidebar) + (both_left - solo(sidebar)) * right;
        let rail = solo(rail) + (both_right - solo(rail)) * left;
        let left_space = ((sidebar + 1.) * left).round();
        let right_space = ((rail + 1.) * right)
            .round()
            .min(window - MIN_CHAT_WIDTH - left_space);
        Self {
            sidebar: sidebar.round(),
            rail: rail.round(),
            chat: window - left_space - right_space,
            left_space,
            right_space,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AccentMode {
    #[default]
    BotColor,
    Orange,
    Blue,
    Green,
    Pink,
    Purple,
}

impl AccentMode {
    pub const ALL: [AccentMode; 6] = [
        AccentMode::BotColor,
        AccentMode::Orange,
        AccentMode::Blue,
        AccentMode::Green,
        AccentMode::Pink,
        AccentMode::Purple,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccentMode::BotColor => "Bot color",
            AccentMode::Orange => "Orange",
            AccentMode::Blue => "Blue",
            AccentMode::Green => "Green",
            AccentMode::Pink => "Pink",
            AccentMode::Purple => "Purple",
        }
    }

    pub fn override_hex(self) -> Option<u32> {
        match self {
            AccentMode::BotColor => None,
            AccentMode::Orange => Some(0xff9310),
            AccentMode::Blue => Some(0x2086ff),
            AccentMode::Green => Some(0x11c973),
            AccentMode::Pink => Some(0xec3589),
            AccentMode::Purple => Some(0xa855f7),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedPrompt {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub window_size: Size<Pixels>,
    pub sidebar_width: f32,
    pub sidebar_open: bool,
    pub right_rail_width: f32,
    pub right_rail_open: bool,
    pub accent_mode: AccentMode,
    pub send_with_cmd_enter: bool,
    pub compact_messages: bool,
    pub display_name: String,
    /// Local chat overrides keyed by bot UUID. No login data lives here.
    pub providers: std::collections::HashMap<String, crate::providers::Selection>,
    pub routes: std::collections::HashMap<String, boots_client::providers::ChatRoute>,
    /// Remember the last private bot's choice for other unconfigured private chats.
    pub last_provider_bot: Option<String>,
    pub server_defaults: std::collections::HashSet<String>,
    /// Opt-in belongs to this pairing, never to the next signed-in account.
    pub phone_providers: std::collections::HashMap<String, Vec<crate::providers::Provider>>,
    pub(crate) sidebars: std::collections::HashMap<String, Sidebar>,
    /// Legacy memberships, imported by UUID as bots become available.
    pub bot_groups: std::collections::HashMap<String, String>,
    pub pinned_bot_ids: Vec<String>,
    pub saved_prompts: Vec<SavedPrompt>,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            window_size: size(px(1280.), px(800.)),
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            sidebar_open: true,
            right_rail_width: DEFAULT_RIGHT_RAIL_WIDTH,
            right_rail_open: true,
            accent_mode: AccentMode::BotColor,
            send_with_cmd_enter: false,
            compact_messages: false,
            display_name: "You".into(),
            providers: Default::default(),
            routes: Default::default(),
            last_provider_bot: None,
            server_defaults: Default::default(),
            phone_providers: Default::default(),
            sidebars: Default::default(),
            bot_groups: Default::default(),
            pinned_bot_ids: Vec::new(),
            saved_prompts: vec![
                SavedPrompt {
                    id: "p-summary".into(),
                    title: "Summarize status".into(),
                    body: "Summarize the current status and next priorities.".into(),
                },
                SavedPrompt {
                    id: "p-review".into(),
                    title: "Review changes".into(),
                    body: "Review the latest changes and highlight any risks or bugs.".into(),
                },
                SavedPrompt {
                    id: "p-notes".into(),
                    title: "Draft release notes".into(),
                    body: "Draft concise release notes for our recent updates.".into(),
                },
            ],
        }
    }
}

impl UiPrefs {
    pub fn remember_window_size(&mut self, dimensions: Size<Pixels>) -> bool {
        if dimensions == self.window_size
            || dimensions.width < MIN_WINDOW_SIZE.width
            || dimensions.height < MIN_WINDOW_SIZE.height
        {
            return false;
        }
        self.window_size = dimensions;
        true
    }

    pub fn choice_for<'a>(&'a self, bot: &'a str, private: bool) -> &'a str {
        if private && !self.providers.contains_key(bot) && !self.routes.contains_key(bot)
            && !self.server_defaults.contains(bot)
        {
            return self.last_provider_bot.as_deref().unwrap_or(bot);
        }
        bot
    }

    pub fn remember_choice(&mut self, bot: &str) {
        let source = self.choice_for(bot, true);
        let desktop = self.providers.get(source).cloned();
        let route = self.routes.get(source).cloned();
        if let Some(desktop) = desktop {
            self.providers.insert(bot.into(), desktop);
        } else if let Some(route) = route {
            self.routes.insert(bot.into(), route);
        } else {
            self.server_defaults.insert(bot.into());
        }
        self.last_provider_bot = Some(bot.into());
    }

    pub fn select_route(&mut self, bot: String, route: boots_client::providers::ChatRoute) {
        self.server_defaults.remove(&bot);
        self.providers.remove(&bot);
        self.routes.insert(bot, route);
    }

    pub fn default_path() -> PathBuf {
        // Tests must never touch the settings of the person running them.
        #[cfg(test)]
        return std::env::temp_dir()
            .join(format!("boots-test-{}", std::process::id()))
            .join("ui_prefs.json");
        #[cfg(not(test))]
        boots_credentials::config_dir().join("ui_prefs.json")
    }

    pub fn load() -> Self {
        let path = Self::default_path();
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_str(&raw).unwrap_or_default();
        prefs.sidebar_width = prefs
            .sidebar_width
            .clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
        prefs.right_rail_width = prefs
            .right_rail_width
            .clamp(MIN_RIGHT_RAIL_WIDTH, MAX_RIGHT_RAIL_WIDTH);
        if prefs.display_name.trim().is_empty() {
            prefs.display_name = "You".into();
        }
        prefs
    }

    pub fn save(&self) {
        if let Err(error) = self.write(&Self::default_path()) {
            eprintln!("Could not save settings: {error}");
        }
    }

    /// Replaces the file in one step, so a crash cannot leave half of it.
    fn write(&self, path: &Path) -> anyhow::Result<()> {
        let folder = path.parent().context("no folder for settings")?;
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.persist(path)?;
        Ok(())
    }

    pub fn user_initials(&self) -> String {
        let initials: String = self
            .display_name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        if initials.is_empty() {
            "U".into()
        } else {
            initials
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_private_chats_inherit_the_last_choice_without_changing_existing_or_shared_chats() {
        use boots_client::providers::ChatRoute;
        let mut prefs = UiPrefs::default();
        prefs.remember_choice("default");
        let route = ChatRoute::Personal { key_id: "id".into(), model: "model".into() };
        prefs.select_route("one".into(), route.clone());
        prefs.remember_choice("one");
        let mut prefs: UiPrefs = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(prefs.choice_for("new", true), "one");
        assert_eq!(prefs.choice_for("shared", false), "shared");
        assert_eq!(prefs.choice_for("default", true), "default");
        prefs.remember_choice("new");
        prefs.remember_choice("default");
        assert_eq!(prefs.routes["new"], route);
        assert_eq!(prefs.choice_for("other", true), "default");
    }

    #[test]
    fn legacy_memberships_migrate_without_changing_pins() {
        let mut prefs: UiPrefs = serde_json::from_str(r#"{"pinned_bot_ids":["a"],"bot_groups":{"a":"Práce","b":"Práce","x":"Other"}}"#).unwrap();
        let list = prefs.sidebars.entry("pair".into()).or_default();
        list.sync(["b", "a", "c"].into_iter(), &mut prefs.bot_groups);
        let saved = serde_json::to_vec(&prefs).unwrap();
        let restored: UiPrefs = serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored.sidebars["pair"].groups[0].bots, ["b", "a"]);
        assert_eq!(restored.sidebars["pair"].groups[0].name, "Práce");
        assert_eq!(restored.bot_groups["x"], "Other");
        assert_eq!(restored.pinned_bot_ids, ["a"]);
    }

    #[test]
    fn chat_models_survive_restart_independently_for_each_bot() {
        use crate::providers::{Provider, Selection};
        let mut prefs: UiPrefs = serde_json::from_str("{}").unwrap();
        assert!(prefs.providers.is_empty());
        for (bot, provider, id) in [("first", Provider::Codex, "model-a"), ("second", Provider::Antigravity, "model-b")] {
            prefs.providers.insert(bot.into(), Selection { provider, model: id.into(), effort: Some("high".into()) });
        }
        let restored: UiPrefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(restored.providers["first"].model, "model-a");
        assert_eq!(restored.providers["first"].effort.as_deref(), Some("high"));
        assert_eq!(restored.providers["second"].provider, Provider::Antigravity);
        assert_eq!(restored.providers["second"].model, "model-b");
    }

    #[test]
    fn free_server_model_replaces_only_the_selected_bots_provider() {
        use crate::providers::{Provider, Selection};
        use boots_client::providers::ChatRoute;

        let mut prefs = UiPrefs::default();
        for bot in ["first", "second"] {
            prefs.providers.insert(bot.into(), Selection {
                provider: Provider::Codex,
                model: "previous".into(),
                effort: None,
            });
        }
        let route = ChatRoute::Server { model: "prime-intellect/intellect-4:free".into() };
        prefs.select_route("first".into(), route.clone());
        let restored: UiPrefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(restored.routes["first"], route);
        assert!(!restored.providers.contains_key("first"));
        assert!(!restored.routes.contains_key("second"));
        assert_eq!(restored.providers["second"].model, "previous");
    }

    #[test]
    fn phone_sharing_is_opt_in_for_each_pairing() {
        use crate::providers::Provider;
        use boots_client::providers::ChatRoute;

        let mut prefs: UiPrefs = serde_json::from_str("{}").unwrap();
        assert!(prefs.phone_providers.is_empty());
        assert!(prefs.routes.is_empty());
        prefs.phone_providers.insert("paired".into(), vec![Provider::Codex]);
        let route = ChatRoute::Personal {
            key_id: "key-id".into(),
            model: "test/model".into(),
        };
        prefs.routes.insert("private".into(), route.clone());
        let restored: UiPrefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(restored.phone_providers["paired"], [Provider::Codex]);
        assert!(!restored.phone_providers.contains_key("other"));
        assert_eq!(restored.routes["private"], route);
    }

    #[test]
    fn settings_replace_the_old_file_and_leave_nothing_behind() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/ui_prefs.json");
        let mut prefs = UiPrefs::default();
        for name in ["A long name to begin with", "Ada"] {
            prefs.display_name = name.into();
            prefs.write(&path).unwrap();
        }
        let saved: UiPrefs = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.display_name, "Ada");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn window_size_survives_restart_and_ignores_invalid_resize_events() {
        let mut prefs: UiPrefs = serde_json::from_str(r#"{"sidebar_width":310}"#).unwrap();
        assert_eq!(prefs.window_size, size(px(1280.), px(800.)));
        let resized = size(px(1080.), px(721.));
        assert!(prefs.remember_window_size(resized));
        assert!(!prefs.remember_window_size(resized));
        assert!(!prefs.remember_window_size(size(px(0.), px(0.))));
        let restored: UiPrefs = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(restored.window_size, resized);
        assert_eq!(restored.sidebar_width, 310.);
    }

    #[test]
    fn panel_toggles_preserve_old_preferences_and_fit_at_every_frame() {
        let mut prefs: UiPrefs = serde_json::from_str(r#"{"right_rail_open":false}"#).unwrap();
        assert!(prefs.sidebar_open && !prefs.right_rail_open);
        prefs.sidebar_open = false;
        let restored: UiPrefs = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert!(!restored.sidebar_open);
        for left in 0..=20 {
            for right in 0..=20 {
                let panes = PaneWidths::fit(820., 420., 440., left as f32 / 20., right as f32 / 20.);
                assert!(panes.sidebar >= MIN_SIDEBAR_WIDTH);
                assert!(panes.rail >= MIN_RIGHT_RAIL_WIDTH);
                assert!(panes.chat >= MIN_CHAT_WIDTH);
                assert_eq!(panes.left_space + panes.chat + panes.right_space, 820.);
                assert_eq!(panes.left_space == 0., left == 0);
                assert_eq!(panes.right_space == 0., right == 0);
            }
        }
    }

    #[test]
    fn keeps_requested_widths_when_there_is_room() {
        let panes = PaneWidths::fit(1140., DEFAULT_SIDEBAR_WIDTH, DEFAULT_RIGHT_RAIL_WIDTH, 1., 1.);
        assert_eq!((panes.sidebar, panes.chat, panes.rail), (276., 544., 318.));
        let closed = PaneWidths::fit(820., MAX_SIDEBAR_WIDTH, MAX_RIGHT_RAIL_WIDTH, 1., 0.);
        assert_eq!((closed.sidebar, closed.chat, closed.right_space), (420., 399., 0.));
    }

    #[test]
    fn shrinking_the_window_preserves_the_chat_and_both_panel_minimums() {
        for width in 820..=1280 {
            let panes = PaneWidths::fit(width as f32, MAX_SIDEBAR_WIDTH, MAX_RIGHT_RAIL_WIDTH, 1., 1.);
            assert!(panes.sidebar >= MIN_SIDEBAR_WIDTH);
            assert!(panes.rail >= MIN_RIGHT_RAIL_WIDTH);
            assert!(panes.chat >= MIN_CHAT_WIDTH);
            assert_eq!(panes.sidebar + panes.chat + panes.rail + 2., width as f32);
        }
    }
}
