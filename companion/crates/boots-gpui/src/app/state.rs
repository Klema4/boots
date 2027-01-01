//! Plain types the whole app shares: screens, tabs, overlays and one chat line.

use super::*;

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
pub(super) enum BotAction {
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
    pub(super) id: String,
    pub(crate) name: String,
    pub(crate) permanent: bool,
    pub(crate) focus: FocusHandle,
    pub(super) previous_focus: Option<FocusHandle>,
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

impl Overlay {
    /// The name of the dialog for screen readers.
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::None => "",
            Self::CreateBot => "New bot",
            Self::Routine => "Routine",
            Self::Memory => "Memory",
            Self::Vault => "Vault",
            Self::Connectors => "Connectors",
            Self::Settings(_) => "Settings",
            Self::Bot(_) => "Bot",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    User,
    Assistant,
}

#[derive(Clone)]
pub(crate) struct ChatLine {
    pub(super) author: Option<String>,
    pub(crate) routine: Option<boots_client::RoutineTrigger>,
    pub(crate) choices: Option<Choices>,
    pub(crate) seq: Option<i64>,
    pub(crate) role: Role,
    pub(crate) text: String,
    pub(crate) images: Vec<ChatImage>,
    pub(crate) reactions: Vec<String>,
    pub(crate) tool_calls: Vec<ToolActivity>,
    pub(super) dialogue: Option<boots_client::Dialogue>,
    pub(super) tools_expanded: bool,
}

impl ChatLine {
    pub(super) fn assistant(seq: Option<i64>) -> Self {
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

    pub(super) fn apply_delta(&mut self, event: StreamItem) {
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

pub(super) enum ChatDrag {
    Thumb(f32),
    Pan { start: gpui::Pixels, offset: gpui::Pixels },
}
