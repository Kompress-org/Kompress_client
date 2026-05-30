// src/focus_manager/target.rs

/// Every focusable element in the application.
/// When you add a new focusable thing, add it here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FocusTarget {
    // Canvas / Form Fields
    /// A field in a form canvas (index into field list)
    CanvasField(usize),
    /// A canvas-capable target that is only reachable via direct focus changes.
    /// It participates in canvas keymaps but is skipped by normal top-level traversal.
    InternalCanvasField(usize),
    // Page UI Elements (buttons, tabs, etc.)
    /// A button or interactive element identified by name
    Button(usize),
    /// A focusable section/region (e.g., profiles pane, tables pane)
    /// Can be "entered" to navigate within using SectionItem
    Section(usize),
    /// An item inside an entered section (navigated with up/down)
    SectionItem { section: usize, item: usize },
    // Global / Overlay Elements
    /// Sidebar navigation (future)
    Sidebar,
    /// Command bar input (:command mode)
    CommandBar,
    /// A button in an active dialog
    DialogButton(usize),
    /// Picker overlay
    Picker,
    /// Search palette input
    SearchPalette,
    /// Find File palette input
    FindFilePalette,
}

pub type TuiFocusTarget = tui_pages::FocusTarget<OverlayKind>;

/// Keybinding modes - matches config/binds/config.rs ModeKeybindings
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    General,
    Nor,
    Ins,
    Sel,
    Palette,
    Picker,
    Command,
    Common,
    Global,
}

impl FocusTarget {
    pub fn to_tui(&self) -> TuiFocusTarget {
        match self {
            FocusTarget::CanvasField(index) => tui_pages::FocusTarget::CanvasField(*index),
            FocusTarget::InternalCanvasField(index) => {
                tui_pages::FocusTarget::InternalCanvasField(*index)
            }
            FocusTarget::Button(index) => tui_pages::FocusTarget::Button(*index),
            FocusTarget::Section(index) => tui_pages::FocusTarget::Section(*index),
            FocusTarget::SectionItem { section, item } => tui_pages::FocusTarget::SectionItem {
                section: *section,
                item: *item,
            },
            FocusTarget::Sidebar => tui_pages::FocusTarget::Overlay(OverlayKind::Sidebar),
            FocusTarget::CommandBar => tui_pages::FocusTarget::Overlay(OverlayKind::CommandBar),
            FocusTarget::DialogButton(index) => tui_pages::FocusTarget::ModalItem(*index),
            FocusTarget::Picker => tui_pages::FocusTarget::Overlay(OverlayKind::Picker),
            FocusTarget::SearchPalette => {
                tui_pages::FocusTarget::Overlay(OverlayKind::SearchPalette)
            }
            FocusTarget::FindFilePalette => {
                tui_pages::FocusTarget::Overlay(OverlayKind::FindFilePalette)
            }
        }
    }

    pub fn from_tui(target: TuiFocusTarget) -> Self {
        match target {
            tui_pages::FocusTarget::CanvasField(index) => FocusTarget::CanvasField(index),
            tui_pages::FocusTarget::InternalCanvasField(index) => {
                FocusTarget::InternalCanvasField(index)
            }
            tui_pages::FocusTarget::Button(index) => FocusTarget::Button(index),
            tui_pages::FocusTarget::Section(index) => FocusTarget::Section(index),
            tui_pages::FocusTarget::SectionItem { section, item } => {
                FocusTarget::SectionItem { section, item }
            }
            tui_pages::FocusTarget::Overlay(kind) => Self::kind_to_focus_target(kind),
            tui_pages::FocusTarget::ModalItem(index) => FocusTarget::DialogButton(index),
            tui_pages::FocusTarget::Custom(_) => FocusTarget::CommandBar,
        }
    }

    fn kind_to_focus_target(kind: OverlayKind) -> Self {
        match kind {
            OverlayKind::CommandBar => FocusTarget::CommandBar,
            OverlayKind::SearchPalette => FocusTarget::SearchPalette,
            OverlayKind::FindFilePalette => FocusTarget::FindFilePalette,
            OverlayKind::Sidebar => FocusTarget::Sidebar,
            OverlayKind::Picker => FocusTarget::Picker,
        }
    }

    // EDIT THIS TO ADD NEW ELEMENT MOVEMENT TYPE
    /// Get the mode stack hint for InputPipeline
    pub fn mode_hint(&self) -> ModeHint {
        use KeyMode::*;

        match self {
            FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_) => {
                ModeHint::Canvas(&[Common, Global])
            }

            FocusTarget::CommandBar => ModeHint::Stack(&[Command]),
            FocusTarget::FindFilePalette => ModeHint::Stack(&[Palette, Command]),

            FocusTarget::Button(_) => ModeHint::Stack(&[General, Global]),
            FocusTarget::Section(_) => ModeHint::Stack(&[General, Global]),
            FocusTarget::SectionItem { .. } => ModeHint::Stack(&[General, Global]),
            FocusTarget::DialogButton(_) => ModeHint::Stack(&[General, Global]),
            FocusTarget::Picker => ModeHint::Stack(&[Picker, Global]),
            FocusTarget::SearchPalette => ModeHint::Stack(&[General, Global]),
            FocusTarget::Sidebar => ModeHint::Stack(&[General, Global]),
        }
    }

    /// Returns true if this target is a canvas field
    pub fn is_canvas(&self) -> bool {
        matches!(
            self,
            FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)
        )
    }

    pub fn is_top_level_navigable(&self) -> bool {
        !matches!(self, FocusTarget::InternalCanvasField(_))
    }

    /// Returns true if this target is a UI button
    pub fn is_button(&self) -> bool {
        matches!(self, FocusTarget::Button(_))
    }

    /// Returns true if this target is an overlay element
    pub fn is_overlay(&self) -> bool {
        matches!(
            self,
            FocusTarget::Sidebar
                | FocusTarget::CommandBar
                | FocusTarget::DialogButton(_)
                | FocusTarget::Picker
                | FocusTarget::SearchPalette
                | FocusTarget::FindFilePalette
        )
    }

    /// Alias for is_overlay (backward compat)
    pub fn is_global(&self) -> bool {
        self.is_overlay()
    }

    /// Convert FocusTarget to OverlayFocus if applicable
    /// Returns None if target is not an overlay type
    pub fn to_overlay(&self) -> Option<OverlayKind> {
        match self {
            FocusTarget::CommandBar => Some(OverlayKind::CommandBar),
            FocusTarget::SearchPalette => Some(OverlayKind::SearchPalette),
            FocusTarget::FindFilePalette => Some(OverlayKind::FindFilePalette),
            FocusTarget::Sidebar => Some(OverlayKind::Sidebar),
            _ => None,
        }
    }
}

/// Overlay types - used internally by FocusManager
/// Dialog is special because it carries state (buttons)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayKind {
    CommandBar,
    SearchPalette,
    FindFilePalette,
    Sidebar,
    Picker,
}

impl KeyMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            KeyMode::General => "general",
            KeyMode::Nor => "nor",
            KeyMode::Ins => "ins",
            KeyMode::Sel => "sel",
            KeyMode::Palette => "palette",
            KeyMode::Picker => "picker",
            KeyMode::Command => "command",
            KeyMode::Common => "common",
            KeyMode::Global => "global",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeHint {
    /// Canvas - resolves INS/NOR from app_state, then suffix
    Canvas(&'static [KeyMode]),
    /// Explicit full stack
    Stack(&'static [KeyMode]),
}
