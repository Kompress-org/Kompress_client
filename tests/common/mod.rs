// tests/common/mod.rs
// Test helpers for contract tests.
// Keep these test-local so the main codebase stays clean.

use client::config::binds::config::{
    AppKeybindings, ColorsConfig, CommandAliases, Config, EditorConfig,
};
use client::dialog::state::DialogData;
use client::focus_manager::ClientFocusManager;
use client::focus_manager::{Control, FocusIntent, FocusManagerExt, FocusTarget, OverlayPayload};
use client::picker::PickerData;
use client::state::app::state::AppState;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use std::collections::HashMap;

pub type FocusManager = tui_pages::FocusManager<Control, OverlayPayload>;

/// Create a KeyEvent for testing
pub fn key_event(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

/// Create a plain char KeyEvent (no modifiers)
pub fn char_key(c: char) -> KeyEvent {
    key_event(KeyCode::Char(c), KeyModifiers::empty())
}

/// Create a shift+char KeyEvent
pub fn shift_key(c: char) -> KeyEvent {
    key_event(KeyCode::Char(c), KeyModifiers::SHIFT)
}

pub fn input_orchestrator() -> &'static mut ClientFocusManager {
    let focus_manager = Box::leak(Box::new(FocusManager::new()));
    focus_manager
}

pub fn config_with_bindings(configure: impl FnOnce(&mut AppKeybindings)) -> Config {
    let mut keybindings = AppKeybindings::default();
    configure(&mut keybindings);

    Config {
        keybindings,
        colors: ColorsConfig::default(),
        i18n: Default::default(),
        editor: EditorConfig::default(),
        picker: Default::default(),
        key_menu: Default::default(),
        ledger: Default::default(),
        ui_guide: Default::default(),
        commands: CommandAliases::default(),
        date_words: Default::default(),
        storage: Default::default(),
    }
}

pub fn bind(mode: &mut HashMap<String, Vec<String>>, action: &str, bindings: &[&str]) {
    mode.insert(
        action.to_string(),
        bindings.iter().map(|binding| binding.to_string()).collect(),
    );
}

pub fn app_state() -> AppState {
    AppState::new(
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
        tokio::sync::mpsc::channel(1).0,
    )
    .expect("test AppState should initialize")
}

pub trait FocusManagerTestExt {
    fn register_client_page(&mut self, targets: Vec<FocusTarget>);
    fn next_client(&mut self);
    fn prev_client(&mut self);
    fn set_client_focus(&mut self, target: FocusTarget);
    fn open_client_overlay(&mut self, target: FocusTarget);
    fn close_client_overlay(&mut self, target: FocusTarget);
    fn toggle_client_overlay(&mut self, target: FocusTarget);
    fn show_dialog(&mut self, data: DialogData);
    fn show_picker(&mut self, data: PickerData);
    fn hide_dialog(&mut self);
    fn clear_overlay(&mut self);
    fn exit_canvas_forward(&mut self);
    fn exit_canvas_backward(&mut self);
    fn enter_section(&mut self, item_count: usize);
    fn enter_section_at(
        &mut self,
        section_id: tui_pages::SectionId,
        item_count: usize,
        item_index: usize,
    );
    fn leave_section(&mut self);
    fn current_section(&self) -> Option<(tui_pages::SectionId, usize)>;
    fn focus_canvas(&mut self);
    fn focus_buttons(&mut self);
    fn add_client_target(&mut self, target: FocusTarget);
    fn remove_client_target(&mut self, target: &FocusTarget);
    fn picker_push_char(&mut self, ch: char) -> bool;
    fn picker_pop_char(&mut self) -> bool;
}

impl FocusManagerTestExt for FocusManager {
    fn register_client_page(&mut self, targets: Vec<FocusTarget>) {
        self.register_page(targets);
    }

    fn next_client(&mut self) {
        self.apply_client_focus_intent(FocusIntent::Next);
    }

    fn prev_client(&mut self) {
        self.apply_client_focus_intent(FocusIntent::Prev);
    }

    fn set_client_focus(&mut self, target: FocusTarget) {
        self.apply_client_focus_intent(client::focus_manager::focus_set(target));
    }

