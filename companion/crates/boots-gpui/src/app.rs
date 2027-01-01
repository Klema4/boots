//! The state of the whole desktop app. What it does is split into `app/`, see AGENTS.md.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use boots_client::{
    BootsClient, Bot, ConnectorCatalogEntry, ConnectorView, CreateBotRequest,
    GoogleOAuthStatus, MessageImage, ModelSettingsView, SessionSummary, StreamItem,
    UpdateBotRequest,
};
use boots_credentials::StoredCredentials;
use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, Entity, ExternalPaths, FocusHandle,
    Focusable, FontWeight, Image, ImageFormat, IntoElement, KeyBinding, MouseButton,
    MouseMoveEvent, MouseUpEvent, PathPromptOptions, ScrollHandle, SharedString,
    StatefulInteractiveElement, TitlebarOptions, Window, WindowBounds, WindowOptions, actions, div,
    point, prelude::*, px,
};

use crate::avatars::{Avatar, AvatarMotion, BlobShape};
use crate::connectors_ui::{
    ConnectorAuthMode, ConnectorCategory, ToolActivity, connector_logo,
};
use crate::icons;
use crate::line_input::{self, LineInput};
use crate::prefs::{
    DEFAULT_RIGHT_RAIL_WIDTH, DEFAULT_SIDEBAR_WIDTH, MAX_RIGHT_RAIL_WIDTH, MAX_SIDEBAR_WIDTH,
    MIN_RIGHT_RAIL_WIDTH, MIN_SIDEBAR_WIDTH, MIN_WINDOW_SIZE, PaneWidths, SavedPrompt, UiPrefs,
};
use crate::motion::{Frame, Layer, Page, Presence};
use crate::questions_ui::Choices;
use crate::runtime;
use crate::theme;
use crate::widgets::{
    AttachedFile, AttachmentKind, ChatImage, MessageRow, bot_list_row,
    chat_message_row, compact_button, composer_bar, composer_plus_menu, composer_prompts_popover,
    context_divider, empty_chat_hero, fade_bottom, fade_top, floating_chat_header, floating_toast,
    library_prompt_card, panel, pinned_bot_tile, pinned_hover_popover,
    profile_footer, profile_popover_menu, rail_action_row, rail_card,
    rail_section_header, rail_segmented_tabs, resize_handle, right_rail_top_bar, session_row,
    sidebar_search_input, sidebar_section_label, sidebar_top_bar,
};

mod attachments;
mod bot_menu;
mod bots;
mod chat;
mod chat_list;
mod chat_pane;
mod computer;
mod desktop;
mod exchange;
mod groups;
mod live;
mod messages;
mod photo;
mod rail;
mod sessions;
mod settings;
mod sidebar;
mod speech;
mod startup;
mod state;
mod updates;
mod view;
#[cfg(test)]
mod tests;

use attachments::*;
pub use startup::{init, reopen};
pub(crate) use state::*;
use view::{Shell, content_size};

const DEFAULT_BOT_COLOR: &str = "#ff3546";
/// Rendering a chat takes time in proportion to its length, so it is loaded in pages.
const MESSAGE_PAGE: usize = 80;

actions!(
    boots_app,
    [
        FormTab,
        FormTabPrev,
        SendMessage,
        SendMessageCmd,
        PairSubmit,
        CancelOverlay,
        ToggleSidebar,
        NewChat,
        FindBot,
        OpenSettings,
        ChatPageUp,
        ChatPageDown,
        CloseWindow,
        Minimize,
        Zoom,
        ToggleFullScreen,
        Hide,
        HideOthers,
        ShowAll,
        Quit
    ]
);

pub struct BootsApp {
    pub(crate) screen: Screen,
    pub(crate) creds: Option<StoredCredentials>,
    pub(crate) prefs: UiPrefs,
    computer: computer::ComputerUi,
    desktop: Option<desktop::Viewer>,
    pub(crate) runner_ui: crate::runner_ui::RunnerUi,
    pub(crate) provider_settings: crate::providers_ui::ProviderSettings,
    desktop_turn: Option<tokio::task::AbortHandle>,
    window_size_save: Option<gpui::Task<()>>,

