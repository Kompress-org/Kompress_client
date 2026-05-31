// tests/common/mod.rs
// Test helpers for contract tests.
// Keep these test-local so the main codebase stays clean.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use client::config::binds::config::{
    ColorsConfig, CommandAliases, Config, EditorConfig, ModeKeybindings,
};
use client::dialog::state::DialogData;
use client::focus_manager::{FocusIntent, FocusManager, FocusTarget};
use client::picker::PickerData;
use client::state::app::state::AppState;
use std::collections::HashMap;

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

pub fn config_with_bindings(configure: impl FnOnce(&mut ModeKeybindings)) -> Config {
    let mut keybindings = ModeKeybindings::default();
    configure(&mut keybindings);

    Config {
        keybindings,
        colors: ColorsConfig::default(),
        editor: EditorConfig::default(),
        commands: CommandAliases::default(),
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
    )
    .expect("test AppState should initialize")
}

pub trait FocusManagerTestExt {
    fn register_page(&mut self, targets: Vec<FocusTarget>);
    fn next(&mut self);
    fn prev(&mut self);
    fn set_focus(&mut self, target: FocusTarget);
    fn open_overlay(&mut self, target: FocusTarget);
    fn close_overlay(&mut self, target: FocusTarget);
    fn toggle_overlay(&mut self, target: FocusTarget);
    fn show_dialog(&mut self, data: DialogData);
    fn show_picker(&mut self, data: PickerData);
    fn hide_dialog(&mut self);
    fn clear_overlay(&mut self);
    fn exit_canvas_forward(&mut self);
    fn exit_canvas_backward(&mut self);
    fn enter_section(&mut self, item_count: usize);
    fn enter_section_at(&mut self, section_id: usize, item_count: usize, item_index: usize);
    fn leave_section(&mut self);
    fn focus_canvas(&mut self);
    fn focus_buttons(&mut self);
    fn add_target(&mut self, target: FocusTarget);
    fn remove_target(&mut self, target: &FocusTarget);
    fn picker_push_char(&mut self, ch: char) -> bool;
    fn picker_pop_char(&mut self) -> bool;
}

impl FocusManagerTestExt for FocusManager {
    fn register_page(&mut self, targets: Vec<FocusTarget>) {
        self.apply_focus_intent(FocusIntent::RegisterPage(targets));
    }

    fn next(&mut self) {
        self.apply_focus_intent(FocusIntent::Next);
    }

    fn prev(&mut self) {
        self.apply_focus_intent(FocusIntent::Prev);
    }

    fn set_focus(&mut self, target: FocusTarget) {
        self.apply_focus_intent(FocusIntent::Set(target));
    }

    fn open_overlay(&mut self, target: FocusTarget) {
        self.apply_focus_intent(FocusIntent::Open(target));
    }

    fn close_overlay(&mut self, target: FocusTarget) {
        self.apply_focus_intent(FocusIntent::Close(target));
    }

    fn toggle_overlay(&mut self, target: FocusTarget) {
        self.apply_focus_intent(FocusIntent::Toggle(target));
    }

    fn show_dialog(&mut self, data: DialogData) {
        self.apply_focus_intent(FocusIntent::ShowDialog(data));
    }

    fn show_picker(&mut self, data: PickerData) {
        self.apply_focus_intent(FocusIntent::ShowPicker(data));
    }

    fn hide_dialog(&mut self) {
        self.apply_focus_intent(FocusIntent::ClearOverlay);
    }

    fn clear_overlay(&mut self) {
        self.apply_focus_intent(FocusIntent::ClearOverlay);
    }

    fn exit_canvas_forward(&mut self) {
        self.apply_focus_intent(FocusIntent::ExitCanvasForward);
    }

    fn exit_canvas_backward(&mut self) {
        self.apply_focus_intent(FocusIntent::ExitCanvasBackward);
    }

    fn enter_section(&mut self, item_count: usize) {
        self.apply_focus_intent(FocusIntent::EnterSection { item_count });
    }

    fn enter_section_at(&mut self, section_id: usize, item_count: usize, item_index: usize) {
        self.apply_focus_intent(FocusIntent::RegisterPageAndEnterSection {
            targets: self.targets().to_vec(),
            section: section_id,
            item_count,
            item: item_index,
        });
    }

    fn leave_section(&mut self) {
        self.apply_focus_intent(FocusIntent::LeaveSection);
    }

    fn focus_canvas(&mut self) {
        if let Some(target) = self
            .targets()
            .iter()
            .find(|target| target.is_canvas() && target.is_top_level_navigable())
            .cloned()
        {
            self.apply_focus_intent(FocusIntent::Set(target));
        }
    }

    fn focus_buttons(&mut self) {
        if let Some(target) = self
            .targets()
            .iter()
            .find(|target| target.is_button())
            .cloned()
        {
            self.apply_focus_intent(FocusIntent::Set(target));
        }
    }

    fn add_target(&mut self, target: FocusTarget) {
        let mut targets = self.targets().to_vec();
        if !targets.contains(&target) {
            targets.push(target);
        }
        self.apply_focus_intent(FocusIntent::RegisterPage(targets));
    }

    fn remove_target(&mut self, target: &FocusTarget) {
        let targets = self
            .targets()
            .iter()
            .filter(|candidate| *candidate != target)
            .cloned()
            .collect();
        self.apply_focus_intent(FocusIntent::RegisterPage(targets));
    }

    fn picker_push_char(&mut self, ch: char) -> bool {
        self.with_picker_mut(|picker| picker.push_char(ch)).is_some()
    }

    fn picker_pop_char(&mut self) -> bool {
        self.with_picker_mut(PickerData::pop_char).is_some()
    }
}
