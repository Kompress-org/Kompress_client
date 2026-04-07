// src/pages/admin_panel/add_logic/logic.rs

use crate::config::binds::Config;
use crate::pages::admin_panel::add_logic::outcome::AddLogicOutcome;
use crate::pages::admin_panel::add_logic::state::AddLogicFocus;
use crate::pages::admin_panel::add_logic::state::AddLogicState;
use crossterm::event::KeyEvent;

pub fn decide_add_logic_action(
    key_event: KeyEvent,
    config: &Config,
    state: &AddLogicState,
) -> AddLogicOutcome {
    if let Some(act) = config.get_general_action(key_event.code, key_event.modifiers) {
        match act.as_ref() {
            "up" | "previous" => AddLogicOutcome::FocusChanged("up".into()),
            "down" | "next" => AddLogicOutcome::FocusChanged("down".into()),
            "select" => match state.current_focus {
                AddLogicFocus::ScriptContentPreview => AddLogicOutcome::EnterFullscreen,
                AddLogicFocus::SaveButton => AddLogicOutcome::SavePressed,
                AddLogicFocus::CancelButton => AddLogicOutcome::CancelPressed,
                _ => AddLogicOutcome::None,
            },
            "esc" => {
                if state.current_focus == AddLogicFocus::InsideScriptContent {
                    AddLogicOutcome::ExitFullscreen
                } else {
                    AddLogicOutcome::None
                }
            }
            _ => AddLogicOutcome::None,
        }
    } else {
        AddLogicOutcome::None
    }
}
