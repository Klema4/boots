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
    App, Bounds, ClipboardItem, Context, CursorStyle, Entity, ExternalPaths, FocusHandle,
    Focusable, FontWeight, Image, ImageFormat, IntoElement, KeyBinding, MouseButton,
    MouseMoveEvent, MouseUpEvent, PathPromptOptions, ScrollHandle, SharedString,
    StatefulInteractiveElement, TitlebarOptions, Window, WindowBounds, WindowOptions, actions, div,
    point, prelude::*, px,
};
use gpui_platform::application;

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
    library_prompt_card, panel, pinned_bot_tile, pinned_hover_popover, primary_button,
    profile_footer, profile_popover_menu, rail_action_row, rail_card,
    rail_section_header, rail_segmented_tabs, resize_handle, right_rail_top_bar, session_row,
    sidebar_search_input, sidebar_section_label, sidebar_top_bar,
};

mod computer;
mod desktop;
mod exchange;
mod groups;
mod photo;
mod updates;

const MAX_IMAGES_PER_MESSAGE: usize = 4;
const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
const DEFAULT_BOT_COLOR: &str = "#ff3546";
/// Rendering a chat takes time in proportion to its length, so it is loaded in pages.
const MESSAGE_PAGE: usize = 80;
const PLACEHOLDER_IMAGE_TEXT: &str = "[Image]";

fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

fn is_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif"
            )
        })
}

fn build_image_attachment(name: String, format: ImageFormat, bytes: Vec<u8>) -> AttachedFile {
    let data_base64 = BASE64.encode(&bytes);
    let preview = Arc::new(Image::from_bytes(format, bytes));
    AttachedFile {
        name,
        kind: AttachmentKind::Image {
            mime_type: format.mime_type().to_string(),
            data_base64,
            preview,
        },
    }
}