    // Inputs
    pub(crate) url_field: Entity<LineInput>,
    pub(crate) code_field: Entity<LineInput>,
    pub(crate) composer_field: Entity<LineInput>,
    pub(crate) search_field: Entity<LineInput>,
    pub(crate) members: Vec<boots_client::Member>,
    pub(crate) sharing: crate::members_ui::SharingUi,
    pub(crate) avatar: String,
    pub(crate) phone: Option<crate::phone_ui::PhonePairing>,
    pub(crate) register: bool,
    pub(crate) pairing: bool,
    pub(crate) auth_ui: crate::auth_ui::AuthUi,
    pub(crate) display_name_field: Entity<LineInput>,
    pub(crate) instructions_field: Entity<LineInput>,
    pub(crate) instructions_state: InstructionsState,
    instructions_seq: u64,
    pub(crate) settings_chat_field: Entity<LineInput>,
    pub(crate) settings_sub_field: Entity<LineInput>,

    // Create bot modal fields
    pub(crate) create_name_field: Entity<LineInput>,
    pub(crate) create_instructions_field: Entity<LineInput>,
    pub(crate) create_shape: BlobShape,
    pub(crate) create_color_hex: &'static str,
    pub(crate) creating_bot: bool,

    // Active bot editor fields (shared by Bot Profile & Settings -> Bot)
    group_menu_open: bool,
    group_field: Entity<LineInput>,
    sidebar_drag: Option<groups::DragSession>,
    sidebar_scroll: ScrollHandle,
    pub(crate) edit_name_field: Entity<LineInput>,
    pub(crate) edit_instructions_field: Entity<LineInput>,
    pub(crate) edit_chat_model_field: Entity<LineInput>,
    pub(crate) edit_sub_model_field: Entity<LineInput>,
    pub(crate) edit_shape: BlobShape,
    pub(crate) edit_color_hex: String,
    pub(crate) saving_bot: bool,

    // Library new-prompt form
    pub(crate) adding_prompt: bool,
    pub(crate) prompt_title_field: Entity<LineInput>,
    pub(crate) prompt_body_field: Entity<LineInput>,

    // Connectors state & form inputs
    pub(crate) connector_catalog: Vec<ConnectorCatalogEntry>,
    pub(crate) connector_mcp_presets: Vec<boots_client::McpPresetEntry>,
    pub(crate) connectors: Vec<ConnectorView>,
    pub(crate) oauth_redirect_uri: String,
    pub(crate) google_oauth_status: Option<GoogleOAuthStatus>,
    pub(crate) connector_override_google_oauth: bool,
    pub(crate) connector_fetch: Option<gpui::Task<()>>,
    pub(crate) connector_error: Option<String>,
    pub(crate) connector_scroll: [gpui::ScrollHandle; 3],
    pub(crate) connector_drag: Option<crate::connectors_ui::ScrollDrag>,
    pub(crate) connected_tab: bool,
    pub(crate) expanded_connector_id: Option<String>,
    pub(crate) connector_category: ConnectorCategory,
    pub(crate) connector_auth_mode: ConnectorAuthMode,
    pub(crate) connector_form_provider: Option<String>,
    pub(crate) connector_form_preset: Option<boots_client::McpPresetEntry>,
    pub(crate) connector_form_editing_id: Option<String>,
    pub(crate) connector_form_allow_write: bool,
    pub(crate) connector_form_saving: bool,
    pub(crate) connector_form_error: Option<String>,
    pub(crate) connector_oauth_waiting: bool,
    pub(crate) connector_oauth_manual: bool,
    pub(crate) connector_patch_seq: u64,
    pub(crate) connector_oauth_poll_seq: u64,
    pub(crate) connector_testing_id: Option<String>,
    pub(crate) discord: Option<boots_client::Discord>,
    pub(crate) discord_saving: bool,
    pub(crate) connector_confirm_delete_id: Option<String>,
    pub(crate) conn_search_field: Entity<LineInput>,
    pub(crate) conn_label_field: Entity<LineInput>,
    pub(crate) conn_mcp_url_field: Entity<LineInput>,
    pub(crate) conn_base_url_field: Entity<LineInput>,
    pub(crate) conn_username_field: Entity<LineInput>,
    pub(crate) conn_secondary_secret_field: Entity<LineInput>,
    pub(crate) conn_token_field: Entity<LineInput>,
    pub(crate) conn_client_id_field: Entity<LineInput>,
    pub(crate) conn_client_secret_field: Entity<LineInput>,
    pub(crate) conn_tenant_field: Entity<LineInput>,