    fn open_client_overlay(&mut self, target: FocusTarget) {
        self.apply_client_focus_intent(client::focus_manager::focus_open(target));
    }

    fn close_client_overlay(&mut self, target: FocusTarget) {
        self.apply_client_focus_intent(client::focus_manager::focus_close(target));
    }

    fn toggle_client_overlay(&mut self, target: FocusTarget) {
        self.apply_client_focus_intent(FocusIntent::Toggle(target));
    }

    fn show_dialog(&mut self, data: DialogData) {
        self.apply_client_focus_intent(client::focus_manager::show_dialog(data));
    }

    fn show_picker(&mut self, data: PickerData) {
        self.apply_client_focus_intent(client::focus_manager::show_picker(data));
    }

    fn hide_dialog(&mut self) {
        self.apply_client_focus_intent(FocusIntent::ClearOverlay);
    }

    fn clear_overlay(&mut self) {
        self.apply_client_focus_intent(FocusIntent::ClearOverlay);
    }

    fn exit_canvas_forward(&mut self) {
        self.apply_client_focus_intent(FocusIntent::ExitCanvasForward);
    }

    fn exit_canvas_backward(&mut self) {
        self.apply_client_focus_intent(FocusIntent::ExitCanvasBackward);
    }

    fn enter_section(&mut self, item_count: usize) {
        self.apply_client_focus_intent(FocusIntent::EnterSection { item_count });
    }

    fn enter_section_at(
        &mut self,
        section_id: tui_pages::SectionId,
        item_count: usize,
        item_index: usize,
    ) {
        self.apply_client_focus_intent(FocusIntent::RegisterPageAndEnterSection {
            targets: self.client_targets(),
            section: section_id,
            item_count,
            item: item_index,
        });
    }

    fn leave_section(&mut self) {
        self.apply_client_focus_intent(FocusIntent::LeaveSection);
    }

    fn current_section(&self) -> Option<(tui_pages::SectionId, usize)> {
        match self.current_target()? {
            FocusTarget::SectionItem { section, item } => Some((section, item)),
            _ => None,
        }
    }

    fn focus_canvas(&mut self) {
        if let Some(target) = self
            .client_targets()
            .into_iter()
            .find(|target| target.is_canvas() && target.is_top_level_navigable())
        {
            self.apply_client_focus_intent(client::focus_manager::focus_set(target));
        }
    }

    fn focus_buttons(&mut self) {
        if let Some(target) = self
            .client_targets()
            .into_iter()
            .find(|target| target.is_button())
        {
            self.apply_client_focus_intent(client::focus_manager::focus_set(target));
        }
    }

    fn add_client_target(&mut self, target: FocusTarget) {
        let mut targets = self.client_targets();
        if !targets.contains(&target) {
            targets.push(target);
        }
        self.register_page(targets);
    }

    fn remove_client_target(&mut self, target: &FocusTarget) {
        let targets = self
            .client_targets()
            .into_iter()
            .filter(|candidate| *candidate != *target)
            .collect();
        self.register_page(targets);
    }

    fn picker_push_char(&mut self, ch: char) -> bool {
        self.with_picker_mut(|picker| picker.push_char(ch))
            .is_some()
    }

    fn picker_pop_char(&mut self) -> bool {
        self.with_picker_mut(PickerData::pop_char).is_some()
    }
}

pub fn buffer_state(
    view: client::buffer::AppView,
) -> (client::buffer::BufferState, client::buffer::PaneEditors) {
    (
        client::buffer::BufferState::new(view),
        client::buffer::PaneEditors::default(),
    )
}

use client::executor::{action::AppAction, handler::PageOutcome};

pub trait PageOutcomeExt {
    fn app_action(&self) -> Option<AppAction>;
    fn focus_intent(&self) -> Option<FocusIntent>;
}

impl PageOutcomeExt for PageOutcome {
    fn app_action(&self) -> Option<AppAction> {
        self.effects
            .iter()
            .find(|action| !matches!(action, AppAction::Ui(_)))
            .cloned()
    }

    fn focus_intent(&self) -> Option<FocusIntent> {
        self.effects.iter().find_map(|action| match action {
            AppAction::Ui(tui_pages::TuiEffect::Focus(intent)) => Some(intent.clone()),
            _ => None,
        })
    }
}