fn chat_images_from_records(records: Vec<MessageImage>) -> Vec<ChatImage> {
    records
        .into_iter()
        .filter_map(|rec| {
            let format = ImageFormat::from_mime_type(&rec.mime_type)?;
            let bytes = BASE64.decode(rec.data_base64.as_bytes()).ok()?;
            Some(ChatImage {
                preview: Arc::new(Image::from_bytes(format, bytes)),
            })
        })
        .collect()
}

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
        Quit
    ]
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Pairing,
    Main,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightRailTab {
    Sessions,
    Library,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BotAction {
    Open,
    NewChat,
    Memory,
    Vault,
    Edit,
    Share,
    Group,
    TogglePin,
    Archive,
    Delete,
}

pub(crate) struct BotRemoval {
    id: String,
    pub(crate) name: String,
    pub(crate) permanent: bool,
    pub(crate) focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BotTab {
    Settings,
    Sharing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BotProfileTab {
    Overview,
    Connectors,
    Knowledge,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstructionsState {
    Idle,
    Loading,
    Ready,
    Saving,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    General,
    Account,
    Models,
    Computers,
    Usage,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Overlay {
    None,
    CreateBot,
    Routine,
    Memory,
    Vault,
    Connectors,
    Settings(SettingsTab),
    Bot(BotTab),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    User,
    Assistant,
}

#[derive(Clone)]
pub(crate) struct ChatLine {
    author: Option<String>,
    pub(crate) routine: Option<boots_client::RoutineTrigger>,
    pub(crate) choices: Option<Choices>,
    pub(crate) seq: Option<i64>,
    pub(crate) role: Role,
    pub(crate) text: String,
    pub(crate) images: Vec<ChatImage>,
    pub(crate) reactions: Vec<String>,
    pub(crate) tool_calls: Vec<ToolActivity>,
    dialogue: Option<boots_client::Dialogue>,
    tools_expanded: bool,
}

impl ChatLine {
    fn assistant(seq: Option<i64>) -> Self {
        Self {
            author: None,
            routine: None,
            choices: None,
            seq,
            role: Role::Assistant,
            text: String::new(),
            images: Vec::new(),
            reactions: Vec::new(),
            dialogue: None,
            tool_calls: Vec::new(),
            tools_expanded: false,
        }
    }

    fn apply_delta(&mut self, event: StreamItem) {
        match event {
            StreamItem::DialogueUpdated(d) => self.dialogue = Some(d),
            StreamItem::Question(q) => self.choices = Some(Choices::new(q)),
            StreamItem::TextDelta(text) => self.text.push_str(&text),
            StreamItem::ToolStarted {
                dialogue,
                connector,
                tool,
                summary,
            } => {
                if dialogue.is_some() { self.dialogue = dialogue; }
                self.tool_calls.push(ToolActivity {
                    connector,
                    tool,
                    summary,
                    done: false,
                    ok: true,
                });
            }
            StreamItem::ToolCompleted {
                dialogue,
                connector,
                tool,
                summary,
                ok,
            } => {
                if dialogue.is_some() { self.dialogue = dialogue; }
                let completed = ToolActivity {
                    connector,
                    tool,
                    summary,
                    done: true,
                    ok,
                };
                if let Some(entry) = self.tool_calls.iter_mut().rev().find(|call| {
                    !call.done
                        && call.connector == completed.connector
                        && call.tool == completed.tool
                }) {
                    *entry = completed;
                } else {
                    self.tool_calls.push(completed);
                }
            }
            StreamItem::MessageBreak | StreamItem::TurnCompleted { .. } => unreachable!("handled by the chat session"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResizeSide {
    Left,
    Right,
}

#[derive(Clone, Copy)]
pub(crate) struct ResizeDrag {
    pub(crate) side: ResizeSide,
    pub(crate) start_x: f32,
    pub(crate) start_width: f32,
}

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
    register: bool,
    pairing: bool,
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
    pairing_error: bool,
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
    pub(crate) chat_scroll: ScrollHandle,
    chat_drag: Option<ChatDrag>,
    pub(crate) settings_focus: FocusHandle,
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
    fn new(prefs: UiPrefs, cx: &mut Context<Self>) -> Self {
        let creds = boots_pairing::load_paired().ok().flatten();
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
        let mut app = Self {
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
            url_field: cx.new(|cx| {
                LineInput::new("http://127.0.0.1:8080", "https://your-server.example", cx)
            }),
            code_field: cx.new(LineInput::pairing_code),
            composer_field,
            search_field,
            members: vec![],
            sharing: crate::members_ui::SharingUi::new(cx),
            avatar: "👤".into(),
            phone: None,
            register: false,
            pairing: false,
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
            chat_scroll: ScrollHandle::new(),
            chat_drag: None,
            settings_focus: cx.focus_handle(),
            removal: None,
            unread_bots: Default::default(),
            last_session_by_bot: std::collections::HashMap::new(),
            session_request_seq: 0,
            live_task: None,
            bots_request: 0,
            shape_patch_seq: 0,
            color_patch_seq: 0,
        };

        Self::watch_updates(cx);
        Self::watch_routines(cx);

        if app.creds.is_some() {
            app.start_load_bots(cx);
            app.watch_shared(cx);
            app.fetch_model_settings(cx);
            app.fetch_connectors(cx);
        }
        app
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
        Ok(BootsClient::new(&creds.base_url).with_token(&creds.device_token))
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

    fn on_form_tab(&mut self, _: &FormTab, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_next(cx);
    }

    fn on_form_tab_prev(&mut self, _: &FormTabPrev, window: &mut Window, cx: &mut Context<Self>) {
        window.focus_prev(cx);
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

    fn stop_speaking(&mut self) {
        if let Some((_, mut child)) = self.speech_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn toggle_speak_message(&mut self, idx: usize, text: &str, cx: &mut Context<Self>) {
        self.more_menu_idx = None;
        if let Some((active_idx, mut child)) = self.speech_child.take() {
            let still_running = child.try_wait().ok().flatten().is_none();
            let _ = child.kill();
            let _ = child.wait();
            if active_idx == idx && still_running {
                self.show_toast("Stopped reading", cx);
                cx.notify();
                return;
            }
        }
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        match std::process::Command::new("/usr/bin/say")
            .arg(trimmed)
            .spawn()
        {
            Ok(child) => {
                self.speech_child = Some((idx, child));
                self.show_toast("Reading aloud…", cx);
            }
            Err(e) => {
                self.show_error(format!("Speech unavailable: {e}"), cx);
            }
        }
        cx.notify();
    }

    fn refresh_chat(&mut self) {
        if let (Some(tx), Some(bot_id), Some(session_id)) = (
            &mut self.routines.chat_refresh, self.selected_bot_id.clone(), self.session_id.clone(),
        ) {
            let _ = tx.try_send(boots_client::LiveEvent::Chat { bot_id, session_id, deleted: false });
        }
    }

    fn toggle_message_reaction(&mut self, idx: usize, emoji: &'static str, cx: &mut Context<Self>) {
        self.react_menu_idx = None;
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        let Some(line) = self.messages.get_mut(idx) else {
            return;
        };
        let Some(seq) = line.seq else {
            self.show_toast("Message is still saving…", cx);
            cx.notify();
            return;
        };
        let assistant = line.role == Role::Assistant;
        // Optimistic toggle
        if let Some(pos) = line.reactions.iter().position(|r| r == emoji) {
            line.reactions.remove(pos);
        } else {
            line.reactions.push(emoji.to_string());
        }
        cx.notify();

        let Ok(client) = self.client() else {
            return;
        };
        let request = self.session_request_seq;
        let continuation = self.continuation_token.clone();
        let selection = self.desktop_selection().cloned();
        let route = self.router_selection().cloned();
        let saved = client.clone();
        let sid = session_id.clone();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { saved.toggle_reaction(&sid, seq, emoji).await }).await;
            let turn = this.update(cx, |app, cx| {
                if app.session_request_seq != request || app.session_id.as_ref() != Some(&session_id) {
                    return None;
                }
                let resp = match result {
                    Ok(resp) => resp,
                    Err(error) => {
                        app.refresh_chat();
                        app.show_error(format!("Reaction failed: {error}"), cx);
                        return None;
                    }
                };
                let target = app.messages.iter_mut().find(|m| m.seq == Some(resp.seq))?;
                target.reactions = resp.reactions;
                cx.notify();
                if !assistant || !resp.added || app.streaming || app.needs_provider() || app.continuation_token != continuation {
                    return None;
                }
                let token = continuation?;
                let desktop = selection.is_some();
                let (events, worker) = runtime::reply_events(
                    client, session_id, token, String::new(), vec![], selection, route,
                    Some((seq, emoji.to_owned())),
                );
                app.streaming = true;
                app.desktop_turn = desktop.then_some(worker);
                Some(events)
            });
            let Ok(Some(mut events)) = turn else { return };
            // A reaction can be ignored. Never insert an empty assistant bubble
            // or disturb an unsent draft while waiting for the decision.
            use futures::StreamExt;
            while let Some(event) = events.next().await {
                let token = match event {
                    Ok(StreamItem::TurnCompleted { continuation_token }) => Some(continuation_token),
                    Err(_) => None,
                    _ => continue,
                };
                let _ = this.update(cx, |app, cx| {
                    if app.session_request_seq == request && app.streaming {
                        app.finish_reply();
                        if token.is_some() { app.continuation_token = token; }
                        app.refresh_chat();
                        cx.notify();
                    }
                });
                break;
            }
        })
        .detach();
    }

    fn attach_pasted_image(&mut self, image: Image, cx: &mut Context<Self>) {
        if !matches!(
            image.format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Webp | ImageFormat::Gif
        ) {
            self.show_error("Unsupported image format", cx);
            return;
        }
        let current_images = self
            .attachments
            .iter()
            .filter(|a| matches!(a.kind, AttachmentKind::Image { .. }))
            .count();
        if current_images >= MAX_IMAGES_PER_MESSAGE {
            self.show_error(
                format!("Up to {MAX_IMAGES_PER_MESSAGE} images per message"),
                cx,
            );
            return;
        }
        if image.bytes.len() > MAX_IMAGE_BYTES {
            self.show_error("Image is too large (max 5 MB)", cx);
            return;
        }
        let name = format!("image-{}.{}", current_images + 1, image.format.extension());
        self.attachments
            .push(build_image_attachment(name, image.format, image.bytes));
        self.show_toast("Image attached", cx);
        cx.notify();
    }

    fn attach_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let existing_images = self
            .attachments
            .iter()
            .filter(|a| matches!(a.kind, AttachmentKind::Image { .. }))
            .count();
        cx.spawn(async move |this, cx| {
            let mut added = Vec::new();
            let mut image_count = existing_images;
            let mut skipped_notice: Option<&'static str> = None;
            for path in paths.into_iter().take(5) {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string();
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                if let Some(format) = detect_image_format(&bytes) {
                    if image_count >= MAX_IMAGES_PER_MESSAGE {
                        skipped_notice = Some("Up to 4 images per message");
                        continue;
                    }
                    if bytes.len() > MAX_IMAGE_BYTES {
                        skipped_notice = Some("Image skipped (max 5 MB)");
                        continue;
                    }
                    image_count += 1;
                    added.push(build_image_attachment(name, format, bytes));
                } else if is_image_extension(&path) {
                    skipped_notice = Some("Unsupported or invalid image file");
                } else {
                    let clipped = if bytes.len() > 65_536 {
                        &bytes[..65_536]
                    } else {
                        &bytes
                    };
                    let content = String::from_utf8_lossy(clipped).to_string();
                    added.push(AttachedFile {
                        name,
                        kind: AttachmentKind::Text { content },
                    });
                }
            }
            if !added.is_empty() || skipped_notice.is_some() {
                let count = added.len();
                let added_images = added
                    .iter()
                    .filter(|a| matches!(a.kind, AttachmentKind::Image { .. }))
                    .count();
                let _ = this.update(cx, |app, cx| {
                    app.attachments.extend(added);
                    if count > 0 {
                        let msg = if added_images == count {
                            format!(
                                "Attached {count} image{}",
                                if count == 1 { "" } else { "s" }
                            )
                        } else {
                            format!("Attached {count} file{}", if count == 1 { "" } else { "s" })
                        };
                        app.show_toast(msg, cx);
                    } else if let Some(notice) = skipped_notice {
                        app.show_error(notice, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn prompt_attach_files(&mut self, cx: &mut Context<Self>) {
        self.composer_plus_open = false;
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach images or files".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.attach_paths(paths, cx);
            });
        })
        .detach();
    }

    fn chat_bar(&self) -> crate::scrollbar::Bar {
        crate::scrollbar::Bar::new(&self.chat_scroll, theme::TOOLBAR_HEIGHT)
    }

    fn on_root_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = &self.chat_drag {
            match (drag, event.pressed_button) {
                (ChatDrag::Thumb(grab), Some(MouseButton::Left)) => {
                    self.chat_bar().drag(event.position.y.as_f32(), *grab);
                }
                (ChatDrag::Pan { start, offset }, Some(MouseButton::Middle)) => {
                    let next = (*offset + event.position.y - *start).clamp(-self.chat_scroll.max_offset().y, px(0.));
                    self.chat_scroll.set_offset(point(px(0.), next));
                }
                _ => self.chat_drag = None,
            }
            cx.notify();
            return;
        }
        let Some(drag) = self.resize_drag else {
            return;
        };
        let dx = event.position.x.as_f32() - drag.start_x;
        match drag.side {
            ResizeSide::Left => {
                self.prefs.sidebar_width =
                    (drag.start_width + dx).clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
            }
            ResizeSide::Right => {
                self.prefs.right_rail_width =
                    (drag.start_width - dx).clamp(MIN_RIGHT_RAIL_WIDTH, MAX_RIGHT_RAIL_WIDTH);
            }
        }
        cx.notify();
    }

    fn on_root_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.resize_drag.take().is_some() {
            self.prefs.save();
            cx.notify();
        }
    }

    // -----------------------------------------------------------------------
    // Backend loaders & actions
    // -----------------------------------------------------------------------

    pub(crate) fn start_load_bots(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        self.bots_request += 1;
        let request = self.bots_request;
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        cx.spawn(async move |this, cx| {
            let bots_res = runtime::run({
                let c = client.clone();
                async move { c.list_bots().await }
            })
            .await;
            let all_sessions_len = runtime::run(async move { client.list_sessions(None).await })
                .await
                .map(|v| v.len())
                .unwrap_or(0);
            match bots_res {
                Ok(bots) => {
                    let _ = this.update(cx, |app, cx| {
                        if request != app.bots_request
                            || app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref()
                        {
                            return;
                        }
                        app.bots = bots;
                        app.sync_groups();
                        app.load_members(cx);
                        app.all_sessions_count = all_sessions_len;
                        let valid = app
                            .selected_bot_id
                            .as_deref()
                            .is_some_and(|id| app.bots.iter().any(|b| b.id == id));
                        if !valid {
                            if matches!(app.overlay, Overlay::Bot(_)) {
                                app.overlay = Overlay::None;
                            }
                            app.session_id = None;
                            app.continuation_token = None;
                            app.messages.clear();
                            app.sessions.clear();
                            app.reset_memory(cx);
                            app.reply_preview = None;
                            app.attachments.clear();
                            app.composer_field.update(cx, |f, cx| f.clear(cx));
                            app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                        }
                        app.refresh_computer(cx);
                        app.status_line = "Ready.".into();
                        // Reloading permissions must not discard a draft on the settings tab.
                        if !matches!(app.overlay, Overlay::Bot(_)) {
                            app.sync_edit_fields_from_selected_bot(cx);
                        }
                        app.sync_composer_theme(cx);
                        if let Some(id) = app.selected_bot_id.clone() {
                            app.load_sessions_for_bot(&id, app.session_id.is_none(), cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Failed to load bots: {e}").into();
                        app.show_error(format!("Failed to load bots: {e}"), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn load_sessions_for_bot(
        &mut self,
        bot_id: &str,
        auto_open_latest: bool,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = bot_id.to_string();
        let req_seq = self.session_request_seq;
        cx.spawn(async move |this, cx| {
            let id = bot_id.clone();
            match runtime::run(async move { client.list_sessions(Some(&id)).await }).await {
                Ok(sessions) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.selected_bot_id.as_deref() != Some(bot_id.as_str()) {
                            return;
                        }
                        if auto_open_latest && app.session_request_seq != req_seq {
                            return;
                        }
                        let remembered_id = app
                            .last_session_by_bot
                            .get(&bot_id)
                            .filter(|rid| sessions.iter().any(|s| &s.id == *rid))
                            .cloned();
                        let latest_non_empty = sessions
                            .iter()
                            .find(|s| s.message_count > 0)
                            .map(|s| s.id.clone());
                        let fallback_id = sessions.first().map(|s| s.id.clone());
                        let target_id = remembered_id.or(latest_non_empty).or(fallback_id);
                        app.sessions = sessions;
                        if auto_open_latest {
                            if let Some(sid) = target_id {
                                app.open_existing_session(&sid, cx);
                            } else {
                                app.create_new_session_for_bot(&bot_id, cx);
                            }
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.selected_bot_id.as_deref() != Some(bot_id.as_str()) {
                            return;
                        }
                        if auto_open_latest && app.session_request_seq != req_seq {
                            return;
                        }
                        app.status_line = format!("Failed to load chats: {e}").into();
                        app.show_error(format!("Failed to load chats: {e}"), cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn apply_messages(&mut self, resp: boots_client::SessionMessagesResponse) {
        let same_chat = self.session_id.as_ref() == Some(&resp.session_id);
        self.turn_motion = None;
        self.has_older = resp.has_more;
        let mut previous: std::collections::HashMap<_, _> = std::mem::take(&mut self.messages)
            .into_iter()
            .filter_map(|line| Some((line.seq?, line)))
            .collect();
        self.session_id = Some(resp.session_id);
        self.continuation_token = Some(resp.continuation_token);
        self.messages = resp
            .messages
            .into_iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .map(|m| {
                let role = if m.role == "user" { Role::User } else { Role::Assistant };
                // Preserve local choices, expanded tool details and decoded images on live updates.
                if same_chat && let Some(mut line) = previous.remove(&m.seq)
                    && line.role == role && line.text == m.content {
                    line.author = m.author;
                    line.routine = m.routine;
                    line.reactions = m.reactions;
                    return line;
                }
                ChatLine {
                    author: m.author,
                    routine: m.routine,
                    choices: m.question.map(Choices::new),
                    seq: Some(m.seq),
                    role,
                    text: m.content,
                    images: chat_images_from_records(m.images),
                    reactions: m.reactions,
                    dialogue: m.bot_exchange.as_ref().and_then(|e| e.transcript(m.created_at)),
                    tool_calls: m.tool_results.into_iter().map(|result| ToolActivity {
                        connector: result.connector,
                        tool: result.tool,
                        summary: result.summary,
                        done: true,
                        ok: result.ok,
                    }).chain(m.bot_exchange.into_iter().map(|exchange| ToolActivity {
                        connector: exchange.route,
                        tool: "message_bot".into(),
                        summary: exchange.summary,
                        done: true,
                        ok: exchange.ok,
                    })).collect(),
                    tools_expanded: false,
                }
            })
            .collect();
        // Refresh the preview when a new remote answer arrives.
        if let Some(bot) = self.bots.iter_mut().find(|b| Some(&b.id) == self.selected_bot_id.as_ref())
            && (same_chat || bot.last_reply_preview.is_none())
            && let Some(line) = self.messages.iter().rev().find(|line| {
                line.role == Role::Assistant && !line.text.trim().is_empty()
            })
        {
            bot.last_reply_preview = Some(theme::truncate_preview(&line.text, 100));
        }
    }

    fn message_limit(&self) -> usize {
        // A live update must not hide messages the user has already loaded.
        self.messages.len().max(MESSAGE_PAGE)
    }

    fn load_older_messages(&mut self, cx: &mut Context<Self>) {
        let (Ok(client), Some(session)) = (self.client(), self.session_id.clone()) else {
            return;
        };
        if self.streaming {
            return;
        }
        let limit = self.messages.len() + MESSAGE_PAGE;
        let request = self.session_request_seq;
        let first = self.messages.first().and_then(|line| line.seq);
        cx.spawn(async move |this, cx| {
            let page = runtime::run(async move { client.list_messages(&session, limit).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.streaming || app.session_request_seq != request {
                    return;
                }
                match page {
                    Ok(page) => {
                        app.apply_messages(page);
                        app.react_menu_idx = None;
                        app.more_menu_idx = None;
                        // Keep the message the user was reading in place.
                        if let Some(row) = app.messages.iter().position(|line| line.seq == first) {
                            let header = 1 + usize::from(app.has_older);
                            app.chat_scroll.scroll_to_top_of_item(row + header);
                        }
                    }
                    Err(e) => app.show_error(format!("Failed to load messages: {e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn stop_server_reply(&mut self, cx: &mut Context<Self>) {
        let (Ok(client), Some(session)) = (self.client(), self.session_id.clone()) else {
            return;
        };
        // The stream then ends normally with the text written so far.
        cx.spawn(async move |this, cx| {
            if let Err(e) = runtime::run(async move { client.stop_reply(&session).await }).await {
                let _ = this.update(cx, |app, cx| {
                    if app.streaming {
                        app.show_error(format!("Could not stop the reply: {e}"), cx);
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn open_existing_session(&mut self, session_id: &str, cx: &mut Context<Self>) {
        if self.streaming {
            self.show_toast("Wait for current reply to finish", cx);
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.session_request_seq = self.session_request_seq.wrapping_add(1);
        let req_seq = self.session_request_seq;
        let expected_bot_id = self.selected_bot_id.clone();
        let sid = session_id.to_string();
        cx.spawn(async move |this, cx| {
            match runtime::run(async move { client.list_messages(&sid, MESSAGE_PAGE).await }).await {
                Ok(resp) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id != expected_bot_id
                        {
                            return;
                        }
                        if let Some(bid) = expected_bot_id {
                            app.last_session_by_bot.insert(bid, resp.session_id.clone());
                        }
                        app.apply_messages(resp);
                        app.react_menu_idx = None;
                        app.more_menu_idx = None;
                        app.reply_preview = None;
                        app.status_line = "Ready.".into();
                        app.chat_scroll.scroll_to_bottom();
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id != expected_bot_id
                        {
                            return;
                        }
                        app.show_error(format!("Failed to load messages: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn create_new_session_for_bot(&mut self, bot_id: &str, cx: &mut Context<Self>) {
        if self.streaming {
            self.show_toast("Wait for current reply to finish", cx);
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.session_request_seq = self.session_request_seq.wrapping_add(1);
        let req_seq = self.session_request_seq;
        let bot_id = bot_id.to_string();
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.create_session(&bot_id)) {
                Ok(session) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id.as_deref() != Some(bot_id.as_str())
                        {
                            return;
                        }
                        app.last_session_by_bot
                            .insert(bot_id.clone(), session.session_id.clone());
                        app.session_id = Some(session.session_id.clone());
                        app.continuation_token = Some(session.continuation_token.clone());
                        app.messages.clear();
                        app.status_line = "Ready.".into();
                        app.load_sessions_for_bot(&bot_id, false, cx);
                        app.all_sessions_count = app.all_sessions_count.saturating_add(1);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.streaming
                            || app.session_request_seq != req_seq
                            || app.selected_bot_id.as_deref() != Some(bot_id.as_str())
                        {
                            return;
                        }
                        app.status_line = format!("Session error: {e}").into();
                        app.show_error(format!("Session error: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn delete_session_by_id(&mut self, session_id: String, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = self.selected_bot_id.clone();
        let was_active = self.session_id.as_deref() == Some(session_id.as_str());
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.delete_session(&session_id)) {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.sessions.retain(|s| s.id != session_id);
                        app.last_session_by_bot.retain(|_, v| v != &session_id);
                        app.all_sessions_count = app.all_sessions_count.saturating_sub(1);
                        if was_active {
                            app.session_request_seq = app.session_request_seq.wrapping_add(1);
                            app.finish_reply();
                            app.session_id = None;
                            app.continuation_token = None;
                            app.messages.clear();
                            if let Some(next_id) = app
                                .sessions
                                .iter()
                                .find(|s| s.message_count > 0)
                                .or_else(|| app.sessions.first())
                                .map(|s| s.id.clone())
                            {
                                app.open_existing_session(&next_id, cx);
                            } else if let Some(bot_id) = app.selected_bot_id.clone() {
                                app.create_new_session_for_bot(&bot_id, cx);
                            }
                        }
                        app.show_toast("Chat deleted", cx);
                        cx.notify();
                    });
                    if let Some(id) = bot_id
                        && let Ok(updated) = runtime::run(async move { client.get_bot(&id).await }).await
                    {
                        let _ = this.update(cx, |app, cx| {
                            if let Some(bot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                                bot.last_reply_preview = updated.last_reply_preview;
                                cx.notify();
                            }
                        });
                    }
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("Delete failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    fn pair(&mut self, cx: &mut Context<Self>) {
        if self.pairing {
            return;
        }
        let url = self.url_field.read(cx).text().trim().to_string();
        let code = self.code_field.read(cx).text().to_string();
        let register = self.register;
        self.pairing_error = url.is_empty() || (!register && code.trim().len() < 4);
        if self.pairing_error {
            self.status_line = if register {
                "Enter the server address."
            } else {
                "Enter the server address and an invitation or device code."
            }
            .into();
            cx.notify();
            return;
        }
        self.pairing = true;
        self.status_line = if register {
            "Creating account…"
        } else {
            "Connecting…"
        }
        .into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                let code = if register {
                    BootsClient::new(&url).register(&code).await?.code
                } else {
                    code
                };
                boots_pairing::pair_with_code(&url, &code).await
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                app.pairing = false;
                match result {
                    Ok(creds) => {
                        app.creds = Some(creds);
                        app.watch_shared(cx);
                        app.screen = Screen::Main;
                        app.register = false;
                        app.code_field.update(cx, |f, cx| f.clear(cx));
                        app.status_line = "Paired. Loading bots…".into();
                        app.start_load_bots(cx);
                        app.refresh_routines(cx);
                        app.fetch_model_settings(cx);
                        app.fetch_connectors(cx);
                    }
                    Err(e) => {
                        app.pairing_error = true;
                        app.status_line = e.to_string().into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn sign_out(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = boots_pairing::clear_paired() {
            self.show_error(format!("Failed to clear credentials: {e}"), cx);
            return;
        }
        self.stop_speaking();
        self.finish_reply();
        self.live_task = None;
        self.removal = None;
        self.prefs.last_provider_bot = None;
        self.prefs.server_defaults.clear();
        self.prefs.providers.clear();
        self.prefs.routes.clear();
        self.prefs.phone_providers.clear();
        self.provider_settings = crate::providers_ui::ProviderSettings::new(cx);
        self.prefs.save();
        self.close_desktop(cx);
        self.photo = None;
        self.creds = None;
        self.phone = None;
        self.routines.reset();
        self.instructions_seq += 1;
        self.instructions_state = InstructionsState::Idle;
        self.instructions_field.update(cx, |field, cx| field.clear(cx));
        self.bots.clear();
        self.members.clear();
        self.updates.dismissed_server = None;
        self.runner_ui = Default::default();
        self.computer = Default::default();
        self.sharing = crate::members_ui::SharingUi::new(cx);
        self.avatar = "👤".into();
        self.sessions.clear();
        self.messages.clear();
        self.selected_bot_id = None;
        self.session_id = None;
        self.continuation_token = None;
        self.last_session_by_bot.clear();
        self.session_request_seq = self.session_request_seq.wrapping_add(1);
        self.settings_view = None;
        self.reset_memory(cx);
        self.vault = None;
        self.unread_bots.clear();
        self.connectors.clear();
        self.connector_catalog.clear();
        self.google_oauth_status = None;
        self.connector_override_google_oauth = false;
        self.connector_fetch = None;
        self.connector_error = None;
        self.close_connector_form(cx);
        self.overlay = Overlay::None;
        self.bot_profile_open = false;
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.reply_preview = None;
        self.attachments.clear();
        self.react_menu_idx = None;
        self.more_menu_idx = None;
        self.presence = Presence::default();
        self.screen = Screen::Pairing;
        self.status_line = "Signed out. Enter your server URL and a pairing code.".into();
        cx.notify();
    }

    fn show_bot_menu(&mut self, id: String, event: &gpui::MouseDownEvent, cx: &mut Context<Self>) {
        self.prepare_modal();
        self.group_menu_open = false;
        self.bot_menu = Some(Layer::Bot(id, event.position));
        cx.stop_propagation();
        cx.notify();
    }

    fn bot_action(&mut self, bot_id: String, action: BotAction, cx: &mut Context<Self>) {
        self.bot_menu = None;
        cx.notify();
        if !self.bots.iter().any(|bot| bot.id == bot_id) {
            return;
        }
        if action == BotAction::TogglePin {
            self.toggle_pin_bot(bot_id, cx);
            return;
        }
        if self.streaming {
            self.show_toast("Wait for current reply to finish", cx);
            return;
        }
        self.prepare_modal();
        let switching = self.selected_bot_id.as_ref() != Some(&bot_id);
        if switching {
            if let (Some(prev_bot), Some(prev_sid)) = (&self.selected_bot_id, &self.session_id) {
                self.last_session_by_bot
                    .insert(prev_bot.clone(), prev_sid.clone());
            }
            self.stop_speaking();
            self.selected_bot_id = Some(bot_id.clone());
            self.refresh_computer(cx);
            self.messages.clear();
            self.sessions.clear();
            self.session_id = None;
            self.continuation_token = None;
            self.reply_preview = None;
            self.attachments.clear();
            self.sync_edit_fields_from_selected_bot(cx);
            self.sync_composer_theme(cx);
            self.fetch_connectors(cx);
        }

        self.bot_profile_open = false;
        if action == BotAction::NewChat {
            self.create_new_session_for_bot(&bot_id, cx);
        } else if self.session_id.is_none() {
            self.session_request_seq = self.session_request_seq.wrapping_add(1);
            self.load_sessions_for_bot(&bot_id, true, cx);
        }
    }

    fn assign_group(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        let layout = self.groups_mut();
        if !layout.groups.iter().any(|g| g.name == name)
            && let Err(message) = layout.edit("", Some(name))
        {
            self.show_error(message, cx);
            return;
        }
        if layout.group_of(id).is_some_and(|group| group.name != name) {
            layout.move_bot(id, name, usize::MAX);
        }
        self.prefs.save();
        self.bot_menu = None;
        cx.notify();
    }

    fn group_picker(&self, id: &str, cx: &Context<Self>) -> impl IntoElement {
        let layout = self.groups();
        let groups = layout.groups.iter().filter(|g| !g.name.is_empty()).map(|g| g.name.clone());
        let current = layout.group_of(id).filter(|g| !g.name.is_empty()).map(|g| &g.name);
        let target = id.to_owned();
        let submit_id = id.to_owned();
        let options = div().flex().flex_col().gap(px(6.))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    let name = this.group_field.read(cx).text();
                    if !name.trim().is_empty() {
                        this.assign_group(&submit_id, &name, cx);
                    }
                }
            }))
            .child(div().id("group-options").max_h(px(180.)).overflow_y_scroll()
                .children(groups.enumerate().map(|(index, name)| {
                    let target = id.to_owned();
                    let active = current == Some(&name);
                    div().id(("group-option", index)).h(px(32.)).px(px(10.))
                        .rounded(theme::radius_md()).flex().items_center().justify_between()
                        .text_size(px(14.)).text_color(theme::text_primary())
                        .cursor_pointer().hover(|s| s.bg(theme::hover_strong()))
                        .child(div().min_w_0().truncate().child(name.clone()))
                        .when(active, |row| row.child(icons::icon(icons::IconName::Check, 14., theme::text_secondary())))
                        .on_click(cx.listener(move |this, _, _, cx| this.assign_group(&target, &name, cx)))
                })))
            .when(current.is_some(), |col| {
                let target = id.to_owned();
                col.child(crate::widgets::popover_menu_item(
                    "remove-group", icons::IconName::X, "Remove from group", false,
                    cx.listener(move |this, _, _, cx| this.assign_group(&target, "", cx)),
                ))
            })
            .child(line_input::labeled_field("New group", self.group_field.clone()))
            .child(div().flex().justify_between().p(px(4.))
                .child(compact_button("group-back", "Back", None, true,
                    cx.listener(|this, _, _, cx| {
                        this.group_menu_open = false;
                        cx.notify();
                    })))
                .child(compact_button("create-group", "Create group", Some(self.effective_accent()), true,
                    cx.listener(move |this, _, _, cx| {
                        let name = this.group_field.read(cx).text();
                        if !name.trim().is_empty() {
                            this.assign_group(&target, &name, cx);
                        }
                    }))));
        crate::motion::reveal("group-picker", options)
    }

    fn edit_group(&mut self, old: &str, new: Option<&str>, cx: &mut Context<Self>) {
        if let Err(message) = self.groups_mut().edit(old, new) {
            self.show_error(message, cx);
            return;
        }
        if old.is_empty() {
            self.search_field.update(cx, |field, cx| field.clear(cx));
            self.scroll_to_group(new.unwrap_or_default().trim());
        }
        self.prefs.save();
        self.bot_menu = None;
        cx.notify();
    }

    fn render_bot_menu(
        &self,
        layer: &Layer,
        frame: Frame,
        cx: &Context<Self>,
    ) -> Option<gpui::AnyElement> {
        use icons::IconName;
        if let Layer::Group(name, position) = layer {
            let submit_name = name.clone();
            let creating = name.is_empty();
            let old = name.clone();
            let remove = name.clone();
            let editor = div().id("edit-group").occlude().w(px(272.)).p(px(12.))
                .rounded(theme::radius_card()).bg(theme::popover_bg()).shadow_lg()
                .border_1().border_color(theme::composer_border())
                .flex().flex_col().gap(px(10.))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.bot_menu = None;
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == "enter" {
                        cx.stop_propagation();
                        let name = this.group_field.read(cx).text();
                        this.edit_group(&submit_name, Some(&name), cx);
                    }
                }))
                .child(line_input::labeled_field(if creating { "New group" } else { "Group name" }, self.group_field.clone()))
                .child(div().flex().items_center().justify_between()
                    .when(!creating, |row| row.child(div().w(px(124.)).child(crate::widgets::popover_menu_item(
                        "delete-group", IconName::FolderMinus, "Ungroup", true,
                        cx.listener(move |this, _, _, cx| this.edit_group(&remove, None, cx)),
                    ))))
                    .when(creating, |row| row.child(compact_button("group-cancel", "Cancel", None, true,
                        cx.listener(|this, _, _, cx| { this.bot_menu = None; cx.notify(); }))))
                    .child(compact_button("rename-group", if creating { "Create group" } else { "Rename" }, Some(self.effective_accent()), true,
                        cx.listener(move |this, _, _, cx| {
                            let name = this.group_field.read(cx).text();
                            this.edit_group(&old, Some(&name), cx);
                        }))));
            return Some(gpui::anchored().position(*position).snap_to_window_with_margin(px(8.))
                .child(frame.surface(editor)).into_any_element());
        }
        let Layer::Bot(id, position) = layer else {
            return None;
        };
        let bot = self.bots.iter().find(|bot| &bot.id == id)?;
        let pinned = self.prefs.pinned_bot_ids.contains(id);
        let items = [
            ("bot-open", IconName::Message, "Open chat", BotAction::Open),
            (
                "bot-new",
                IconName::MessagePlus,
                "New chat",
                BotAction::NewChat,
            ),
            ("bot-memory", IconName::Brain, "Memory", BotAction::Memory),
            ("bot-vault", IconName::Key, "Vault", BotAction::Vault),
            (
                "bot-edit",
                IconName::Settings,
                "Bot settings",
                BotAction::Edit,
            ),
            (
                "bot-share",
                IconName::Share,
                if bot.owned { "Share bot" } else { "Bot access" },
                BotAction::Share,
            ),
            ("bot-group", IconName::Folder, "Move to group…", BotAction::Group),
            (
                "bot-pin",
                IconName::Pin,
                if pinned { "Unpin" } else { "Pin" },
                BotAction::TogglePin,
            ),
            ("bot-menu-archive", IconName::Archive, "Archive bot", BotAction::Archive),
            ("bot-menu-delete", IconName::Trash, "Delete bot", BotAction::Delete),
        ];
        let menu = div()
            .id("bot-context-menu")
            .occlude()
            .w(px(if self.group_menu_open { 248. } else { 196. }))
            .p(px(6.))
            .rounded(theme::radius_card())
            .bg(theme::popover_bg())
            .border_1()
            .border_color(theme::composer_border())
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.bot_menu = None;
                cx.notify();
            }))
            .child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .truncate()
                    .text_size(px(theme::CAPTION))
                    .text_color(theme::text_secondary())
                    .child(bot.name.clone()),
            )
            .when(self.group_menu_open, |menu| menu.child(self.group_picker(id, cx)))
            .when(!self.group_menu_open, |menu| menu.children(
                items
                    .into_iter()
                    .filter(|(_, _, _, action)| *action != BotAction::Vault || (bot.owned && !bot.shared))
                    .filter(|(_, _, _, action)| bot.owned || !matches!(action, BotAction::Edit | BotAction::Archive | BotAction::Delete))
                    .map(|(key, icon, label, action)| {
                        let target = id.clone();
                        crate::widgets::popover_menu_item(
                            key,
                            icon,
                            label,
                            action == BotAction::Delete,
                            cx.listener(move |this, _, window, cx| match action {
                                BotAction::Group => {
                                    this.group_menu_open = true;
                                    this.group_field.update(cx, |field, cx| field.clear(cx));
                                    window.focus(&this.group_field.read(cx).focus_handle(cx), cx);
                                    cx.notify();
                                }
                                BotAction::Archive | BotAction::Delete => {
                                    this.confirm_remove_bot(target.clone(), action == BotAction::Delete, window, cx);
                                }
                                BotAction::Vault => this.open_vault(target.clone(), None, window, cx),
                                BotAction::Memory => this.open_memory(target.clone(), window, cx),
                                BotAction::Edit | BotAction::Share => {
                                    this.bot_action(target.clone(), BotAction::Open, cx);
                                    if this.selected_bot_id.as_ref() == Some(&target)
                                        && !this.streaming
                                    {
                                        let tab = if action == BotAction::Share {
                                            BotTab::Sharing
                                        } else {
                                            BotTab::Settings
                                        };
                                        this.open_bot_dialog(tab, window, cx);
                                    }
                                }
                                _ => this.bot_action(target.clone(), action, cx),
                            }),
                        )
                    }),
            ));
        Some(
            gpui::anchored()
                .position(*position)
                .snap_to_window_with_margin(px(8.))
                .child(frame.surface(menu))
                .into_any_element(),
        )
    }

    pub(crate) fn toggle_pin_bot(&mut self, bot_id: String, cx: &mut Context<Self>) {
        if let Some(pos) = self
            .prefs
            .pinned_bot_ids
            .iter()
            .position(|id| id == &bot_id)
        {
            self.prefs.pinned_bot_ids.remove(pos);
            self.show_toast("Bot unpinned", cx);
        } else {
            self.prefs.pinned_bot_ids.push(bot_id);
            self.show_toast("Bot pinned", cx);
        }
        self.prefs.save();
        cx.notify();
    }

    pub(crate) fn open_create_bot_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.create_name_field.update(cx, |f, cx| f.clear(cx));
        self.create_instructions_field
            .update(cx, |f, cx| f.clear(cx));
        self.create_shape = BlobShape::named("drop");
        self.create_color_hex = DEFAULT_BOT_COLOR;
        self.overlay = Overlay::CreateBot;
        window.focus(&self.create_name_field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    pub(crate) fn submit_create_bot(&mut self, cx: &mut Context<Self>) {
        if self.creating_bot {
            return;
        }
        let name = self.create_name_field.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.show_error("Enter a name for your bot", cx);
            return;
        }
        let instructions_raw = self
            .create_instructions_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        let req = CreateBotRequest {
            name,
            instructions: (!instructions_raw.is_empty()).then_some(instructions_raw),
            accent_color: Some(self.create_color_hex.to_string()),
            avatar_shape: Some(self.create_shape.as_slug().to_string()),
            ..Default::default()
        };
        let Ok(client) = self.client() else {
            return;
        };
        self.creating_bot = true;
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::run(async move { client.create_bot(&req).await }).await {
                Ok(bot) => {
                    let _ = this.update(cx, |app, cx| {
                        let new_id = bot.id.clone();
                        let new_name = bot.name.clone();
                        if !app.bots.iter().any(|b| b.id == new_id) { app.bots.push(bot); }
                        app.sync_groups();
                        app.creating_bot = false;
                        if app.overlay == Overlay::CreateBot && !app.streaming {
                            app.overlay = Overlay::None;
                            app.bot_action(new_id, BotAction::Open, cx);
                        } else {
                            app.unread_bots.insert(new_id);
                        }
                        app.show_toast(format!("Created {new_name}"), cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.creating_bot = false;
                        app.show_error(format!("Create bot failed: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn sync_edit_fields_from_selected_bot(&mut self, cx: &mut Context<Self>) {
        let Some(bot) = self.selected_bot().cloned() else {
            return;
        };
        let idx = self.selected_bot_index();
        self.edit_name_field
            .update(cx, |f, cx| f.set_content(bot.name.clone(), cx));
        self.edit_instructions_field
            .update(cx, |f, cx| f.set_content(bot.instructions.clone(), cx));
        self.edit_chat_model_field.update(cx, |f, cx| {
            f.set_content(bot.chat_model.clone().unwrap_or_default(), cx)
        });
        self.edit_sub_model_field.update(cx, |f, cx| {
            f.set_content(bot.sub_agent_model.clone().unwrap_or_default(), cx)
        });
        self.edit_shape = BlobShape::from_bot(bot.avatar_shape.as_deref(), &bot.id, idx);
        self.edit_color_hex = theme::bot_accent_hex_for_index(idx, bot.accent_color.as_deref());
    }

    pub(crate) fn set_active_bot_shape(&mut self, shape: BlobShape, cx: &mut Context<Self>) {
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let Some(bot_idx) = self.bots.iter().position(|b| b.id == bot_id) else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        let prev_shape = self.bots[bot_idx].avatar_shape.clone();
        let slug = shape.as_slug().to_string();
        self.edit_shape = shape;
        self.bots[bot_idx].avatar_shape = Some(slug.clone());
        self.shape_patch_seq = self.shape_patch_seq.wrapping_add(1);
        let seq = self.shape_patch_seq;
        cx.notify();

        let req = UpdateBotRequest {
            avatar_shape: Some(slug),
            ..Default::default()
        };
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.update_bot(&bot_id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.shape_patch_seq != seq {
                            return;
                        }
                        if updated.avatar_shape.is_none() {
                            if let Some(slot) = app.bots.iter_mut().find(|b| b.id == bot_id) {
                                slot.avatar_shape = prev_shape.clone();
                            }
                            if app.selected_bot_id.as_deref() == Some(bot_id.as_str()) {
                                let idx = app.selected_bot_index();
                                app.edit_shape =
                                    BlobShape::from_bot(prev_shape.as_deref(), &bot_id, idx);
                            }
                            app.show_toast("Restart boots-server to save avatar shape", cx);
                            cx.notify();
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                            slot.avatar_shape = updated.avatar_shape.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(updated.id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_shape = BlobShape::from_bot(
                                updated.avatar_shape.as_deref(),
                                &updated.id,
                                idx,
                            );
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.shape_patch_seq != seq {
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == bot_id) {
                            slot.avatar_shape = prev_shape.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(bot_id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_shape =
                                BlobShape::from_bot(prev_shape.as_deref(), &bot_id, idx);
                        }
                        app.show_error(format!("Failed to save avatar shape: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn set_active_bot_color(&mut self, hex: &'static str, cx: &mut Context<Self>) {
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let Some(bot_idx) = self.bots.iter().position(|b| b.id == bot_id) else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        let prev_color = self.bots[bot_idx].accent_color.clone();
        self.edit_color_hex = hex.to_string();
        self.bots[bot_idx].accent_color = Some(hex.to_string());
        self.color_patch_seq = self.color_patch_seq.wrapping_add(1);
        let seq = self.color_patch_seq;
        self.sync_composer_theme(cx);
        cx.notify();

        let req = UpdateBotRequest {
            accent_color: Some(hex.to_string()),
            ..Default::default()
        };
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.update_bot(&bot_id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.color_patch_seq != seq {
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                            slot.accent_color = updated.accent_color.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(updated.id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_color_hex = theme::bot_accent_hex_for_index(
                                idx,
                                updated.accent_color.as_deref(),
                            );
                            app.sync_composer_theme(cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        if app.color_patch_seq != seq {
                            return;
                        }
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == bot_id) {
                            slot.accent_color = prev_color.clone();
                        }
                        if app.selected_bot_id.as_deref() == Some(bot_id.as_str()) {
                            let idx = app.selected_bot_index();
                            app.edit_color_hex =
                                theme::bot_accent_hex_for_index(idx, prev_color.as_deref());
                            app.sync_composer_theme(cx);
                        }
                        app.show_error(format!("Failed to save color: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn save_active_bot(&mut self, cx: &mut Context<Self>) {
        if self.saving_bot {
            return;
        }
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let name = self.edit_name_field.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.show_error("Bot name cannot be empty", cx);
            return;
        }
        let instructions = self
            .edit_instructions_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        let req = UpdateBotRequest {
            name: Some(name),
            instructions: (!instructions.is_empty()).then_some(instructions),
            chat_model: Some(
                self.edit_chat_model_field
                    .read(cx)
                    .text()
                    .trim()
                    .to_string(),
            ),
            sub_agent_model: Some(self.edit_sub_model_field.read(cx).text().trim().to_string()),
            accent_color: Some(self.edit_color_hex.clone()),
            avatar_shape: Some(self.edit_shape.as_slug().to_string()),
        };
        let Ok(client) = self.client() else {
            return;
        };
        self.saving_bot = true;
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.update_bot(&bot_id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        let shape_missing = updated.avatar_shape.is_none();
                        if let Some(slot) = app.bots.iter_mut().find(|b| b.id == updated.id) {
                            *slot = updated;
                        }
                        app.saving_bot = false;
                        app.sync_edit_fields_from_selected_bot(cx);
                        app.sync_composer_theme(cx);
                        if shape_missing {
                            app.show_toast(
                                "Bot updated (restart boots-server to save avatar shape)",
                                cx,
                            );
                        } else {
                            app.show_toast("Bot updated", cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.saving_bot = false;
                        app.show_error(format!("Update failed: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn confirm_remove_bot(
        &mut self,
        bot_id: String,
        permanent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bot_menu = None;
        cx.notify();
        if self.streaming || self.saving_bot {
            self.show_toast("Wait for the current reply or save to finish", cx);
            return;
        }
        let Some(bot) = self.bots.iter().find(|b| b.id == bot_id && b.owned) else {
            return;
        };
        let focus = cx.focus_handle();
        self.removal = Some(BotRemoval {
            id: bot_id,
            name: bot.name.clone(),
            permanent,
            previous_focus: window.focused(cx),
            focus: focus.clone(),
        });
        window.focus(&focus, cx);
    }

    pub(crate) fn dismiss_removal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.removal.take().and_then(|r| r.previous_focus) {
            window.focus(&previous, cx);
        }
        cx.notify();
    }

    pub(crate) fn remove_confirmed_bot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = &self.removal else { return };
        let bot_id = request.id.clone();
        let permanent = request.permanent;
        let valid = self.bots.iter().any(|b| b.id == bot_id && b.owned && b.name == request.name);
        self.dismiss_removal(window, cx);
        if !valid || self.streaming || self.saving_bot {
            self.show_error("Bot state changed. Please try again.", cx);
            return;
        }
        let Ok(client) = self.client() else {
            self.show_error("Could not connect to the server", cx);
            return;
        };
        let verb = if permanent { "Delete" } else { "Archive" };
        cx.spawn(async move |this, cx| {
            let result = runtime::block_on(async {
                if permanent {
                    client.delete_bot(&bot_id).await
                } else {
                    client.archive_bot(&bot_id).await
                }
            });
            match result {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.bots.retain(|b| b.id != bot_id);
                        app.prefs.pinned_bot_ids.retain(|id| id != &bot_id);
                        if app.prefs.last_provider_bot.as_ref() == Some(&bot_id) {
                            app.prefs.last_provider_bot = None;
                        }
                        app.prefs.server_defaults.remove(&bot_id);
                        app.prefs.providers.remove(&bot_id);
                        app.prefs.routes.remove(&bot_id);
                        app.sync_phone_providers();
                        app.groups_mut().remove(&bot_id);
                        app.prefs.save();
                        app.last_session_by_bot.remove(&bot_id);
                        app.show_toast(if permanent { "Bot deleted" } else { "Bot archived" }, cx);
                        if app.selected_bot_id.as_ref() != Some(&bot_id) {
                            cx.notify();
                            return;
                        }
                        app.bot_profile_open = false;
                        app.overlay = Overlay::None;
                        app.attachments.clear();
                        app.reply_preview = None;
                        app.stop_speaking();
                        app.session_request_seq = app.session_request_seq.wrapping_add(1);
                        app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                        app.refresh_computer(cx);
                        app.messages.clear();
                        app.sessions.clear();
                        app.finish_reply();
                        app.session_id = None;
                        app.continuation_token = None;
                        if let Some(next_id) = app.selected_bot_id.clone() {
                            app.sync_edit_fields_from_selected_bot(cx);
                            app.sync_composer_theme(cx);
                            app.load_sessions_for_bot(&next_id, true, cx);
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("{verb} failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn prepare_modal(&mut self) {
        self.bot_menu = None;
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.react_menu_idx = None;
        self.more_menu_idx = None;
        self.hovered_pinned_bot_id = None;
        self.resize_drag = None;
    }

    pub(crate) fn open_settings(
        &mut self,
        tab: SettingsTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prepare_modal();
        self.display_name_field.update(cx, |f, cx| {
            f.set_content(self.prefs.display_name.clone(), cx)
        });
        self.overlay = Overlay::Settings(tab);
        self.sharing.confirm_registration = false;
        if tab == SettingsTab::Account {
            self.load_members(cx);
        }
        if tab == SettingsTab::Computers {
            self.open_computers(cx);
        }
        if tab == SettingsTab::Models {
            self.refresh_providers(cx);
        }
        if self.instructions_state != InstructionsState::Saving {
            self.instructions_state = InstructionsState::Idle;
            if tab == SettingsTab::Account {
                self.load_instructions(cx);
            }
        }
        window.focus(&self.settings_focus, cx);
        self.fetch_model_settings(cx);
        cx.notify();
    }

    pub(crate) fn open_bot_profile(&mut self, cx: &mut Context<Self>) {
        self.profile_menu_open = false;
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.sync_edit_fields_from_selected_bot(cx);
        self.bot_profile_open = true;
        self.bot_profile_tab = BotProfileTab::Overview;
        self.fetch_connectors(cx);
        if let Some(id) = self.selected_bot_id.clone() {
            self.load_sessions_for_bot(&id, false, cx);
        }
        cx.notify();
    }

    pub(crate) fn fetch_model_settings(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(
            async move |this, cx| match runtime::run(async move { client.get_model_settings().await }).await {
                Ok(view) => {
                    let chat = view.global.chat_model.clone().unwrap_or_default();
                    let sub = view.global.sub_agent_model.clone().unwrap_or_default();
                    let _ = this.update(cx, |app, cx| {
                        app.settings_chat_field
                            .update(cx, |field, cx| field.set_content(chat, cx));
                        app.settings_sub_field
                            .update(cx, |field, cx| field.set_content(sub, cx));
                        app.settings_view = Some(view);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.status_line = format!("Settings load failed: {e}").into();
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn save_model_settings(&mut self, cx: &mut Context<Self>) {
        let Some(mut view) = self.settings_view.clone() else {
            return;
        };
        let chat = self.settings_chat_field.read(cx).text().trim().to_string();
        let sub = self.settings_sub_field.read(cx).text().trim().to_string();
        view.global.chat_model = (!chat.is_empty()).then_some(chat);
        view.global.sub_agent_model = (!sub.is_empty()).then_some(sub);
        let patch = view.global;
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.patch_model_settings(patch)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        app.settings_view = Some(updated);
                        app.show_toast("Model settings saved", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_error(format!("Save failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_one_model_for_all(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.settings_view.as_mut() {
            view.global.use_one_model_for_all = !view.global.use_one_model_for_all;
            cx.notify();
        }
    }

    pub(crate) fn check_server_health(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        self.health_status = Some("Checking…".into());
        cx.notify();
        cx.spawn(
            async move |this, cx| match runtime::block_on(client.health()) {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.health_status = Some("Online".into());
                        app.show_toast("Connected", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.health_status = Some(format!("Offline: {e}").into());
                        app.show_error(format!("Couldn't reach server: {e}"), cx);
                        cx.notify();
                    });
                }
            },
        )
        .detach();
    }

    pub(crate) fn load_instructions(&mut self, cx: &mut Context<Self>) {
        if !matches!(
            self.instructions_state,
            InstructionsState::Idle | InstructionsState::Failed
        ) {
            return;
        }
        let Ok(client) = self.client() else { return };
        self.instructions_state = InstructionsState::Loading;
        self.instructions_seq += 1;
        let seq = self.instructions_seq;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { client.get_custom_instructions().await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.instructions_seq != seq
                    || app.instructions_state != InstructionsState::Loading
                {
                    return;
                }
                match result {
                    Ok(text) => {
                        app.instructions_field
                            .update(cx, |field, cx| field.set_content(text, cx));
                        app.instructions_state = InstructionsState::Ready;
                    }
                    Err(_) => app.instructions_state = InstructionsState::Failed,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_instructions(&mut self, cx: &mut Context<Self>) {
        if self.instructions_state != InstructionsState::Ready {
            return;
        }
        let Ok(client) = self.client() else { return };
        let text = self.instructions_field.read(cx).text();
        let cleared = text.trim().is_empty();
        let seq = self.instructions_seq;
        self.instructions_state = InstructionsState::Saving;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result =
                runtime::run(async move { client.save_custom_instructions(&text).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.instructions_seq != seq {
                    return;
                }
                app.instructions_state = InstructionsState::Ready;
                match result {
                    Ok(()) if cleared => app.show_toast("Custom instructions cleared", cx),
                    Ok(()) => app.show_toast("Custom instructions saved", cx),
                    Err(_) => app.show_error("Couldn’t save custom instructions. Try again.", cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_display_name(&mut self, cx: &mut Context<Self>) {
        let name = self.display_name_field.read(cx).text().trim().to_string();
        if name.is_empty() {
            self.show_error("Display name cannot be empty", cx);
            return;
        }
        self.update_members(
            None,
            serde_json::json!({"name":name,"avatar":self.avatar}),
            cx,
        );
    }

    pub(crate) fn chat_at_bottom(&self) -> bool {
        self.chat_scroll.max_offset().y + self.chat_scroll.offset().y <= px(2.)
    }

    fn pending_choices(&self) -> Option<&Choices> {
        self.messages.last()?.choices.as_ref()
    }

    fn finish_reply(&mut self) {
        self.streaming = false;
        if let Some(worker) = self.desktop_turn.take() {
            worker.abort();
        }
    }

    pub(crate) fn send_message(&mut self, cx: &mut Context<Self>) {
        if self.streaming || self.overlay != Overlay::None || self.photo.is_some() {
            return;
        }
        let raw_text = self.composer_field.read(cx).text().trim().to_string();
        let raw_text = match self.pending_choices() {
            Some(q) => q.answer(&raw_text),
            None => raw_text,
        };
        if raw_text.is_empty() && self.attachments.is_empty() {
            return;
        }
        let Some(session_id) = self.session_id.clone() else {
            self.show_toast("Still connecting…", cx);
            return;
        };
        let Some(continuation) = self.continuation_token.clone() else {
            self.show_toast("Start a new chat to continue", cx);
            return;
        };
        let Ok(client) = self.client() else {
            self.show_error("Not connected", cx);
            return;
        };
        let request = self.session_request_seq;
        let selection = self.desktop_selection().cloned();
        if let Some(selection) = &selection {
            if selection.provider == crate::providers::Provider::Antigravity
                && self.attachments.iter().any(|a| matches!(a.kind, AttachmentKind::Image { .. }))
            {
                self.show_error("Antigravity supports text only. Remove images or switch provider.", cx);
                return;
            }
        }
        let desktop = selection.is_some();
        let route = self.router_selection().cloned();
        if self.needs_provider() {
            if !self.provider_settings.picker.open {
                self.toggle_picker(cx);
            }
            let hint = if self.selected_bot().is_some_and(|bot| bot.shared) {
                "Choose an available model for this shared chat."
            } else {
                "Choose a model or add a provider in Provider settings."
            };
            self.show_toast(hint, cx);
            return;
        }
        self.remember_provider();
        let mut retry_files = Some(self.attachments.clone());
        let mut payload = String::new();
        if let Some(quote) = self.reply_preview.take() {
            let short = theme::truncate_preview(&quote, 220);
            payload.push_str(&format!("> {short}\n\n"));
        }
        let mut outgoing_images: Vec<MessageImage> = Vec::new();
        let mut local_images: Vec<ChatImage> = Vec::new();
        for file in self.attachments.drain(..) {
            match file.kind {
                AttachmentKind::Text { content } => {
                    payload.push_str(&format!("[File: {}]\n```\n{}\n```\n\n", file.name, content));
                }
                AttachmentKind::Image {
                    mime_type,
                    data_base64,
                    preview,
                } => {
                    outgoing_images.push(MessageImage {
                        name: file.name.clone(),
                        mime_type,
                        data_base64,
                    });
                    local_images.push(ChatImage { preview });
                }
            }
        }
        if !raw_text.is_empty() {
            payload.push_str(&raw_text);
        }
        let text = {
            let t = payload.trim().to_string();
            if t.is_empty() && !outgoing_images.is_empty() {
                PLACEHOLDER_IMAGE_TEXT.to_string()
            } else {
                t
            }
        };

        let next_seq = self
            .messages
            .iter()
            .filter_map(|m| m.seq)
            .max()
            .unwrap_or(0)
            + 1;

        self.composer_field.update(cx, |field, cx| field.clear(cx));
        self.composer_plus_open = false;
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.react_menu_idx = None;
        self.more_menu_idx = None;
        self.sync_composer_theme(cx);
        self.messages.push(ChatLine {
            author: self.members.iter().find(|m| m.me).map(|m| m.label()),
            routine: None,
            choices: None,
            seq: Some(next_seq),
            role: Role::User,
            text: text.clone(),
            images: local_images,
            reactions: Vec::new(),
            dialogue: None,
            tool_calls: Vec::new(),
            tools_expanded: false,
        });
        self.messages.push(ChatLine::assistant(Some(next_seq + 1)));
        self.turn_motion = Some(crate::motion::Turn::new(cx.background_executor().now()));
        self.streaming = true;
        self.chat_scroll.scroll_to_bottom();
        cx.notify();

        let (events, worker) = runtime::reply_events(
            client,
            session_id,
            continuation,
            text,
            outgoing_images,
            selection,
            route,
            None,
        );
        self.desktop_turn = desktop.then_some(worker);
        cx.spawn(async move |this, cx| {
            use futures::StreamExt;
            let mut batches = events.ready_chunks(64);
            while let Some(batch) = batches.next().await {
                let keep_reading = this.update(cx, |app, cx| {
                    if request != app.session_request_seq || !app.streaming {
                        return false;
                    }
                    let follow = app.chat_at_bottom();
                    for event in batch {
                        match event {
                            Ok(StreamItem::TurnCompleted { continuation_token }) => {
                                app.continuation_token = Some(continuation_token);
                                app.finish_reply();
                                app.refresh_chat();
                                if let Some(id) = app.selected_bot_id.clone() {
                                    if let Some(line) = app.messages.last()
                                        && line.role == Role::Assistant && !line.text.trim().is_empty()
                                        && let Some(bot) = app.bots.iter_mut().find(|bot| bot.id == id)
                                    {
                                        bot.last_reply_preview = Some(theme::truncate_preview(&line.text, 100));
                                    }
                                    app.unread_bots.insert(id.clone());
                                    app.load_sessions_for_bot(&id, false, cx);
                                }
                                break;
                            }
                            Err(error) => {
                                app.finish_reply();
                                if app.composer_field.read(cx).text().is_empty() {
                                    if app.attachments.is_empty() && let Some(files) = retry_files.take() {
                                        app.attachments = files;
                                    }
                                    app.composer_field.update(cx, |f, cx| {
                                        f.set_content(raw_text.clone(), cx)
                                    });
                                }
                                if let Some(sid) = app.session_id.clone() {
                                    app.open_existing_session(&sid, cx);
                                }
                                app.show_error(format!("Reply failed: {error}"), cx);
                                break;
                            }
                            Ok(StreamItem::MessageBreak) => {
                                if let Some(line) = app.messages.last_mut() {
                                    line.text.truncate(line.text.trim_end().len());
                                    let next = line.seq.map(|n| n + 1);
                                    app.messages.push(ChatLine::assistant(next));
                                    app.turn_motion = None;
                                }
                            }
                            Ok(event) => {
                                if let StreamItem::ToolCompleted { tool, ok: true, .. } = &event
                                {
                                    match tool.as_str() {
                                        "manage_routines" => app.refresh_routines(cx),
                                        "computer" => app.refresh_computer(cx),
                                        "save_memory" if app.overlay == Overlay::Memory => {
                                            app.refresh_memory(cx)
                                        }
                                        _ => {}
                                    }
                                }
                                if let Some(line) = app.messages.last_mut() {
                                    let updated = matches!(&event, StreamItem::DialogueUpdated(_) | StreamItem::ToolCompleted { dialogue: Some(_), .. });
                                    line.apply_delta(event);
                                    if updated && let Some(view) = &app.exchange_view
                                        && view.index + 1 == app.messages.len()
                                        && view.scroll.max_offset().y + view.scroll.offset().y <= px(3.)
                                    {
                                        view.scroll.scroll_to_bottom();
                                    }
                                }
                            }
                        }
                    }
                    if follow {
                        app.chat_scroll.scroll_to_bottom();
                    }
                    cx.notify();
                    app.streaming
                });
                if !matches!(keep_reading, Ok(true)) {
                    return;
                }
                // Yield to input and painting even when hundreds of tokens are already buffered.
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
            let _ = this.update(cx, |app, cx| {
                if app.session_request_seq == request && app.streaming {
                    app.finish_reply();
                    app.show_error("Reply interrupted", cx);
                }
            });
        })
        .detach();
    }

    // -----------------------------------------------------------------------
    // Library CRUD (persisted locally)
    // -----------------------------------------------------------------------

    fn save_new_prompt(&mut self, cx: &mut Context<Self>) {
        let title = self.prompt_title_field.read(cx).text().trim().to_string();
        let body = self.prompt_body_field.read(cx).text().trim().to_string();
        if title.is_empty() || body.is_empty() {
            self.show_error("Enter both a title and prompt text", cx);
            return;
        }
        let id = format!("p-{}", chrono::Utc::now().timestamp_millis());
        self.prefs
            .saved_prompts
            .insert(0, SavedPrompt { id, title, body });
        self.prefs.save();
        self.prompt_title_field.update(cx, |f, cx| f.clear(cx));
        self.prompt_body_field.update(cx, |f, cx| f.clear(cx));
        self.adding_prompt = false;
        self.show_toast("Prompt saved", cx);
        cx.notify();
    }

    fn delete_prompt(&mut self, id: String, cx: &mut Context<Self>) {
        self.prefs.saved_prompts.retain(|p| p.id != id);
        self.prefs.save();
        cx.notify();
    }

    // -----------------------------------------------------------------------
    // Active bot helpers
    // -----------------------------------------------------------------------

    pub(crate) fn selected_bot_index(&self) -> usize {
        self.selected_bot_id
            .as_ref()
            .and_then(|id| self.bots.iter().position(|b| &b.id == id))
            .unwrap_or(0)
    }

    pub(crate) fn selected_bot(&self) -> Option<&Bot> {
        self.selected_bot_id
            .as_ref()
            .and_then(|id| self.bots.iter().find(|b| &b.id == id))
    }

    pub(crate) fn selected_bot_name(&self) -> SharedString {
        self.selected_bot()
            .map(|b| b.label().into())
            .unwrap_or_else(|| "Boots".into())
    }

    pub(crate) fn selected_bot_instructions(&self) -> String {
        self.selected_bot()
            .map(|b| b.instructions.clone())
            .unwrap_or_default()
    }

    pub(crate) fn selected_bot_raw_accent(&self) -> gpui::Hsla {
        let idx = self.selected_bot_index();
        let hex = self.selected_bot().and_then(|b| b.accent_color.as_deref());
        theme::bot_accent_for_index(idx, hex)
    }

    pub(crate) fn effective_accent(&self) -> gpui::Hsla {
        theme::accent_from_mode(self.selected_bot_raw_accent(), self.prefs.accent_mode)
    }

    pub(crate) fn selected_bot_shape(&self) -> BlobShape {
        let idx = self.selected_bot_index();
        let (id, shape_opt) = self
            .selected_bot()
            .map(|b| (b.id.as_str(), b.avatar_shape.as_deref()))
            .unwrap_or(("", None));
        BlobShape::from_bot(shape_opt, id, idx)
    }

    pub(crate) fn effective_chat_model(&self) -> String {
        if let Some(selection) = self.desktop_selection() {
            let label = selection.provider.label();
            return if selection.model.is_empty() {
                label.to_owned()
            } else {
                format!("{label} · {}", selection.model)
            };
        }
        if self.needs_provider() {
            return "Choose a provider".into();
        }
        match self.router_selection() {
            Some(boots_client::providers::ChatRoute::Server { model }) => model.clone(),
            Some(boots_client::providers::ChatRoute::Personal { key_id, model }) => {
                if let Some(info) = &self.provider_settings.router.info
                    && let Some(key) = info.keys.iter().find(|k| &k.id == key_id)
                {
                    format!(
                        "{} · {} · {model}",
                        info.provider_name(&key.provider),
                        key.label
                    )
                } else {
                    format!("Personal · {model}")
                }
            }
            _ => self.server_chat_model(),
        }
    }

    pub(crate) fn server_chat_model(&self) -> String {
        if let Some(m) = self.selected_bot().and_then(|b| b.chat_model.clone())
            && self.provider_settings.router.allowed(&m)
        {
            return m;
        }
        if let Some(m) = self
            .settings_view
            .as_ref()
            .and_then(|v| v.effective_global.get("chat"))
        {
            return m.clone();
        }
        "Server default".into()
    }

    pub(crate) fn sync_composer_theme(&mut self, cx: &mut Context<Self>) {
        let name = self.selected_bot_name();
        let accent = self.effective_accent();
        let hint = if self.reply_preview.is_some() {
            "Reply…".to_string()
        } else if self.prefs.send_with_cmd_enter {
            format!("Message {name} ({} to send)", line_input::SEND_KEYS)
        } else {
            format!("Message {name}")
        };
        self.composer_field.update(cx, |field, cx| {
            field.set_placeholder(hint, cx);
            field.set_caret_color(accent, cx);
        });
    }

    fn bot_preview(&self, bot: &Bot) -> String {
        if self.streaming && self.selected_bot_id.as_ref() == Some(&bot.id)
            && let Some(line) = self.messages.last()
            && line.role == Role::Assistant && !line.text.trim().is_empty()
        {
            return theme::truncate_preview(&line.text, 100);
        }
        theme::truncate_preview(bot.last_reply_preview.as_deref().unwrap_or_default(), 100)
    }

    pub(crate) fn copy_conversation(&mut self, cx: &mut Context<Self>) {
        if self.messages.is_empty() {
            self.show_toast("Nothing to copy yet", cx);
            return;
        }
        let bot_name = self.selected_bot_name();
        let transcript = self
            .messages
            .iter()
            .map(|m| {
                let who = if m.role == Role::User {
                    m.author.as_deref().unwrap_or(&self.prefs.display_name)
                } else {
                    bot_name.as_ref()
                };
                format!("{who}: {}", m.text)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        cx.write_to_clipboard(ClipboardItem::new_string(transcript));
        self.show_toast("Conversation copied", cx);
    }

    pub(crate) fn draft_routine(
        &mut self,
        edit: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.streaming
            || !self.composer_field.read(cx).content.is_empty()
            || !self.attachments.is_empty()
            || self.reply_preview.is_some()
        {
            self.show_toast("Finish your current message first", cx);
            return;
        }
        let text = if let Some((bot, title)) = edit {
            self.overlay = Overlay::None;
            if self.selected_bot_id.as_ref() != Some(&bot) {
                self.bot_action(bot, BotAction::Open, cx)
            }
            format!("Update my routine “{title}” — ")
        } else {
            "Create a routine — ".into()
        };
        self.prepare_modal();
        self.insert_prompt(text, window, cx);
    }

    fn insert_prompt(&mut self, prompt: String, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.composer_field.read(cx).focus_handle(cx);
        self.composer_field
            .update(cx, |f, cx| f.set_content(prompt, cx));
        self.composer_prompts_open = false;
        self.provider_settings.picker.open = false;
        self.bot_profile_open = false;
        window.focus(&focus, cx);
        cx.notify();
    }

    fn pinned_bots_list(&self) -> Vec<(usize, &Bot)> {
        self.prefs.pinned_bot_ids.iter()
            .filter_map(|pid| self.bots.iter().enumerate().find(|(_, b)| &b.id == pid))
            .take(3)
            .collect()
    }
}

enum ChatDrag {
    Thumb(f32),
    Pan { start: gpui::Pixels, offset: gpui::Pixels },
}

impl Drop for BootsApp {
    fn drop(&mut self) {
        self.stop_speaking();
    }
}

fn windows_caption(window: &Window) -> bool {
    cfg!(target_os = "windows") && !window.is_fullscreen()
}

fn content_size(window: &Window) -> gpui::Size<gpui::Pixels> {
    let mut size = window.viewport_size();
    if windows_caption(window) {
        size.height -= px(crate::widgets::CAPTION_HEIGHT);
    }
    size
}

impl Render for BootsApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = match self.screen {
            Screen::Pairing => 0,
            Screen::Main if self.desktop.is_some() => 2,
            Screen::Main => 1,
        };
        let page = Page::switch("screen", screen, window, cx);
        let content = match self.screen {
            Screen::Pairing => self.render_pairing(window, cx).into_any_element(),
            Screen::Main if self.desktop.is_some() => self.render_desktop(window, cx).into_any_element(),
            Screen::Main => self.render_main(window, cx).into_any_element(),
        };
        let page = page.content(div().size_full().child(content));
        let bars = self.update_bars(cx);
        if !windows_caption(window) && bars.is_empty() {
            return page;
        }
        div().size_full().flex().flex_col().bg(theme::app_bg())
            .when(windows_caption(window), |el| {
                el.child(crate::widgets::windows_caption(window.is_maximized()))
            })
            .child(div().relative().flex_1().min_h(px(0.)).overflow_hidden().child(page))
            .children(bars)
            .into_any_element()
    }
}

impl BootsApp {
    fn render_pairing(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let url_field = self.url_field.clone();
        let code_field = self.code_field.clone();
        let accent = theme::accent_primary();

        div()
            .size_full()
            .font_family("Instrument Sans")
            .text_size(px(theme::LABEL))
            .line_height(px(20.))
            .bg(theme::app_bg())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p_6()
            .text_color(theme::text_primary())
            .on_action(cx.listener(Self::on_form_tab))
            .on_action(cx.listener(Self::on_form_tab_prev))
            .on_action(cx.listener(|this, _: &PairSubmit, _, cx| {
                this.pair(cx);
            }))
            .child(
                div()
                    .mb(px(22.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(Avatar::new(
                        BlobShape::named("cloud"),
                        gpui::rgb(0xf4f4f5).into(),
                        42.,
                        AvatarMotion::Idle,
                    ))
                    .child(Avatar::new(
                        BlobShape::named("hexagon"),
                        accent,
                        56.,
                        AvatarMotion::Active,
                    ))
                    .child(Avatar::new(
                        BlobShape::named("rounded_square"),
                        gpui::rgb(0x2086ff).into(),
                        42.,
                        AvatarMotion::Idle,
                    )),
            )
            .child(
                div()
                    .w_full()
                    .max_w(theme::pairing_card_width())
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .p(px(22.))
                    .rounded(px(18.))
                    .bg(theme::surface_card())
                    .border_1()
                    .border_color(theme::border_card())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .line_height(px(26.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(if self.register {
                                        "Create an account"
                                    } else {
                                        "Connect to Boots"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(theme::text_secondary())
                                    .child(if self.register {
                                        "Join a public server with your own private bot."
                                    } else {
                                        "An invitation creates your own account. A device code connects an existing one."
                                    }),
                            ),
                    )
                    .child(line_input::labeled_field("Server", url_field))
                    .child(line_input::labeled_field(
                        if self.register {
                            "Server password (if required)"
                        } else {
                            "Invitation or device code"
                        },
                        code_field,
                    ))
                    .child(compact_button(
                        "register-mode",
                        if self.register {
                            "Use an invitation or device code"
                        } else {
                            "Create a new account"
                        },
                        None,
                        !self.pairing,
                        cx.listener(|app, _, _, cx| {
                            app.register = !app.register;
                            app.pairing_error = false;
                            app.code_field.update(cx, |f, cx| f.clear(cx));
                            app.status_line = if app.register {
                                "Leave the password blank if the server doesn't require one."
                            } else {
                                "Enter a one-time code."
                            }
                            .into();
                            cx.notify();
                        }),
                    ))
                    .child(primary_button(
                        if self.register { "Register" } else { "Connect" },
                        accent,
                        !self.pairing,
                        cx.listener(|this, _, _, cx| {
                            this.pair(cx);
                        }),
                    ))
                    .child(if self.pairing_error {
                        crate::widgets::error_notice(self.status_line.clone())
                    } else {
                        div()
                            .text_size(px(theme::CAPTION))
                            .text_center()
                            .text_color(theme::text_secondary())
                            .child(self.status_line.clone())
                    }),
            )
    }

    fn render_main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = if self.overlay != Overlay::None {
            Layer::Modal(self.overlay)
        } else if let Some(menu) = &self.bot_menu {
            menu.clone()
        } else if self.profile_menu_open {
            Layer::Profile
        } else if self.composer_plus_open {
            Layer::Plus
        } else if self.composer_prompts_open {
            Layer::Prompts
        } else if self.provider_settings.picker.open {
            Layer::Models
        } else {
            Layer::Hidden
        };
        let (layer, frame) = self.presence.render(target, window, cx);
        let selected = self.selected_bot_id.clone();
        // A completed reply is read once its chat is visible at the bottom.
        if window.is_window_active()
            && self.overlay == Overlay::None
            && !self.bot_profile_open
            && self.chat_at_bottom()
            && let Some(id) = &selected
        {
            self.unread_bots.remove(id);
            self.mark_visible_routines_read(cx);
        }
        let composer_field = self.composer_field.clone();
        let search_field = self.search_field.clone();
        let streaming = self.streaming;
        let has_text = !composer_field.read(cx).content.trim().is_empty()
            || self.pending_choices().is_some_and(Choices::has_answer);
        let composer_focused = composer_field.read(cx).focus_handle(cx).is_focused(window);
        let sessions_tab = self.right_rail_tab == RightRailTab::Sessions;
        let sidebar_open = self.prefs.sidebar_open;
        let rail_open = self.prefs.right_rail_open && !self.bot_profile_open;
        let left = crate::motion::slide("left-drawer", sidebar_open, window, cx);
        let right = crate::motion::slide("right-drawer", rail_open, window, cx);
        let rail_page = if rail_open && right == 1. {
            Page::switch("rail-tab", self.right_rail_tab as usize, window, cx)
        } else {
            Page::default()
        };
        let chat_page = Page::switch("conversation", self.session_request_seq as usize, window, cx);
        let search_open = self.search_open;
        let query = search_field.read(cx).text().trim().to_lowercase();
        let viewport = content_size(window);
        let sidebar_pref = if self.bot_profile_open {
            self.prefs.sidebar_width.min(viewport.width.as_f32() - 460.)
        } else {
            self.prefs.sidebar_width
        };
        let panes = PaneWidths::fit(
            viewport.width.as_f32(),
            sidebar_pref,
            self.prefs.right_rail_width,
            left,
            right,
        );
        let sidebar_w = panes.sidebar;
        let right_w = panes.rail;
        let tile_width = ((sidebar_w - 24.) / 3.).floor().min(100.);
        let chat_inset = theme::GUTTER.max(((panes.chat - 880.) / 2.).floor());
        let message_width = panes.chat - 2. * chat_inset;
        let accent = self.effective_accent();
        let compact = self.prefs.compact_messages;

        let bot_list = self.render_groups(&query, window, cx);
        let pinned_bots = self.pinned_bots_list();
        let tile_right = self
            .hovered_pinned_bot_id
            .as_ref()
            .and_then(|id| pinned_bots.iter().position(|(_, bot)| &bot.id == id))
            .map(|i| 8. + (i + 1) as f32 * (tile_width + 4.));
        let hovered_pinned = self.hovered_pinned_bot_id.as_deref().and_then(|hid| {
            self.bots
                .iter()
                .enumerate()
                .find(|(_, b)| b.id == hid)
                .map(|(idx, b)| {
                    (
                        b.name.clone(),
                        BlobShape::from_bot(b.avatar_shape.as_deref(), &b.id, idx),
                        theme::bot_accent_for_index(idx, b.accent_color.as_deref()),
                        self.bot_preview(b),
                    )
                })
        });

        // -------------------------------------------------------------------
        // Left sidebar
        // -------------------------------------------------------------------
        let sidebar = div()
            .relative()
            .w(px(sidebar_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::sidebar_bg())
            .child(sidebar_top_bar(
                search_open,
                cx.listener(|this, _, window, cx| {
                    this.search_open = !this.search_open;
                    if this.search_open {
                        let focus = this.search_field.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                    } else {
                        this.search_field.update(cx, |f, cx| f.clear(cx));
                    }
                    cx.notify();
                }),
                cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                    this.open_group_editor("", event.position(), window, cx);
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_create_bot_modal(window, cx);
                }),
            ).relative().left(px(sidebar_w + 1. - panes.left_space)).opacity(left))
            .when(search_open, |col| {
                col.child(sidebar_search_input(
                    search_field,
                    cx.listener(|this, _, _, cx| {
                        this.search_field.update(cx, |f, cx| f.clear(cx));
                        this.search_open = false;
                        cx.notify();
                    }),
                ))
            })
            .when(!pinned_bots.is_empty() && query.is_empty(), |col| {
                col.child(
                    div()
                        .px(px(8.))
                        .py(px(8.))
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_start()
                        .justify_start()
                        .gap(px(4.))
                        .children(pinned_bots.iter().map(|(orig_idx, bot)| {
                            let menu_id = bot.id.clone();
                            let bot_id = bot.id.clone();
                            let hover_id = bot.id.clone();
                            let name = bot.label();
                            let shape = BlobShape::from_bot(
                                bot.avatar_shape.as_deref(),
                                &bot.id,
                                *orig_idx,
                            );
                            let color =
                                theme::bot_accent_for_index(*orig_idx, bot.accent_color.as_deref());
                            let show_dot = self.unread_bots.contains(&bot.id)
                                || self.routines.unread_for_bot(&bot.id);
                            pinned_bot_tile(
                                bot_id.clone(),
                                name,
                                tile_width,
                                shape,
                                color,
                                show_dot,
                                cx.listener(move |this, event, _, cx| {
                                    this.show_bot_menu(menu_id.clone(), event, cx);
                                }),
                                cx.listener(move |this, _, _, cx| {
                                    this.bot_action(bot_id.clone(), BotAction::Open, cx);
                                }),
                                cx.listener(move |this, is_hovered: &bool, _, cx| {
                                    if *is_hovered {
                                        this.hovered_pinned_bot_id = Some(hover_id.clone());
                                    } else if this.hovered_pinned_bot_id.as_deref()
                                        == Some(hover_id.as_str())
                                    {
                                        this.hovered_pinned_bot_id = None;
                                    }
                                    cx.notify();
                                }),
                            ).when(self.selected_bot_id.as_ref() == Some(&bot.id), |tile| {
                                tile.bg(theme::selected_bg())
                            }).on_drag(
                                groups::Moving::Bot(bot.id.clone()),
                                self.start_drag(bot.label(), Some((shape, color)), cx),
                            )
                        })),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(bot_list)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::sidebar_bg(), 34.)),
                    ),
            )
            .child(profile_footer(
                self.members
                    .iter()
                    .find(|member| member.me)
                    .map(|member| member.avatar.trim())
                    .filter(|avatar| !avatar.is_empty())
                    .map(str::to_owned),
                self.prefs.user_initials(),
                self.prefs.display_name.clone(),
                self.profile_menu_open,
                cx.listener(|this, _, _, cx| {
                    this.profile_menu_open = !this.profile_menu_open;
                    this.composer_plus_open = false;
                    this.composer_prompts_open = false;
                    cx.notify();
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_connectors(window, cx);
                }),
            ));

        // -------------------------------------------------------------------
        // Center chat pane
        // -------------------------------------------------------------------
        let bot_name = self.selected_bot_name();
        let bot_instructions = self.selected_bot_instructions();
        let shape = self.selected_bot_shape();
        let raw_bot_accent = self.selected_bot_raw_accent();
        let effective_model = self.effective_chat_model();
        let messages = &self.messages;
        let animate = !cx.reduce_motion() && window.is_window_active();
        let turn = crate::motion::Turn::render(
            &mut self.turn_motion,
            messages.last().map_or("", |line| line.text.as_str()),
            streaming,
            animate,
            window,
            cx,
        );
        let last_assistant_idx = messages.iter().rposition(|m| m.role == Role::Assistant);
        let react_idx = self.react_menu_idx;
        let more_idx = self.more_menu_idx;
        let speaking_idx = self.speech_child.as_ref().map(|(i, _)| *i);
        let active_sid_copy = self.session_id.clone().unwrap_or_default();
        let session_label = self
            .session_id
            .as_deref()
            .and_then(|sid| self.sessions.iter().find(|s| s.id == sid))
            .and_then(|s| s.title.clone())
            .unwrap_or_else(|| format!("Conversation with {bot_name}"));

        let message_rows: Vec<_> = messages
            .iter()
            .enumerate()
            .map(|(idx, line)| {
                let is_user = line.role == Role::User;
                let grouped_prev = idx > 0
                    && line.routine.is_none()
                    && messages[idx - 1].role == line.role
                    && messages[idx - 1].author == line.author;
                let show_actions = Some(idx) == last_assistant_idx && !streaming;
                let msg_id_str = format!(
                    "{active_sid_copy}:{}",
                    line.seq
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("local-{idx}"))
                );
                let view_rx = cx.entity();
                let memory_view = cx.entity();
                let photo_view = cx.entity();
                let exchange = line.dialogue.as_ref().map(|d| self.exchange_link(idx, d, message_width, cx));
                let vault_card = self.vault_card(idx, line, cx);
                let row = chat_message_row(
                    MessageRow {
                        selection: crate::widgets::BubbleSelection::new(&msg_id_str, window, cx),
                        routine: line.routine.as_ref(),
                        author: line
                            .author
                            .clone()
                            .filter(|_| self.selected_bot().is_some_and(|b| b.shared)),
                        choices: line
                            .choices
                            .as_ref()
                            .filter(|_| !streaming && idx + 1 == messages.len())
                            .map(|q| q.render(accent, cx)),
                        idx,
                        available_width: message_width,
                        is_user,
                        text: line.text.clone(),
                        images: &line.images,
                        reactions: &line.reactions,
                        tool_calls: if exchange.is_some() || vault_card.is_some() { &[] } else { &line.tool_calls },
                        tools_expanded: line.tools_expanded,
                        accent,
                        grouped_with_prev: grouped_prev,
                        grouped_with_next: messages.get(idx + 1).is_some_and(|next| {
                            next.routine.is_none() && next.role == line.role && next.author == line.author
                        }),
                        show_actions,
                        pending: streaming && idx + 1 == messages.len(),
                        shape,
                        animate_status: animate,
                        turn: turn.as_ref().filter(|_| {
                            messages.len() - idx == if is_user { 2 } else { 1 }
                        }),
                        compact,
                        react_menu_open: react_idx == Some(idx),
                        more_menu_open: more_idx == Some(idx),
                        speaking_this: speaking_idx == Some(idx),
                    },
                    move |_, window, cx| {
                        memory_view.update(cx, |app, cx| app.open_current_memory(window, cx));
                    },
                    cx.listener(move |this, _, _, cx| {
                        if let Some(line) = this.messages.get_mut(idx) {
                            line.tools_expanded = !line.tools_expanded;
                            cx.notify();
                        }
                    }),
                    cx.listener(move |this, _, _, cx| {
                        this.more_menu_idx = None;
                        this.react_menu_idx = if this.react_menu_idx == Some(idx) {
                            None
                        } else {
                            Some(idx)
                        };
                        cx.notify();
                    }),
                    move |emoji, _, cx| {
                        view_rx.update(cx, |this, cx| {
                            this.toggle_message_reaction(idx, emoji, cx);
                        });
                    },
                    cx.listener(move |this, _, window, cx| {
                        this.react_menu_idx = None;
                        this.more_menu_idx = None;
                        this.reply_preview = this.messages.get(idx).map(|line| line.text.clone());
                        this.sync_composer_theme(cx);
                        let focus = this.composer_field.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                        cx.notify();
                    }),
                    move |image, window, cx| {
                        photo_view.update(cx, |this, cx| {
                            if let Some(image) = this.messages.get(idx).and_then(|line| line.images.get(image)) {
                                this.open_photo(image.preview.clone(), window, cx);
                            }
                        });
                    },
                    cx.listener(move |this, _, _, cx| {
                        this.react_menu_idx = None;
                        this.more_menu_idx = if this.more_menu_idx == Some(idx) {
                            None
                        } else {
                            Some(idx)
                        };
                        cx.notify();
                    }),
                    cx.listener(move |this, _, _, cx| {
                        this.more_menu_idx = None;
                        if let Some(line) = this.messages.get(idx) {
                            cx.write_to_clipboard(ClipboardItem::new_string(line.text.clone()));
                            this.show_toast("Message copied", cx);
                        }
                    }),
                    cx.listener(move |this, _, _, cx| {
                        this.more_menu_idx = None;
                        cx.write_to_clipboard(ClipboardItem::new_string(msg_id_str.clone()));
                        this.show_toast("Message ID copied", cx);
                    }),
                    cx.listener(move |this, _, _, cx| {
                        if let Some(line) = this.messages.get(idx) {
                            let text = line.text.clone();
                            this.toggle_speak_message(idx, &text, cx);
                        }
                    }),
                );
                if let Some(card) = vault_card {
                    div().w_full().flex_shrink_0()
                        .when(!line.text.is_empty(), |el| el.child(row))
                        .child(card).into_any_element()
                } else if let Some(link) = exchange {
                    div().w_full().flex_shrink_0().child(link)
                        .when(!line.text.is_empty() || line.choices.is_some(), |el| el.child(row))
                        .into_any_element()
                } else {
                    row.into_any_element()
                }
            })
            .collect();

        let running_routines = self.running_routine_notices(accent);
        let empty_chat = messages.is_empty() && running_routines.is_empty();
        let chat_body = div()
            .id("chat-messages")
            .track_scroll(&self.chat_scroll)
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_hidden()
            .px(px(chat_inset))
            .pt(px(theme::TOOLBAR_HEIGHT + 12.))
            .pb(px(38.))
            .flex()
            .flex_col()
            .when(empty_chat, |el| {
                el.child(empty_chat_hero(
                    bot_name.clone(),
                    bot_instructions,
                    shape,
                    raw_bot_accent,
                    Some(effective_model.clone()),
                ))
            })
            .when(!empty_chat, |el| {
                el.child(context_divider(shape, raw_bot_accent, session_label))
                    .when(self.has_older, |el| {
                        el.child(
                            div().w_full().flex_shrink_0().flex().justify_center().pb(px(8.)).child(
                                compact_button(
                                    "load-older",
                                    "Load earlier messages",
                                    None,
                                    !streaming,
                                    cx.listener(|this, _, _, cx| this.load_older_messages(cx)),
                                ),
                            ),
                        )
                    })
                    .children(message_rows)
                    .children(running_routines)
            });

        let plus_menu_open = self.composer_plus_open;
        let prompts_open = self.composer_prompts_open;
        let models_open = self.provider_settings.picker.open;
        let saved_prompts = &self.prefs.saved_prompts;
        let reply_preview = self.reply_preview.clone();
        let attachments = &self.attachments;
        let view_att = cx.entity();
        let view_photo = cx.entity();

        let chat = div()
            .id("chat-pane")
            .relative()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .h_full()
            .bg(theme::chat_bg())
            .drag_over::<ExternalPaths>(move |s, _, _, _| {
                s.border_1().border_color(accent)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.attach_paths(paths.0.iter().cloned().collect(), cx);
            }))
            .on_action(cx.listener(|this, _: &SendMessage, window, cx| {
                if this.prefs.send_with_cmd_enter {
                    this.composer_field.update(cx, |field, cx| field.insert_newline(window, cx));
                } else {
                    this.send_message(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SendMessageCmd, _, cx| {
                this.send_message(cx);
            }))
            .child(
                div().id("chat-viewport").relative().flex_1().min_h(px(0.)).w_full().flex().flex_col()
                    .on_scroll(cx.listener(|app, ev: &gpui::ScrollEvent, _, cx| {
                        if crate::scrollbar::wheel(&app.chat_scroll, &ev.delta) {
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }))
                    .on_mouse_down(MouseButton::Middle, cx.listener(|app, ev: &gpui::MouseDownEvent, _, cx| {
                        if app.chat_scroll.max_offset().y > px(0.) {
                            app.chat_drag = Some(ChatDrag::Pan {
                                start: ev.position.y,
                                offset: app.chat_scroll.offset().y,
                            });
                            cx.stop_propagation();
                        }
                    }))
                    .child(chat_page.content(chat_body))
                    .child(self.chat_bar().track("chat-scrollbar")
                        .on_mouse_down(MouseButton::Left, cx.listener(|app, ev: &gpui::MouseDownEvent, _, cx| {
                            if let Some(grab) = app.chat_bar().grab(ev.position.y.as_f32()) {
                                app.chat_drag = Some(ChatDrag::Thumb(grab));
                                cx.notify();
                                cx.stop_propagation();
                            }
                        })))
            )
            .child(floating_chat_header(
                bot_name.clone(),
                shape,
                raw_bot_accent,
                streaming,
                panes.left_space,
                panes.right_space,
                cx.listener(|this, _, _, cx| {
                    this.open_bot_profile(cx);
                }),
                cx.listener(|this, _, _, cx| {
                    if let Some(bid) = this.selected_bot_id.clone() {
                        this.create_new_session_for_bot(&bid, cx);
                    }
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_bot_dialog(BotTab::Sharing, window, cx);
                }),
            ))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .mx(px(chat_inset))
                    .mb(px(theme::COMPOSER_BOTTOM))
                    .child(
                        div()
                            .absolute()
                            .bottom(gpui::relative(1.))
                            .left(px(-chat_inset))
                            .right(px(-chat_inset))
                            .child(fade_bottom(theme::chat_bg(), 28.)),
                    )
                    .when(layer == Layer::Plus, |el| {
                        let active_conns = self.active_connectors_count();
                        let vault = self.selected_bot().filter(|bot| bot.owned && !bot.shared).map(|bot| {
                            let bot = bot.id.clone();
                            crate::widgets::popover_menu_item("cpm-vault", crate::icons::IconName::Key, "Vault", false,
                                cx.listener(move |app, _, window, cx| app.open_vault(bot.clone(), None, window, cx))).into_any_element()
                        });
                        el.child(composer_plus_menu(
                            vault,
                            frame,
                            active_conns,
                            cx.listener(|this, _, _, cx| {
                                this.prompt_attach_files(cx);
                            }),
                            cx.listener(|this, _, window, cx| {
                                this.open_connectors(window, cx);
                            }),
                            cx.listener(|this, _, window, cx| this.open_current_memory(window, cx)),
                            cx.listener(|this, _, _, cx| {
                                this.composer_plus_open = false;
                                this.composer_prompts_open = true;
                                cx.notify();
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.composer_plus_open = false;
                                if let Some(bid) = this.selected_bot_id.clone() {
                                    this.create_new_session_for_bot(&bid, cx);
                                }
                            }),
                        ))
                    })
                    .when(layer == Layer::Models, |el| el.child(self.model_picker(frame, cx)))
                    .when(layer == Layer::Prompts, |el| {
                        let view = cx.entity();
                        el.child(composer_prompts_popover(
                            frame,
                            saved_prompts,
                            move |body: String, w, cx| {
                                view.update(cx, |this, cx| {
                                    this.insert_prompt(body, w, cx);
                                });
                            },
                            cx.listener(|this, _, _, cx| {
                                this.composer_prompts_open = false;
                                this.prefs.right_rail_open = true;
                                this.right_rail_tab = RightRailTab::Library;
                                this.prefs.save();
                                cx.notify();
                            }),
                        ))
                    })
                    .child(composer_bar(
                        composer_field,
                        accent,
                        has_text,
                        streaming,
                        streaming,
                        composer_focused,
                        plus_menu_open || prompts_open,
                        self.provider_button(cx),
                        reply_preview,
                        attachments,
                        cx.listener(|this, _, _, cx| {
                            this.reply_preview = None;
                            this.sync_composer_theme(cx);
                            cx.notify();
                        }),
                        move |idx, window, cx| {
                            view_photo.update(cx, |this, cx| {
                                if let Some(AttachmentKind::Image { preview, .. }) = this.attachments.get(idx).map(|file| &file.kind) {
                                    this.open_photo(preview.clone(), window, cx);
                                }
                            });
                        },
                        move |idx, _, cx| {
                            view_att.update(cx, |this, cx| {
                                if idx < this.attachments.len() {
                                    this.attachments.remove(idx);
                                    cx.notify();
                                }
                            });
                        },
                        cx.listener(|this, _, _, cx| {
                            if this.composer_prompts_open {
                                this.composer_prompts_open = false;
                                this.composer_plus_open = false;
                            } else {
                                this.composer_plus_open = !this.composer_plus_open;
                            }
                            this.profile_menu_open = false;
                            this.react_menu_idx = None;
                            this.more_menu_idx = None;
                            cx.notify();
                        }),
                        cx.listener(|this, _, _, cx| {
                            if this.desktop_turn.is_some() {
                                this.finish_reply();
                                if let Some(id) = this.session_id.clone() {
                                    this.open_existing_session(&id, cx);
                                }
                                cx.notify();
                            } else if this.streaming {
                                this.stop_server_reply(cx);
                            } else {
                                this.send_message(cx);
                            }
                        }),
                    )),
            );

        // -------------------------------------------------------------------
        // Right panel
        // -------------------------------------------------------------------
        let visible_sessions = if self.show_all_sessions {
            self.sessions.len()
        } else {
            4
        };
        let has_more_sessions = self.sessions.len() > 4;
        let show_all = self.show_all_sessions;
        let active_session_id = self.session_id.clone();
        let server_host = self.server_host();
        let adding_prompt = self.adding_prompt;
        let p_title_field = self.prompt_title_field.clone();
        let p_body_field = self.prompt_body_field.clone();
        let prompts_clone = self.prefs.saved_prompts.clone();

        let right_rail = div()
            .w(px(right_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::rail_bg())
            .child(right_rail_top_bar(
                cx.listener(|this, _, window, cx| {
                    this.open_settings(SettingsTab::General, window, cx);
                }),
            ).relative().right(px(right_w + 1. - panes.right_space)).opacity(right))
            .child(rail_segmented_tabs(
                sessions_tab,
                cx.listener(|this, _, _, cx| {
                    this.right_rail_tab = RightRailTab::Sessions;
                    cx.notify();
                }),
                cx.listener(|this, _, _, cx| {
                    this.right_rail_tab = RightRailTab::Library;
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(rail_page.content(
                        div()
                            .id(if sessions_tab {
                                "chats-scroll"
                            } else {
                                "library-scroll"
                            })
                            .size_full()
                            .overflow_y_scroll()
                            .px(px(theme::GUTTER))
                            .pt(px(10.))
                            .pb(px(28.))
                            .flex()
                            .flex_col()
                            .when(sessions_tab, |panel_view| {
                                panel_view
                                    .child(
                                        panel()
                                            .when(self.sessions.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .px(px(8.))
                                                        .py(px(10.))
                                                        .text_size(px(theme::CAPTION))
                                                        .text_color(theme::text_muted())
                                                        .child("No chats yet."),
                                                )
                                            })
                                            .children(
                                                self.sessions.iter().take(visible_sessions).map(
                                                    |sess| {
                                                        let is_active = active_session_id
                                                            .as_deref()
                                                            == Some(sess.id.as_str());
                                                        let open_id = sess.id.clone();
                                                        let del_id = sess.id.clone();
                                                        session_row(
                                                            sess,
                                                            self.selected_bot()
                                                                .is_some_and(|b| b.owned),
                                                            is_active,
                                                            self.routines.unread_for_chat(&sess.id),
                                                            accent,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.open_existing_session(
                                                                    &open_id, cx,
                                                                );
                                                            }),
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.delete_session_by_id(
                                                                    del_id.clone(),
                                                                    cx,
                                                                );
                                                            }),
                                                        )
                                                    },
                                                ),
                                            )
                                            .when(has_more_sessions, |el| {
                                                el.child(
                                                    div()
                                                        .id("sessions-show-more")
                                                        .flex_shrink_0()
                                                        .w_full()
                                                        .py(px(7.))
                                                        .flex()
                                                        .justify_center()
                                                        .text_size(px(theme::CAPTION))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme::text_muted())
                                                        .cursor_pointer()
                                                        .hover(|s| {
                                                            s.text_color(theme::text_secondary())
                                                        })
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.show_all_sessions =
                                                                !this.show_all_sessions;
                                                            cx.notify();
                                                        }))
                                                        .child(if show_all {
                                                            "Show less"
                                                        } else {
                                                            "Show more"
                                                        }),
                                                )
                                            }),
                                    )
                                    .child(self.render_routine_list(cx))
                                    .child(self.computer_card(shape, raw_bot_accent, cx))
                                    .child(rail_section_header(
                                        "Connectors",
                                        Some(
                                            div()
                                                .id("rail-connectors-manage")
                                                .text_size(px(theme::CAPTION))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(accent)
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.manage_connectors(window, cx);
                                                }))
                                                .child("Manage")
                                                .into_any_element(),
                                        ),
                                    ))
                                    .child(rail_card(if self.connectors.is_empty() {
                                        vec![
                                            rail_action_row(
                                                "rail-connect-apps",
                                                icons::IconName::Plug,
                                                "Connect apps",
                                                false,
                                                cx.listener(|this, _, window, cx| {
                                                    this.open_connectors(window, cx);
                                                }),
                                            ),
                                        ]
                                    } else {
                                        self.connectors
                                            .iter()
                                            .enumerate()
                                            .map(|(i, conn)| {
                                                let active = conn.enabled
                                                    && conn.enabled_for_bot
                                                    && conn.status == "connected";
                                                let dot_color = if active {
                                                    theme::pr_open_green()
                                                } else if conn.status == "error" {
                                                    theme::danger_text()
                                                } else {
                                                    theme::text_faint()
                                                };
                                                let connector_id = conn.id.clone();
                                                let radius = theme::radius_card() - px(1.);
                                                div()
                                                    .id(format!("rail-conn-{}", conn.id))
                                                    .w_full()
                                                    .px(px(12.))
                                                    .py(px(9.))
                                                    .when(i == 0, |row| row.rounded_t(radius))
                                                    .when(i + 1 == self.connectors.len(), |row| {
                                                        row.rounded_b(radius)
                                                    })
                                                    .when(i > 0, |el| {
                                                        el.border_t_1()
                                                            .border_color(theme::border_card())
                                                    })
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(8.))
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(theme::surface_card_hover())
                                                    })
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.manage_connectors(window, cx);
                                                            this.expanded_connector_id = Some(connector_id.clone());
                                                        },
                                                    ))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(8.))
                                                            .child(connector_logo(&conn.provider, 18.))
                                                            .child(
                                                                div()
                                                                    .truncate()
                                                                    .text_size(px(theme::CAPTION))
                                                                    .text_color(
                                                                        theme::text_primary(),
                                                                    )
                                                                    .child(conn.label.clone()),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .size(px(7.))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(dot_color),
                                                    )
                                                    .into_any_element()
                                            })
                                            .collect()
                                    }))
                                    .child(rail_section_header("Actions", None))
                                    .child(rail_card(vec![
                                        rail_action_row(
                                            "rail-act-new",
                                            icons::IconName::MessagePlus,
                                            "New chat",
                                            false,
                                            cx.listener(|this, _, _, cx| {
                                                if let Some(bid) = this.selected_bot_id.clone() {
                                                    this.create_new_session_for_bot(&bid, cx);
                                                }
                                            }),
                                        ),
                                        rail_action_row(
                                            "rail-act-edit",
                                            icons::IconName::Settings,
                                            if self.selected_bot().is_some_and(|b| b.owned) {
                                                "Bot settings"
                                            } else {
                                                "Bot access"
                                            },
                                            true,
                                            cx.listener(|this, _, window, cx| {
                                                this.open_bot_dialog(BotTab::Settings, window, cx);
                                            }),
                                        ),
                                        rail_action_row(
                                            "rail-act-copy",
                                            icons::IconName::Copy,
                                            "Copy transcript",
                                            true,
                                            cx.listener(|this, _, _, cx| {
                                                this.copy_conversation(cx);
                                            }),
                                        ),
                                    ]))
                                    .when_some(self.selected_bot().filter(|b| b.owned), |el, bot| {
                                        let archive_id = bot.id.clone();
                                        let delete_id = bot.id.clone();
                                        el.child(panel().mt(px(10.)).children([
                                            rail_action_row(
                                                "rail-act-archive",
                                                icons::IconName::Archive,
                                                "Archive bot",
                                                false,
                                                cx.listener(move |app, _, window, cx| {
                                                    app.confirm_remove_bot(archive_id.clone(), false, window, cx);
                                                }),
                                            ),
                                            rail_action_row(
                                                "rail-act-delete",
                                                icons::IconName::Trash,
                                                "Delete bot",
                                                true,
                                                cx.listener(move |app, _, window, cx| {
                                                    app.confirm_remove_bot(delete_id.clone(), true, window, cx);
                                                }),
                                            ),
                                        ]))
                                    })
                            })
                            .when(!sessions_tab, |panel_view| {
                                panel_view
                                    .child(rail_section_header(
                                        "Quick prompts",
                                        Some(
                                            div()
                                                .id("lib-add-toggle")
                                                .text_size(px(theme::CAPTION))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(accent)
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.adding_prompt = !this.adding_prompt;
                                                    cx.notify();
                                                }))
                                                .child(if adding_prompt {
                                                    "Cancel"
                                                } else {
                                                    "+ Add"
                                                })
                                                .into_any_element(),
                                        ),
                                    ))
                                    .when(adding_prompt, |el| {
                                        el.child(
                                            panel()
                                                .p(px(12.))
                                                .gap(px(8.))
                                                .child(line_input::labeled_field(
                                                    "Title",
                                                    p_title_field,
                                                ))
                                                .child(line_input::labeled_field(
                                                    "Prompt",
                                                    p_body_field,
                                                ))
                                                .child(compact_button(
                                                    "lib-save-prompt",
                                                    "Save prompt",
                                                    Some(accent),
                                                    true,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.save_new_prompt(cx);
                                                    }),
                                                )),
                                        )
                                    })
                                    .when(prompts_clone.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(8.))
                                                .text_size(px(theme::CAPTION))
                                                .text_color(theme::text_muted())
                                                .child("No saved prompts yet."),
                                        )
                                    })
                                    .when(!prompts_clone.is_empty(), |el| {
                                        el.child(
                                            panel()
                                                .when(adding_prompt, |s| s.mt(px(10.)))
                                                .children(prompts_clone.iter().map(|p| {
                                                    let body = p.body.clone();
                                                    let del_id = p.id.clone();
                                                    library_prompt_card(
                                                        p,
                                                        cx.listener(move |this, _, window, cx| {
                                                            this.insert_prompt(
                                                                body.clone(),
                                                                window,
                                                                cx,
                                                            );
                                                        }),
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.delete_prompt(del_id.clone(), cx);
                                                        }),
                                                    )
                                                })),
                                        )
                                    })
                            }),
                    ))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .child(fade_top(theme::rail_bg(), 10.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::rail_bg(), 28.)),
                    ),
            );

        // -------------------------------------------------------------------
        // Compose main shell + drag handles + popovers + overlays
        // -------------------------------------------------------------------
        let left_dragging = self.resize_drag.is_some_and(|d| d.side == ResizeSide::Left);
        let right_dragging = self
            .resize_drag
            .is_some_and(|d| d.side == ResizeSide::Right);

        let chat = if let Some(view) = &self.exchange_view
            && self.session_id.as_ref() == Some(&view.session)
            && let Some(line) = self.messages.get(view.index)
            && let Some(dialogue) = &line.dialogue
            && dialogue.sent_at == view.sent_at
        {
            self.exchange_chat(view, dialogue, message_width, chat_inset, cx)
        } else {
            self.exchange_view = None;
            chat.into_any_element()
        };

        let page_index = if self.bot_profile_open { 2 } else { usize::from(self.exchange_view.is_some()) };
        let page = Page::switch("main-page", page_index, window, cx);
        let content = if self.bot_profile_open {
            let tab = Page::switch("profile-tab", self.bot_profile_tab as usize, window, cx);
            self.render_bot_profile(tab, cx).into_any_element()
        } else {
            chat
        };

        let handle = |side: ResizeSide, id, dragging, width, settled: bool| {
            if !settled {
                return div().w(px(1.)).h_full().flex_shrink_0().bg(theme::divider()).into_any_element();
            }
            resize_handle(
                id,
                dragging,
                accent,
                cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                    this.resize_drag = Some(ResizeDrag {
                        side,
                        start_x: ev.position.x.as_f32(),
                        start_width: width,
                    });
                    cx.notify();
                }),
                cx.listener(move |this, _, _, cx| {
                    match side {
                        ResizeSide::Left => this.prefs.sidebar_width = DEFAULT_SIDEBAR_WIDTH,
                        ResizeSide::Right => this.prefs.right_rail_width = DEFAULT_RIGHT_RAIL_WIDTH,
                    }
                    this.prefs.save();
                    cx.notify();
                }),
            ).into_any_element()
        };
        let left_handle = handle(ResizeSide::Left, "resize-left", left_dragging, sidebar_w, sidebar_open && left == 1.);
        let right_handle = handle(ResizeSide::Right, "resize-right", right_dragging, right_w, rail_open && right == 1.);

        let profile_menu_open = self.profile_menu_open;
        let overlay = match layer { Layer::Modal(overlay) => overlay, _ => Overlay::None };
        let tab_page = match overlay {
            Overlay::Settings(tab) => Page::switch("settings-tab", tab as usize, window, cx),
            Overlay::Bot(tab) => Page::switch("bot-tab", tab as usize, window, cx),
            Overlay::Connectors => {
                let index = if self.connector_form_provider.is_some() { 2 } else { usize::from(self.connected_tab) };
                Page::switch("connector-page", index, window, cx)
            }
            _ => Page::default(),
        };
        let total_bots = self.bots.len();
        let total_sessions = self.all_sessions_count;

        div()
            .id("boots-main")
            .relative()
            .size_full()
            .flex()
            .flex_row()
            .font_family("Instrument Sans")
            .text_size(px(theme::LABEL))
            .line_height(px(20.))
            .bg(theme::app_bg())
            .when(self.resize_drag.is_some(), |el| {
                el.cursor(CursorStyle::ResizeLeftRight)
            })
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .capture_any_mouse_up(cx.listener(|app, ev: &MouseUpEvent, _, _| {
                if matches!((&app.chat_drag, ev.button),
                    (Some(ChatDrag::Thumb(_)), MouseButton::Left)
                    | (Some(ChatDrag::Pan { .. }), MouseButton::Middle)) {
                    app.chat_drag = None;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_root_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_root_mouse_up))
            .on_action(cx.listener(Self::on_escape))
            .when(
                profile_menu_open
                    || plus_menu_open
                    || prompts_open
                    || models_open
                    || react_idx.is_some()
                    || more_idx.is_some(),
                |el| {
                    // Dismiss only the menu that was open before this click. Its
                    // action may have opened another menu in the meantime.
                    el.on_click(cx.listener(move |this, _, _, cx| {
                        if profile_menu_open {
                            this.profile_menu_open = false;
                        }
                        if plus_menu_open {
                            this.composer_plus_open = false;
                        }
                        if models_open {
                            this.provider_settings.picker.open = false;
                        }
                        if prompts_open {
                            this.composer_prompts_open = false;
                        }
                        if react_idx == this.react_menu_idx {
                            this.react_menu_idx = None;
                        }
                        if more_idx == this.more_menu_idx {
                            this.more_menu_idx = None;
                        }
                        cx.notify();
                    }))
                },
            )
            .when(panes.left_space > 0., |el| {
                el.child(crate::motion::drawer(sidebar, panes.left_space, true, sidebar_open))
                    .child(left_handle)
            })
            .child(page.content(div().flex_1().min_w_0().h_full().flex().child(content)))
            .when(panes.right_space > 0., |el| {
                el.child(right_handle)
                    .child(crate::motion::drawer(right_rail, panes.right_space, false, rail_open))
            })
            .when(!self.bot_profile_open, |el| {
                el.child(div().absolute().top(px(12.)).right(px(12.)).child(
                    crate::widgets::circle_button(
                        "toggle-rail",
                        if rail_open { icons::IconName::X } else { icons::IconName::LayoutSidebarRight },
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.prefs.right_rail_open = !this.prefs.right_rail_open;
                            if !this.prefs.right_rail_open && (this.prompt_title_field.read(cx).focus_handle(cx).is_focused(window)
                                || this.prompt_body_field.read(cx).focus_handle(cx).is_focused(window))
                            {
                                window.focus(&this.composer_field.read(cx).focus_handle(cx), cx);
                            }
                            this.prefs.save();
                            cx.notify();
                        }),
                    ),
                ))
            })
            .when_some(hovered_pinned, |el, (name, p_shape, p_accent, preview)| {
                el.when(sidebar_open && left == 1. && layer == Layer::Hidden, |el| {
                    el.child(pinned_hover_popover(
                        name,
                        p_shape,
                        p_accent,
                        preview,
                        tile_right.unwrap_or(sidebar_w) + 4.,
                        theme::TOOLBAR_HEIGHT + 14. + if search_open { 42. } else { 0. },
                    ))
                })
            })
            .when(layer == Layer::Profile, |el| {
                el.child(profile_popover_menu(
                    frame,
                    sidebar_w,
                    server_host.clone(),
                    total_bots,
                    total_sessions,
                    cx.listener(|this, _, window, cx| {
                        this.open_settings(SettingsTab::General, window, cx);
                    }),
                    cx.listener(|this, _, window, cx| {
                        this.open_create_bot_modal(window, cx);
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.profile_menu_open = false;
                        this.start_load_bots(cx);
                        this.show_toast("Refreshing…", cx);
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.sign_out(cx);
                    }),
                ))
            })
            .when_some(self.render_bot_menu(&layer, frame, cx), |el, menu| el.child(menu))
            .when_some(
                match overlay {
                    Overlay::Bot(tab) => Some(tab),
                    _ => None,
                },
                |el, tab| el.child(self.render_bot_dialog(tab, frame, tab_page, cx)),
            )
            .when(overlay == Overlay::Vault, |el| {
                el.children(self.render_vault(frame, viewport.height - px(36.), cx))
            })
            .when(overlay == Overlay::Memory, |el| {
                el.child(self.render_memory_modal(frame, cx))
            })
            .when(overlay == Overlay::Routine, |el| {
                el.child(self.render_routine_modal(frame, cx))
            })
            .when(overlay == Overlay::Connectors, |el| {
                el.child(self.render_connectors_modal(frame, tab_page, cx))
            })
            .when(overlay == Overlay::CreateBot, |el| {
                el.child(self.render_create_bot_modal(viewport.height, frame, cx))
            })
            .when_some(
                match overlay {
                    Overlay::Settings(tab) => Some(tab),
                    _ => None,
                },
                |el, tab| el.child(self.render_settings_modal(tab, frame, tab_page, cx)),
            )
            .when_some(self.removal.as_ref(), |el, request| {
                el.child(self.render_bot_removal(request, cx))
            })
            .when_some(self.render_photo(window, cx), |el, photo| el.child(photo))
            .when_some(self.toast_message.clone(), |el, msg| {
                if self.removal.is_none() && matches!(overlay, Overlay::Settings(_)) {
                    return el; // Rendered inside the settings content pane.
                }
                let (left, right) = if overlay == Overlay::None && self.removal.is_none() {
                    (panes.left_space, panes.right_space)
                } else {
                    (0., 0.)
                };
                el.child(floating_toast(msg, self.toast_visible, left, right))
            })
    }
}

#[cfg(target_os = "macos")]
fn sync_motion_preference(cx: &mut App) {
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    cx.set_reduce_motion(workspace.accessibilityDisplayShouldReduceMotion());
}

#[cfg(windows)]
fn sync_motion_preference(cx: &mut App) {
    use windows::UI::ViewManagement::UISettings;
    if let Ok(enabled) = UISettings::new().and_then(|settings| settings.AnimationsEnabled()) {
        cx.set_reduce_motion(!enabled);
    }
}

pub fn init(cx: &mut App) {
    cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(
        include_bytes!("../assets/InstrumentSans.ttf"),
    )]).expect("load Instrument Sans");
    #[cfg(any(target_os = "macos", windows))]
    sync_motion_preference(cx);
    line_input::register_line_input_bindings(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-q", Quit, None),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("alt-f4", Quit, None),
        KeyBinding::new(line_input::main_key!("b"), ToggleSidebar, None),
        KeyBinding::new("tab", FormTab, None),
        KeyBinding::new("shift-tab", FormTabPrev, None),
        KeyBinding::new("enter", SendMessage, Some("ComposerInput")),
        KeyBinding::new(line_input::main_key!("enter"), SendMessageCmd, Some("ComposerInput")),
        KeyBinding::new("enter", PairSubmit, Some("PairingInput")),
        KeyBinding::new("escape", CancelOverlay, None),
    ]);
    #[cfg(target_os = "macos")]
    cx.set_menus([
        gpui::Menu::new("Boots").items([gpui::MenuItem::action("Quit Boots", Quit)]),
        gpui::Menu::new("View").items([gpui::MenuItem::action("Toggle Sidebar", ToggleSidebar)]),
    ]);

    let prefs = UiPrefs::load();
    let bounds = Bounds::centered(None, prefs.window_size.max(&MIN_WINDOW_SIZE), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(MIN_WINDOW_SIZE),
            titlebar: Some(TitlebarOptions {
                title: Some("Boots".into()),
                // GPUI maps our Windows caption hitboxes to native system actions.
                appears_transparent: cfg!(any(target_os = "macos", target_os = "windows")),
                traffic_light_position: Some(point(px(14.), px(20.))),
            }),
            ..Default::default()
        },
        move |window, cx| {
            bind_sidebar(gpui::WindowHandle::new(window.window_handle().window_id()), cx);
            cx.new(|cx: &mut Context<BootsApp>| {
                cx.observe_window_bounds(window, |app, window, cx| {
                    let dimensions = window.window_bounds().get_bounds().size;
                    if app.prefs.remember_window_size(dimensions) {
                        // Dropping the previous task cancels its timer during a live resize.
                        app.window_size_save = Some(cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(250))
                                .await;
                            let _ = this.update(cx, |app, _| app.prefs.save());
                        }));
                    }
                })
                .detach();
                // Closing immediately after resizing can beat the timer.
                cx.on_release(|app, _| {
                    if app.window_size_save.is_some() {
                        app.prefs.save();
                    }
                })
                .detach();
                cx.observe_window_activation(window, |app, window, cx| {
                    if !window.is_window_active() {
                        app.bot_menu = None;
                        app.connector_drag = None;
                        app.release_desktop();
                        app.hide_vault_secret(cx);
                    }
                    cx.notify();
                    #[cfg(any(target_os = "macos", windows))]
                    if window.is_window_active() {
                        sync_motion_preference(cx);
                    }
                })
                .detach();
                BootsApp::new(prefs, cx)
            })
        },
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

// Keep the shortcut and menu usable even when no field has keyboard focus.
fn bind_sidebar(window: gpui::WindowHandle<BootsApp>, cx: &mut App) {
    cx.on_action(move |_: &ToggleSidebar, cx| {
        cx.defer(move |cx| {
            let _ = window.update(cx, BootsApp::toggle_sidebar);
        });
    });
}

#[allow(dead_code)]
fn _app_ref() {
    let _ = application;
}

impl BootsApp {
    fn watch_shared(&mut self, cx: &mut Context<Self>) {
        use boots_client::LiveEvent;
        use futures::StreamExt;
        let Ok(client) = self.client() else { return };
        self.sync_phone_providers();
        self.refresh_router(false, cx);
        let (events, connection) = runtime::live_events(client.clone());
        let (tx, missed) = futures::channel::mpsc::channel(1);
        self.routines.chat_refresh = Some(tx);
        let mut events = futures::stream::select(events, missed);
        self.live_task = Some(cx.spawn(async move |this, cx| {
            let _connection = connection;
            while let Some(event) = events.next().await {
                if matches!(event, LiveEvent::Providers | LiveEvent::Sync) {
                    if this
                        .update(cx, |app, cx| {
                            if !matches!(app.overlay, Overlay::Settings(SettingsTab::Models)) {
                                app.refresh_router(false, cx);
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                    if event == LiveEvent::Providers { continue; }
                }
                if event == LiveEvent::Routines {
                    if this.update(cx, |app, cx| app.refresh_routines(cx)).is_err() {
                        break;
                    }
                    continue;
                }
                let Ok((bot, sid, seq, sending, token, limit)) = this.update(cx, |app, _| {
                    (
                        app.selected_bot_id.clone(),
                        app.session_id.clone(),
                        app.session_request_seq,
                        app.streaming,
                        app.continuation_token.clone(),
                        app.message_limit(),
                    )
                }) else {
                    break;
                };
                let sync = event == LiveEvent::Sync;
                let mut refresh_bots = sync || event == LiveEvent::Bots;
                let mut refresh_sessions = sync;
                let mut refresh_messages = sync || event == LiveEvent::Members;
                if let LiveEvent::Chat {
                    bot_id,
                    session_id,
                    deleted,
                } = &event
                {
                    if bot.as_ref() == Some(bot_id) {
                        refresh_sessions = true;
                        refresh_messages = !deleted && sid.as_ref() == Some(session_id);
                        refresh_bots = sid.as_ref() != Some(session_id);
                    } else {
                        refresh_bots = true;
                    }
                }
                let c = client.clone();
                let selected = bot.clone();
                let current = sid.clone();
                // Serialize snapshots so a slower request cannot overwrite a newer event.
                let snapshot = runtime::run(async move {
                    let bots = if refresh_bots {
                        Some(c.list_bots().await?)
                    } else {
                        None
                    };
                    let sessions = if refresh_sessions && let Some(id) = selected {
                        Some(c.list_sessions(Some(&id)).await?)
                    } else {
                        None
                    };
                    let messages = if refresh_messages
                        && !sending
                        && let Some(id) = current
                        && sessions
                            .as_ref()
                            .is_none_or(|rows| rows.iter().any(|s| s.id == id))
                    {
                        Some(c.list_messages(&id, limit).await?)
                    } else {
                        None
                    };
                    Ok((bots, sessions, messages))
                })
                .await;
                let Ok((bots, sessions, messages)) = snapshot else {
                    let _ = this.update(cx, |app, cx| app.start_load_bots(cx));
                    continue;
                };
                if this
                    .update(cx, |app, cx| {
                        if matches!(
                            event,
                            LiveEvent::Members | LiveEvent::Bots | LiveEvent::Sync
                        ) {
                            app.load_members(cx);
                        }
                        if let Some(bots) = bots {
                            let revoked = app
                                .selected_bot_id
                                .as_ref()
                                .is_some_and(|id| !bots.iter().any(|b| &b.id == id));
                            app.bots = bots;
                            app.sync_groups();
                            app.bots_request += 1;
                            if app.overlay == Overlay::Vault && app.vault.as_ref().is_some_and(|v| !app.bots.iter().any(|b| b.id==v.bot && b.owned && !b.shared)) {
                                app.vault = None;
                                app.overlay=Overlay::None;
                            }
                            if app.overlay == Overlay::Memory && !app.bots.iter().any(|b| b.id==app.memory.bot) {
                                app.reset_memory(cx);
                                app.overlay=Overlay::None;
                            }
                            if revoked || (app.selected_bot_id.is_none() && !app.bots.is_empty()) {
                                app.session_request_seq += 1;
                                app.finish_reply();
                                app.session_id = None;
                                app.continuation_token = None;
                                app.messages.clear();
                                app.sessions.clear();
                                app.stop_speaking();
                                app.reset_memory(cx);
                                app.overlay = Overlay::None;
                                app.bot_profile_open = false;
                                app.reply_preview = None;
                                app.attachments.clear();
                                app.composer_field.update(cx, |field, cx| field.clear(cx));
                                app.selected_bot_id = app.bots.first().map(|b| b.id.clone());
                                app.refresh_computer(cx);
                                app.sync_edit_fields_from_selected_bot(cx);
                                app.sync_composer_theme(cx);
                                if let Some(id) = app.selected_bot_id.clone() {
                                    app.load_sessions_for_bot(&id, true, cx);
                                }
                                cx.notify();
                                return;
                            }
                        }
                        cx.notify();
                        if app.selected_bot_id != bot
                            || app.session_request_seq != seq
                            || app.session_id != sid
                        {
                            return;
                        }
                        if let Some(sessions) = sessions {
                            let missing = sid
                                .as_ref()
                                .is_some_and(|id| !sessions.iter().any(|s| &s.id == id));
                            app.sessions = sessions;
                            if missing {
                                app.finish_reply();
                                app.session_request_seq += 1;
                                app.session_id = None;
                                app.continuation_token = None;
                                app.messages.clear();
                                if let Some(next) = app.sessions.first().map(|s| s.id.clone()) {
                                    app.open_existing_session(&next, cx);
                                } else if let Some(id) = bot {
                                    app.create_new_session_for_bot(&id, cx);
                                }
                                return;
                            }
                        }
                        if let Some(resp) = messages
                            && !app.streaming
                            && app.continuation_token == token
                        {
                            let follow = app.chat_at_bottom();
                            app.apply_messages(resp);
                            if follow {
                                app.chat_scroll.scroll_to_bottom();
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
}