    // Core data
    pub(crate) vault: Option<crate::vault_ui::VaultUi>,
    pub(crate) memory: crate::memory_ui::MemoryUi,
    pub(crate) new_memory_field: Entity<LineInput>,
    pub(crate) memory_search: Entity<LineInput>,
    pub(crate) status_line: SharedString,
    updates: updates::Updates,
    pub(crate) health_status: Option<SharedString>,
    pub(crate) toast_message: Option<crate::widgets::Toast>,
    pub(crate) pairing_error: bool,
    pub(crate) toast_seq: u64,
    pub(crate) toast_visible: bool,
    pub(crate) bots: Vec<Bot>,
    pub(crate) routines: crate::routines_ui::RoutineUi,
    pub(crate) sessions: Vec<SessionSummary>,
    pub(crate) all_sessions_count: usize,
    pub(crate) selected_bot_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) continuation_token: Option<String>,
    pub(crate) messages: Vec<ChatLine>,
    /// The chat has older messages that are not loaded.
    has_older: bool,
    pub(crate) streaming: bool,
    pub(crate) settings_view: Option<ModelSettingsView>,

    // UI chrome state
    pub(crate) right_rail_tab: RightRailTab,
    pub(crate) bot_profile_open: bool,
    pub(crate) bot_profile_tab: BotProfileTab,
    pub(crate) overlay: Overlay,
    presence: Presence,
    turn_motion: Option<crate::motion::Turn>,
    pub(crate) profile_menu_open: bool,
    bot_menu: Option<Layer>,
    pub(crate) composer_plus_open: bool,
    pub(crate) composer_prompts_open: bool,
    pub(crate) reply_preview: Option<String>,
    pub(crate) attachments: Vec<AttachedFile>,
    pub(crate) react_menu_idx: Option<usize>,
    pub(crate) more_menu_idx: Option<usize>,
    pub(crate) speech_child: Option<(usize, std::process::Child)>,
    pub(crate) search_open: bool,
    pub(crate) show_all_sessions: bool,
    pub(crate) hovered_pinned_bot_id: Option<String>,
    pub(crate) resize_drag: Option<ResizeDrag>,
    exchange_view: Option<exchange::View>,
    photo: Option<photo::Photo>,
    chat_list: chat_list::ChatList,
    chat_drag: Option<ChatDrag>,
    pub(crate) settings_focus: FocusHandle,
    /// Around every dialog.
    dialog_focus: FocusHandle,
    pub(crate) removal: Option<BotRemoval>,
    unread_bots: std::collections::HashSet<String>,
    pub(crate) last_session_by_bot: std::collections::HashMap<String, String>,
    session_request_seq: u64,
    live_task: Option<gpui::Task<()>>,
    bots_request: u64,
    shape_patch_seq: u64,
    color_patch_seq: u64,
}

