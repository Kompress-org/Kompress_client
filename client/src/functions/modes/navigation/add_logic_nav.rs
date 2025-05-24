// src/functions/modes/navigation/add_logic_nav.rs
use crate::config::binds::config::{Config, EditorKeybindingMode};
use crate::state::{
    app::state::AppState,
    pages::add_logic::{AddLogicFocus, AddLogicState},
    app::buffer::AppView,
    app::buffer::BufferState,
};
use crossterm::event::{KeyEvent, KeyCode, KeyModifiers};
use crate::services::GrpcClient;
use tokio::sync::mpsc;
use anyhow::Result;
use common::proto::multieko2::table_script::PostTableScriptRequest;
use crate::components::common::text_editor::TextEditor;
use tui_textarea::Input as TextAreaInput;

pub type SaveLogicResultSender = mpsc::Sender<Result<String>>;

pub fn handle_add_logic_navigation(
    key_event: KeyEvent,
    config: &Config,
    app_state: &mut AppState,
    add_logic_state: &mut AddLogicState,
    is_edit_mode: &mut bool,
    buffer_state: &mut BufferState,
    grpc_client: GrpcClient,
    save_logic_sender: SaveLogicResultSender,
    command_message: &mut String,
) -> bool {
    let mut handled = false;
    let general_action = config.get_general_action(key_event.code, key_event.modifiers);

    if add_logic_state.current_focus == AddLogicFocus::InputScriptContent {
        let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();

        match add_logic_state.editor_keybinding_mode {
            EditorKeybindingMode::Vim => {
                if *is_edit_mode { // App considers textarea to be in "typing" (Insert) mode
                    let changed = TextEditor::handle_input(
                        &mut editor_borrow,
                        key_event,
                        &add_logic_state.editor_keybinding_mode,
                        &mut add_logic_state.vim_state,
                    );
                    if changed { add_logic_state.has_unsaved_changes = true; }

                    // Check if we've transitioned to Normal mode
                    if key_event.code == KeyCode::Esc && TextEditor::is_vim_normal_mode(&add_logic_state.vim_state) {
                        *is_edit_mode = false;
                        *command_message = "VIM: Normal Mode. Tab to navigate.".to_string();
                    }
                    handled = true;
                } else { // App considers textarea to be in "navigation" (Normal) mode
                    match key_event.code {
                        // Keys to enter Vim Insert mode
                        KeyCode::Char('i') | KeyCode::Char('a') | KeyCode::Char('o') |
                        KeyCode::Char('I') | KeyCode::Char('A') | KeyCode::Char('O') => {
                            *is_edit_mode = true;
                            TextEditor::handle_input(
                                &mut editor_borrow, 
                                key_event, 
                                &add_logic_state.editor_keybinding_mode, 
                                &mut add_logic_state.vim_state
                            );
                            *command_message = "VIM: Insert Mode.".to_string();
                            handled = true;
                        }
                        _ => {
                            if general_action.is_none() {
                                let changed = TextEditor::handle_input(
                                    &mut editor_borrow,
                                    key_event,
                                    &add_logic_state.editor_keybinding_mode,
                                    &mut add_logic_state.vim_state,
                                );
                                if changed { add_logic_state.has_unsaved_changes = true; }
                                handled = true;
                            }
                        }
                    }
                }
            }
            EditorKeybindingMode::Emacs | EditorKeybindingMode::Default => {
                if *is_edit_mode {
                    if key_event.code == KeyCode::Esc && key_event.modifiers == KeyModifiers::NONE {
                        *is_edit_mode = false;
                        *command_message = "Exited script edit. Tab to navigate.".to_string();
                        handled = true;
                    } else if general_action.is_some() && (general_action.unwrap() == "next_field" || general_action.unwrap() == "prev_field") {
                        let changed = TextEditor::handle_input(
                            &mut editor_borrow, 
                            key_event, 
                            &add_logic_state.editor_keybinding_mode, 
                            &mut add_logic_state.vim_state
                        );
                        if changed { add_logic_state.has_unsaved_changes = true; }
                        handled = true;
                    } else {
                        let changed = TextEditor::handle_input(
                            &mut editor_borrow, 
                            key_event, 
                            &add_logic_state.editor_keybinding_mode, 
                            &mut add_logic_state.vim_state
                        );
                        if changed { add_logic_state.has_unsaved_changes = true; }
                        handled = true;
                    }
                }
            }
        }
        if handled { return true; }
    }

    // If not handled above (e.g., Tab/Shift+Tab, or Enter when script content not in edit mode),
    // process general application-level actions.
    let action_str = general_action.map(String::from);
    match action_str.as_deref() {
        Some("exit_view") | Some("cancel_action") => {
            buffer_state.update_history(AppView::Admin);
            app_state.ui.show_add_logic = false;
            *command_message = "Exited Add Logic".to_string();
            *is_edit_mode = false;
            handled = true;
        }
        Some("next_field") | Some("prev_field") => {
            let is_next = action_str.as_deref() == Some("next_field");
            let previous_focus = add_logic_state.current_focus;

            add_logic_state.current_focus = if is_next {
                match add_logic_state.current_focus {
                    AddLogicFocus::InputLogicName => AddLogicFocus::InputTargetColumn,
                    AddLogicFocus::InputTargetColumn => AddLogicFocus::InputDescription,
                    AddLogicFocus::InputDescription => AddLogicFocus::InputScriptContent,
                    AddLogicFocus::InputScriptContent => AddLogicFocus::SaveButton,
                    AddLogicFocus::SaveButton => AddLogicFocus::CancelButton,
                    AddLogicFocus::CancelButton => AddLogicFocus::InputLogicName,
                }
            } else {
                match add_logic_state.current_focus {
                    AddLogicFocus::InputLogicName => AddLogicFocus::CancelButton,
                    AddLogicFocus::InputTargetColumn => AddLogicFocus::InputLogicName,
                    AddLogicFocus::InputDescription => AddLogicFocus::InputTargetColumn,
                    AddLogicFocus::InputScriptContent => AddLogicFocus::InputDescription,
                    AddLogicFocus::SaveButton => AddLogicFocus::InputScriptContent,
                    AddLogicFocus::CancelButton => AddLogicFocus::SaveButton,
                }
            };

            if add_logic_state.current_focus == AddLogicFocus::InputScriptContent {
                *is_edit_mode = false;
                let mode_hint = match add_logic_state.editor_keybinding_mode {
                    EditorKeybindingMode::Vim => "'i'/'a'/'o' to insert",
                    _ => "Enter/Ctrl+E to edit",
                };
                *command_message = format!("Focus: Script Content. Press {} or Tab.", mode_hint);
            } else if matches!(add_logic_state.current_focus, AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription) {
                *is_edit_mode = true;
                 *command_message = format!("Focus: {:?}. Edit mode ON.", add_logic_state.current_focus);
            } else {
                *is_edit_mode = false;
                 *command_message = format!("Focus: {:?}", add_logic_state.current_focus);
            }

            app_state.ui.focus_outside_canvas = !matches!(
                add_logic_state.current_focus,
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent
            );
            handled = true;
        }
        Some("select") => {
            match add_logic_state.current_focus {
                AddLogicFocus::InputScriptContent => {
                    *is_edit_mode = true;
                    let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                    match add_logic_state.editor_keybinding_mode {
                        EditorKeybindingMode::Vim => {
                            TextEditor::handle_input(
                                &mut editor_borrow,
                                KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
                                &add_logic_state.editor_keybinding_mode,
                                &mut add_logic_state.vim_state,
                            );
                            *command_message = "VIM: Insert Mode.".to_string();
                        }
                        _ => {
                            *command_message = "Entered script edit mode.".to_string();
                        }
                    }
                    handled = true;
                }
                AddLogicFocus::SaveButton => { handled = true; }
                AddLogicFocus::CancelButton => { *is_edit_mode = false; handled = true; }
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription => {
                    *is_edit_mode = !*is_edit_mode;
                    *command_message = format!("Field edit mode: {}", if *is_edit_mode { "ON" } else { "OFF" });
                    handled = true;
                }
            }
        }
        Some("toggle_edit_mode") => {
            match add_logic_state.current_focus {
                AddLogicFocus::InputScriptContent => {
                    let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                    match add_logic_state.editor_keybinding_mode {
                        EditorKeybindingMode::Vim => {
                            if *is_edit_mode {
                                TextEditor::handle_input(
                                    &mut editor_borrow,
                                    KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
                                    &add_logic_state.editor_keybinding_mode,
                                    &mut add_logic_state.vim_state,
                                );
                                if TextEditor::is_vim_normal_mode(&add_logic_state.vim_state) {
                                    *is_edit_mode = false;
                                    *command_message = "VIM: Normal Mode. Tab to navigate.".to_string();
                                } else {
                                    *command_message = "VIM: Still in Insert Mode (toggle error?).".to_string();
                                }
                            } else {
                                TextEditor::handle_input(
                                    &mut editor_borrow,
                                    KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
                                    &add_logic_state.editor_keybinding_mode,
                                    &mut add_logic_state.vim_state,
                                );
                                *is_edit_mode = true;
                                *command_message = "VIM: Insert Mode.".to_string();
                            }
                        }
                        _ => {
                            *is_edit_mode = !*is_edit_mode;
                            *command_message = format!("Script edit mode: {}", if *is_edit_mode { "ON" } else { "OFF. Tab to navigate." });
                        }
                    }
                    handled = true;
                }
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription => {
                    *is_edit_mode = !*is_edit_mode;
                    *command_message = format!("Canvas field edit mode: {}", if *is_edit_mode { "ON" } else { "OFF" });
                    handled = true;
                }
                _ => { *command_message = "Cannot toggle edit mode here.".to_string(); handled = true; }
            }
        }
        _ => {
            if add_logic_state.current_focus == AddLogicFocus::InputScriptContent &&
               !*is_edit_mode &&
               add_logic_state.editor_keybinding_mode == EditorKeybindingMode::Vim {
                let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                let changed = TextEditor::handle_input(
                    &mut editor_borrow, 
                    key_event, 
                    &add_logic_state.editor_keybinding_mode, 
                    &mut add_logic_state.vim_state
                );
                if changed { add_logic_state.has_unsaved_changes = true; }
                handled = true;
            }
        }
    }
    handled
}
