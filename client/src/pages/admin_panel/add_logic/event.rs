// src/pages/admin_panel/add_logic/event.rs
use crate::config::binds::config::Config;
use crate::movement::{move_focus, MovementAction};
use crate::pages::admin_panel::add_logic::nav::SaveLogicResultSender;
use crate::pages::admin_panel::add_logic::state::{AddLogicFocus, AddLogicFormState};
use crate::components::common::text_editor::TextEditor;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use canvas::DataProvider;
use crossterm::event::KeyEvent;

/// Focus traversal order for non-canvas navigation
const ADD_LOGIC_FOCUS_ORDER: [AddLogicFocus; 6] = [
    AddLogicFocus::InputLogicName,
    AddLogicFocus::InputTargetColumn,
    AddLogicFocus::InputDescription,
    AddLogicFocus::ScriptContentPreview,
    AddLogicFocus::SaveButton,
    AddLogicFocus::CancelButton,
];

/// Return true if the event was handled and UI should be redrawn.
pub fn handle_add_logic_event(
    key_event: KeyEvent,
    movement: Option<MovementAction>,
    config: &Config,
    app_state: &mut AppState,
    add_logic_page: &mut AddLogicFormState,
    grpc_client: GrpcClient,
    save_logic_sender: SaveLogicResultSender,
    command_message: &mut String,
) -> bool {
    // 1) Script editor fullscreen mode
    if add_logic_page.state.current_focus == AddLogicFocus::InsideScriptContent {
        match key_event.code {
            crossterm::event::KeyCode::Esc => {
                add_logic_page.state.current_focus = AddLogicFocus::ScriptContentPreview;
                app_state.ui.focus_outside_canvas = true;
                *command_message = "Exited script editing.".to_string();
                return true;
            }
            _ => {
                let changed = {
                    let mut editor_borrow =
                        add_logic_page.state.script_content_editor.borrow_mut();
                    TextEditor::handle_input(
                        &mut editor_borrow,
                        key_event,
                        &add_logic_page.state.editor_keybinding_mode,
                        &mut add_logic_page.state.vim_state,
                    )
                };
                if changed {
                    add_logic_page.state.has_unsaved_changes = true;
                    *command_message = "Script updated".to_string();
                }
                return true;
            }
        }
    }

    // 2) Inside canvas: forward to FormEditor
    let inside_canvas_inputs = matches!(
        add_logic_page.state.current_focus,
        AddLogicFocus::InputLogicName
            | AddLogicFocus::InputTargetColumn
            | AddLogicFocus::InputDescription
    );

    if inside_canvas_inputs {
        if let Some(ma) = movement {
            let last_idx = add_logic_page.editor.data_provider().field_count().saturating_sub(1);
            let at_last = add_logic_page.editor.current_field() >= last_idx;
            if at_last && matches!(ma, MovementAction::Down | MovementAction::Next) {
                add_logic_page.state.last_canvas_field = last_idx;
                add_logic_page.state.current_focus = AddLogicFocus::ScriptContentPreview;
                app_state.ui.focus_outside_canvas = true;
                *command_message = "Moved to Script Preview".to_string();
                return true;
            }
        }

        match add_logic_page.handle_key_event(key_event) {
            canvas::keymap::KeyEventOutcome::Consumed(Some(msg)) => {
                add_logic_page.sync_from_editor();
                if !msg.is_empty() {
                    *command_message = msg;
                }
                return true;
            }
            canvas::keymap::KeyEventOutcome::Consumed(None) => {
                add_logic_page.sync_from_editor();
                return true;
            }
            canvas::keymap::KeyEventOutcome::Pending => return true,
            canvas::keymap::KeyEventOutcome::NotMatched => {}
        }
    }

    // 3) Outside canvas
    if let Some(ma) = movement {
        let mut current = add_logic_page.state.current_focus;
        if move_focus(&ADD_LOGIC_FOCUS_ORDER, &mut current, ma) {
            add_logic_page.state.current_focus = current;
            app_state.ui.focus_outside_canvas = !matches!(
                add_logic_page.state.current_focus,
                AddLogicFocus::InputLogicName
                    | AddLogicFocus::InputTargetColumn
                    | AddLogicFocus::InputDescription
            );
            return true;
        }

        match ma {
            MovementAction::Select => match add_logic_page.state.current_focus {
                AddLogicFocus::ScriptContentPreview => {
                    add_logic_page.state.current_focus = AddLogicFocus::InsideScriptContent;
                    app_state.ui.focus_outside_canvas = false;
                    *command_message = "Fullscreen script editing. Esc to exit.".to_string();
                    return true;
                }
                AddLogicFocus::SaveButton => {
                    if let Some(msg) = add_logic_page.state.save_logic() {
                        *command_message = msg;
                    } else {
                        *command_message = "Saved (no changes)".to_string();
                    }
                    return true;
                }
                AddLogicFocus::CancelButton => {
                    *command_message = "Cancelled Add Logic".to_string();
                    return true;
                }
                _ => {}
            },
            MovementAction::Esc => {
                if add_logic_page.state.current_focus == AddLogicFocus::ScriptContentPreview {
                    add_logic_page.state.current_focus = AddLogicFocus::InputDescription;
                    app_state.ui.focus_outside_canvas = false;
                    *command_message = "Back to Description".to_string();
                    return true;
                }
            }
            _ => {}
        }
    }

    false
}