impl BootsApp {
    /// Builds the app without contacting the server, see `start`.
    fn new(prefs: UiPrefs, creds: Option<StoredCredentials>, cx: &mut Context<Self>) -> Self {
        let paired = creds.is_some();

        let weak_self = cx.weak_entity();
        let composer_field = cx.new(|cx| {
            let mut input = LineInput::composer("Message", cx);
            input.set_on_paste_image(move |image, _, cx| {
                let _ = weak_self.update(cx, |app, cx| {
                    app.attach_pasted_image(image, cx);
                });
            });
            input
        });
        let search_field = cx.new(|cx| LineInput::search("Search bots…", cx));
        let create_name_field = cx.new(|cx| LineInput::new("", "Name your Bot", cx));
        let create_instructions_field =
            cx.new(|cx| LineInput::new("", "How should this bot help?", cx));
        let display_name_field =
            cx.new(|cx| LineInput::new(prefs.display_name.clone(), "Your name", cx));

        cx.observe(&composer_field, |_, _, cx| cx.notify()).detach();
        cx.observe(&search_field, |_, _, cx| cx.notify()).detach();
        cx.observe(&create_name_field, |_, _, cx| cx.notify())
            .detach();

        let memory_search = cx.new(|cx| LineInput::new("", "Search memories…", cx));
        cx.observe(&memory_search, |_, _, cx| cx.notify()).detach();
        let conn_search_field = cx.new(|cx| LineInput::search("Search apps & MCP servers…", cx));
        cx.observe(&conn_search_field, |_, _, cx| cx.notify()).detach();
        Self {
            screen: if paired {
                Screen::Main
            } else {
                Screen::Pairing
            },
            creds,
            prefs,
            computer: Default::default(),
            desktop: None,
            runner_ui: crate::runner_ui::RunnerUi::at_launch(paired),
            provider_settings: crate::providers_ui::ProviderSettings::new(cx),
            desktop_turn: None,
            window_size_save: None,
            url_field: {
                let input = cx.new(|cx| {
                    LineInput::new(
                        "http://127.0.0.1:8080",
                        "https://boots.example.com or 10.0.0.5:8080",
                        cx,
                    )
                });
                cx.observe(&input, |app: &mut Self, _, cx| {
                    app.auth_ui.probe = None;
                    cx.notify();
                })
                .detach();
                input
            },
            code_field: {
                let input = cx.new(LineInput::pairing_code);
                cx.observe(&input, |_, _, cx| cx.notify()).detach();
                input
            },
            composer_field,
            search_field,
            members: vec![],
            sharing: crate::members_ui::SharingUi::new(cx),
            avatar: "👤".into(),
            phone: None,
            register: false,
            pairing: false,
            auth_ui: Default::default(),
            display_name_field,
            instructions_field: cx.new(|cx| LineInput::textarea(
                "My name is… I work on… I prefer replies in…", cx,
            )),
            instructions_state: InstructionsState::Idle,
            instructions_seq: 0,
            settings_chat_field: cx.new(|cx| LineInput::new("", "e.g. openai/gpt-4.1", cx)),
            settings_sub_field: cx.new(|cx| LineInput::new("", "Use default", cx)),
            create_name_field,
            create_instructions_field,
            create_shape: BlobShape::named("drop"),
            create_color_hex: DEFAULT_BOT_COLOR,
            creating_bot: false,
            group_menu_open: false,
            group_field: cx.new(|cx| LineInput::new("", "New group name", cx)),
            sidebar_drag: None,
            sidebar_scroll: ScrollHandle::new(),
            edit_name_field: cx.new(|cx| LineInput::new("", "Bot name", cx)),
            edit_instructions_field: cx.new(|cx| LineInput::new("", "Instructions", cx)),
            edit_chat_model_field: cx.new(|cx| LineInput::new("", "Use default", cx)),
            edit_sub_model_field: cx.new(|cx| LineInput::new("", "Use default", cx)),
            edit_shape: BlobShape::named("hexagon"),
            edit_color_hex: "#ff9310".into(),
            saving_bot: false,
            adding_prompt: false,
            prompt_title_field: cx.new(|cx| LineInput::new("", "Short title", cx)),
            prompt_body_field: cx.new(|cx| LineInput::new("", "Prompt text to insert", cx)),
            connector_catalog: Vec::new(),
            connector_mcp_presets: Vec::new(),
            connectors: Vec::new(),
            oauth_redirect_uri: String::new(),
            google_oauth_status: None,
            connector_override_google_oauth: false,
            connector_fetch: None,
            connector_error: None,
            connector_scroll: Default::default(),
            connector_drag: None,
            connected_tab: false,
            expanded_connector_id: None,
            connector_category: ConnectorCategory::All,
            connector_auth_mode: ConnectorAuthMode::Token,
            connector_form_provider: None,
            connector_form_preset: None,
            connector_form_editing_id: None,
            connector_form_allow_write: false,
            connector_form_saving: false,
            connector_form_error: None,
            connector_oauth_waiting: false,
            connector_oauth_manual: false,
            connector_patch_seq: 0,
            connector_oauth_poll_seq: 0,
            connector_testing_id: None,
            discord: None,
            discord_saving: false,
            connector_confirm_delete_id: None,
            conn_search_field,
            conn_label_field: cx.new(|cx| LineInput::new("", "e.g. Work Jira MCP", cx)),
            conn_mcp_url_field: cx.new(|cx| LineInput::new("", "https://mcp.example.com/mcp", cx)),
            conn_base_url_field: cx.new(|cx| LineInput::new("", "https://instance.example.com", cx)),
            conn_username_field: cx.new(|cx| LineInput::new("", "Username or email", cx)),
            conn_secondary_secret_field: cx.new(|cx| LineInput::password("Secondary key / token", cx)),
            conn_token_field: cx.new(|cx| LineInput::password("Paste token or API key", cx)),
            conn_client_id_field: cx.new(|cx| LineInput::new("", "OAuth Client ID", cx)),
            conn_client_secret_field: cx.new(|cx| LineInput::password("OAuth Client Secret", cx)),
            conn_tenant_field: cx.new(|cx| LineInput::new("", "common", cx)),
            vault: None,
            memory: Default::default(),
            new_memory_field: cx.new(|cx| LineInput::new("", "Add a fact to remember…", cx)),
            memory_search,
            status_line: if paired {
                "Loading…".into()
            } else {
                "Use your invitation to join or a device code to sign in.".into()
            },
            updates: Default::default(),
            health_status: None,
            toast_message: None,
            pairing_error: false,
            toast_seq: 0,
            toast_visible: false,
            bots: Vec::new(),
            routines: Default::default(),
            sessions: Vec::new(),
            all_sessions_count: 0,
            selected_bot_id: None,
            session_id: None,
            continuation_token: None,
            messages: Vec::new(),
            has_older: false,
            streaming: false,
            settings_view: None,
            right_rail_tab: RightRailTab::Sessions,
            bot_profile_open: false,
            bot_profile_tab: BotProfileTab::Overview,
            overlay: Overlay::None,
            presence: Presence::default(),
            turn_motion: None,
            profile_menu_open: false,
            bot_menu: None,
            composer_plus_open: false,
            composer_prompts_open: false,
            reply_preview: None,
            attachments: Vec::new(),
            react_menu_idx: None,
            more_menu_idx: None,
            speech_child: None,
            search_open: false,
            show_all_sessions: false,
            hovered_pinned_bot_id: None,
            resize_drag: None,
            exchange_view: None,
            photo: None,
            chat_list: chat_list::ChatList::new(),
            chat_drag: None,
            settings_focus: cx.focus_handle(),
            dialog_focus: cx.focus_handle(),
            removal: None,
            unread_bots: Default::default(),
            last_session_by_bot: std::collections::HashMap::new(),
            session_request_seq: 0,
            live_task: None,
            bots_request: 0,
            shape_patch_seq: 0,
            color_patch_seq: 0,
        }
    }

    /// Loads everything and keeps it up to date.
    fn start(&mut self, cx: &mut Context<Self>) {
        Self::watch_updates(cx);
        Self::watch_routines(cx);
        if self.creds.is_some() {
            self.start_load_bots(cx);
            self.watch_shared(cx);
            self.fetch_model_settings(cx);
            self.fetch_connectors(cx);
        }
    }

    pub(crate) fn show_toast(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notify_user(crate::widgets::Toast::Info(msg.into()), cx);
    }

    pub(crate) fn show_error(&mut self, msg: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notify_user(crate::widgets::Toast::Error(msg.into()), cx);
    }

    fn notify_user(&mut self, toast: crate::widgets::Toast, cx: &mut Context<Self>) {
        let duration = match toast {
            crate::widgets::Toast::Info(_) => Duration::from_millis(2400),
            crate::widgets::Toast::Error(_) => Duration::from_secs(5),
        };
        self.toast_seq = self.toast_seq.wrapping_add(1);
        let seq = self.toast_seq;
        self.toast_message = Some(toast);
        self.toast_visible = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(duration)
                .await;
            if !matches!(this.update(cx, |app, cx| {
                if app.toast_seq != seq {
                    return false;
                }
                app.toast_visible = false;
                cx.notify();
                true
            }), Ok(true)) {
                return;
            }
            // Keep the toast mounted while fading. A replacement reverses the same spring.
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |app, cx| {
                if app.toast_seq == seq {
                    app.toast_message = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn client(&self) -> anyhow::Result<BootsClient> {
        let creds = self.creds.as_ref().context("not paired")?;
        Ok(BootsClient::with_http(&creds.base_url, runtime::http()).with_token(&creds.device_token))
    }

    pub(crate) fn server_host(&self) -> String {
        self.creds
            .as_ref()
            .map(|c| {
                c.base_url
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .to_string()
            })
            .unwrap_or_else(|| "Not connected".into())
    }

    pub(crate) fn on_form_tab(&mut self, _: &FormTab, window: &mut Window, cx: &mut Context<Self>) {
        self.move_focus(Window::focus_next, window, cx);
    }

    pub(crate) fn on_form_tab_prev(&mut self, _: &FormTabPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.move_focus(Window::focus_prev, window, cx);
    }

    /// Tab stays inside the dialog on top, because what is under it cannot be used.
    fn move_focus(&self, step: fn(&mut Window, &mut App), window: &mut Window, cx: &mut Context<Self>) {
        let dialog = if let Some(photo) = &self.photo {
            Some(photo.focus.clone())
        } else if let Some(removal) = &self.removal {
            Some(removal.focus.clone())
        } else {
            (self.overlay != Overlay::None).then(|| self.dialog_focus.clone())
        };
        let before = window.focused(cx);
        let mut first = None;
        loop {
            step(window, cx);
            if dialog.as_ref().is_none_or(|dialog| dialog.contains_focused(window, cx)) {
                return;
            }
            let now = window.focused(cx);
            if now.is_none() || now == first {
                break; // Nothing in the dialog takes focus.
            }
            first = first.or(now);
        }
        if let Some(before) = before {
            window.focus(&before, cx);
        }
    }

    /// A closed dialog or menu takes its focus with it. Keyboard users continue from
    /// the nearest place that is still there, which is usually the message field.
    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != Screen::Main || self.desktop.is_some() {
            return;
        }
        let focus = window
            .focus_lost_restore_target(cx)
            .unwrap_or_else(|| self.composer_field.read(cx).focus_handle(cx));
        window.focus(&focus, cx);
    }

    fn find_bot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != Screen::Main || self.overlay != Overlay::None {
            return;
        }
        if !self.prefs.sidebar_open {
            self.toggle_sidebar(window, cx);
        }
        self.search_open = true;
        window.focus(&self.search_field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    pub(crate) fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != Screen::Main || self.desktop.is_some() {
            return;
        }
        self.prefs.sidebar_open = !self.prefs.sidebar_open;
        if !self.prefs.sidebar_open {
            self.resize_drag = None;
            if self.sidebar_drag.take().is_some() {
                cx.stop_active_drag(window);
            }
            self.hovered_pinned_bot_id = None;
            self.profile_menu_open = false;
            self.bot_menu = None;
            if self.search_field.read(cx).focus_handle(cx).is_focused(window) {
                window.focus(&self.composer_field.read(cx).focus_handle(cx), cx);
            }
        }
        self.prefs.save();
        cx.notify();
    }

    fn on_escape(&mut self, _: &CancelOverlay, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_drag.take().is_some() && cx.stop_active_drag(window) {
            cx.notify();
        } else if self.close_photo(window, cx) {
            // Esc closes one thing at a time.
        } else if self.removal.is_some() {
            self.dismiss_removal(window, cx);
        } else if self.bot_menu.take().is_some() {
            cx.notify();
        } else if self.overlay == Overlay::Vault {
            self.vault_back(window, cx);
        } else if self.connector_form_provider.is_some()
            && self.overlay == Overlay::Connectors
        {
            self.close_connector_form(cx);
        } else if self.overlay != Overlay::None {
            self.overlay = Overlay::None;
            self.connector_confirm_delete_id = None;
            cx.notify();
        } else if self.exchange_view.take().is_some() {
            cx.notify();
        } else if self.react_menu_idx.take().is_some() || self.more_menu_idx.take().is_some() {
            cx.notify();
        } else if self.profile_menu_open {
            self.profile_menu_open = false;
            cx.notify();
        } else if self.provider_settings.picker.open && self.provider_settings.picker.expanded.take().is_some() {
            cx.notify();
        } else if self.composer_plus_open
            || self.composer_prompts_open
            || self.provider_settings.picker.open
        {
            self.composer_plus_open = false;
            self.composer_prompts_open = false;
            self.provider_settings.picker.open = false;
            cx.notify();
        } else if self.reply_preview.take().is_some() {
            self.sync_composer_theme(cx);
            cx.notify();
        } else if self.bot_profile_open {
            self.bot_profile_open = false;
            cx.notify();
        } else if self.search_open {
            self.search_open = false;
            self.search_field.update(cx, |f, cx| f.clear(cx));
            cx.notify();
        } else if self.speech_child.is_some() {
            self.stop_speaking();
            cx.notify();
        }
    }
}

impl Drop for BootsApp {
    fn drop(&mut self) {
        self.stop_speaking();
    }
}
