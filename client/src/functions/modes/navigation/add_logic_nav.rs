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
use crate::components::common::text_editor::TextEditor;
use crate::services::ui_service::UiService;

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
    // === FULLSCREEN SCRIPT EDITING - COMPLETE ISOLATION ===
    if add_logic_state.current_focus == AddLogicFocus::InsideScriptContent {
        
        // === AUTOCOMPLETE HANDLING ===
        if add_logic_state.script_editor_autocomplete_active {
            match key_event.code {
                KeyCode::Char(c) if c.is_alphanumeric() || c == '_' => {
                    // Update filter text first
                    add_logic_state.script_editor_filter_text.push(c);
                    add_logic_state.update_script_editor_suggestions();

                    // Then handle editor input
                    {
                        let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                        TextEditor::handle_input(
                            &mut editor_borrow,
                            key_event,
                            &add_logic_state.editor_keybinding_mode,
                            &mut add_logic_state.vim_state,
                        );
                    } // Drop editor borrow

                    *command_message = format!("Filtering: @{}", add_logic_state.script_editor_filter_text);
                    return true;
                }
                KeyCode::Backspace => {
                    if !add_logic_state.script_editor_filter_text.is_empty() {
                        // Remove last character from filter
                        add_logic_state.script_editor_filter_text.pop();
                        add_logic_state.update_script_editor_suggestions();

                        // Then handle editor input
                        {
                            let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                            TextEditor::handle_input(
                                &mut editor_borrow,
                                key_event,
                                &add_logic_state.editor_keybinding_mode,
                                &mut add_logic_state.vim_state,
                            );
                        } // Drop editor borrow

                        *command_message = if add_logic_state.script_editor_filter_text.is_empty() {
                            "Autocomplete: @".to_string()
                        } else {
                            format!("Filtering: @{}", add_logic_state.script_editor_filter_text)
                        };
                    } else {
                        // Check if we're deleting the @ trigger
                        let should_deactivate = if let Some((trigger_line, trigger_col)) = add_logic_state.script_editor_trigger_position {
                            let current_cursor = {
                                let editor_borrow = add_logic_state.script_content_editor.borrow();
                                editor_borrow.cursor()
                            };
                            current_cursor.0 == trigger_line && current_cursor.1 == trigger_col + 1
                        } else {
                            false
                        };

                        if should_deactivate {
                            add_logic_state.deactivate_script_editor_autocomplete();
                            *command_message = "Autocomplete cancelled".to_string();
                        }

                        // Handle editor input
                        {
                            let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                            TextEditor::handle_input(
                                &mut editor_borrow,
                                key_event,
                                &add_logic_state.editor_keybinding_mode,
                                &mut add_logic_state.vim_state,
                            );
                        } // Drop editor borrow
                    }
                    return true;
                }
                KeyCode::Tab | KeyCode::Down => {
                    // Navigate suggestions down
                    if !add_logic_state.script_editor_suggestions.is_empty() {
                        let current = add_logic_state.script_editor_selected_suggestion_index.unwrap_or(0);
                        let next = (current + 1) % add_logic_state.script_editor_suggestions.len();
                        add_logic_state.script_editor_selected_suggestion_index = Some(next);
                        *command_message = format!("Selected: {}", add_logic_state.script_editor_suggestions[next]);
                    }
                    return true; // Consume the key
                }
                KeyCode::Up => {
                    // Navigate suggestions up
                    if !add_logic_state.script_editor_suggestions.is_empty() {
                        let current = add_logic_state.script_editor_selected_suggestion_index.unwrap_or(0);
                        let prev = if current == 0 {
                            add_logic_state.script_editor_suggestions.len() - 1
                        } else {
                            current - 1
                        };
                        add_logic_state.script_editor_selected_suggestion_index = Some(prev);
                        *command_message = format!("Selected: {}", add_logic_state.script_editor_suggestions[prev]);
                    }
                    return true; // Consume the key
                }
                KeyCode::Enter => {
                    // Select current suggestion
                    if let Some(selected_idx) = add_logic_state.script_editor_selected_suggestion_index {
                        if let Some(suggestion) = add_logic_state.script_editor_suggestions.get(selected_idx).cloned() {
                            // Get trigger position and filter length
                            let trigger_pos = add_logic_state.script_editor_trigger_position;
                            let filter_len = add_logic_state.script_editor_filter_text.len();

                            // Check if this is a table name selection
                            let is_table_selection = add_logic_state.is_table_name_suggestion(&suggestion);

                            // Deactivate current autocomplete first
                            add_logic_state.deactivate_script_editor_autocomplete();
                            add_logic_state.has_unsaved_changes = true;

                            // Replace text in editor
                            if let Some(pos) = trigger_pos {
                                let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                                replace_autocomplete_text(
                                    &mut editor_borrow,
                                    pos,
                                    filter_len,
                                    &suggestion,
                                );

                                // If it's a table selection, append "." and trigger column autocomplete
                                if is_table_selection {
                                    editor_borrow.insert_str(".");
                                    
                                    // Get the new cursor position (after table name and dot)
                                    let new_cursor = editor_borrow.cursor();
                                    drop(editor_borrow); // Release the borrow
                                    
                                    // Set up for column autocomplete
                                    add_logic_state.script_editor_trigger_position = Some(new_cursor);
                                    add_logic_state.script_editor_autocomplete_active = true;
                                    add_logic_state.script_editor_filter_text.clear();
                                    add_logic_state.trigger_column_autocomplete_for_table(suggestion.clone());
                                    
                                    // Initiate async column fetch
                                    let profile_name = add_logic_state.profile_name.clone();
                                    let table_name = suggestion.clone();
                                    let mut client_clone = grpc_client.clone();
                                    
                                    tokio::spawn(async move {
                                        match UiService::fetch_columns_for_table(&mut client_clone, &profile_name, &table_name).await {
                                            Ok(columns) => {
                                                // Note: In a real implementation, you'd need to send this back to the main thread
                                                // For now, we'll handle this synchronously in the main thread
                                            }
                                            Err(e) => {
                                                tracing::error!("Failed to fetch columns for {}.{}: {}", profile_name, table_name, e);
                                            }
                                        }
                                    });
                                    
                                    *command_message = format!("Selected table '{}', fetching columns...", suggestion);
                                } else {
                                    *command_message = format!("Inserted: {}", suggestion);
                                }
                            }
                            return true; // Consume the key
                        }
                    }

                    // If no suggestion selected, pass Enter to editor
                    add_logic_state.deactivate_script_editor_autocomplete();
                    {
                        let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                        TextEditor::handle_input(
                            &mut editor_borrow,
                            key_event,
                            &add_logic_state.editor_keybinding_mode,
                            &mut add_logic_state.vim_state,
                        );
                    }
                    return true;
                }
                KeyCode::Esc => {
                    // Cancel autocomplete first
                    add_logic_state.deactivate_script_editor_autocomplete();
                    *command_message = "Autocomplete cancelled".to_string();

                    // Then handle normal Esc behavior (vim mode, exit script, etc.)
                    // Fall through to normal Esc handling below
                }
                _ => {
                    // Other keys deactivate autocomplete and pass through
                    add_logic_state.deactivate_script_editor_autocomplete();
                    *command_message = "Autocomplete cancelled".to_string();

                    // Pass key to editor
                    {
                        let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                        TextEditor::handle_input(
                            &mut editor_borrow,
                            key_event,
                            &add_logic_state.editor_keybinding_mode,
                            &mut add_logic_state.vim_state,
                        );
                    }
                    return true;
                }
            }
        }

        // === AUTOCOMPLETE TRIGGER ===
        if key_event.code == KeyCode::Char('@') && key_event.modifiers == KeyModifiers::NONE {
            // Only trigger in insert mode for Vim, or always for other modes
            let should_trigger = match add_logic_state.editor_keybinding_mode {
                EditorKeybindingMode::Vim => *is_edit_mode, // Only in Vim insert mode
                _ => true, // Always for non-Vim modes when editing
            };

            if should_trigger {
                // Get cursor position before inserting @
                let cursor_before = {
                    let editor_borrow = add_logic_state.script_content_editor.borrow();
                    editor_borrow.cursor()
                };

                // Handle editor input first
                {
                    let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                    TextEditor::handle_input(
                        &mut editor_borrow,
                        key_event,
                        &add_logic_state.editor_keybinding_mode,
                        &mut add_logic_state.vim_state,
                    );
                } // Drop editor borrow

                // Activate autocomplete at the @ position
                add_logic_state.script_editor_trigger_position = Some(cursor_before);
                add_logic_state.script_editor_autocomplete_active = true;
                add_logic_state.script_editor_filter_text.clear();
                add_logic_state.update_script_editor_suggestions();
                add_logic_state.has_unsaved_changes = true;

                *command_message = "Autocomplete: @ (Tab/↑↓ to navigate, Enter to select, Esc to cancel)".to_string();
                return true;
            }
        }

        // Handle ONLY Escape to exit fullscreen mode
        if key_event.code == KeyCode::Esc && key_event.modifiers == KeyModifiers::NONE {
            match add_logic_state.editor_keybinding_mode {
                EditorKeybindingMode::Vim => {
                    if *is_edit_mode {
                        // First escape: try to go to Vim Normal mode
                        {
                            let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
                            TextEditor::handle_input(
                                &mut editor_borrow,
                                key_event,
                                &add_logic_state.editor_keybinding_mode,
                                &mut add_logic_state.vim_state,
                            );
                        }
                        if TextEditor::is_vim_normal_mode(&add_logic_state.vim_state) {
                            *is_edit_mode = false;
                            *command_message = "VIM: Normal Mode. Esc again to exit script.".to_string();
                        }
                    } else {
                        // Second escape: exit fullscreen
                        add_logic_state.current_focus = AddLogicFocus::ScriptContentPreview;
                        app_state.ui.focus_outside_canvas = true;
                        *is_edit_mode = false;
                        *command_message = "Exited script editing.".to_string();
                    }
                }
                _ => {
                    if *is_edit_mode {
                        *is_edit_mode = false;
                        *command_message = "Exited script edit. Esc again to exit script.".to_string();
                    } else {
                        // Exit fullscreen
                        add_logic_state.current_focus = AddLogicFocus::ScriptContentPreview;
                        app_state.ui.focus_outside_canvas = true;
                        *is_edit_mode = false;
                        *command_message = "Exited script editing.".to_string();
                    }
                }
            }
            return true;
        }

        // ALL OTHER KEYS: Pass directly to textarea without any interference
        let changed = {
            let mut editor_borrow = add_logic_state.script_content_editor.borrow_mut();
            TextEditor::handle_input(
                &mut editor_borrow,
                key_event,
                &add_logic_state.editor_keybinding_mode,
                &mut add_logic_state.vim_state,
            )
        };
        if changed {
            add_logic_state.has_unsaved_changes = true;
        }

        // Update edit mode status for Vim
        if add_logic_state.editor_keybinding_mode == EditorKeybindingMode::Vim {
            *is_edit_mode = !TextEditor::is_vim_normal_mode(&add_logic_state.vim_state);
        }

        return true; // Always consume the event in fullscreen mode
    }
    // === END FULLSCREEN ISOLATION ===

    // Regular navigation logic for non-fullscreen elements
    let action = config.get_general_action(key_event.code, key_event.modifiers);
    let current_focus = add_logic_state.current_focus;
    let mut handled = true;
    let mut new_focus = current_focus;

    match action.as_deref() {
        Some("exit_table_scroll") => {
            // This shouldn't happen since we handle InsideScriptContent above
            handled = false;
        }
        Some("move_up") => {
            match current_focus {
                AddLogicFocus::InputLogicName => {
                    // Stay at top
                }
                AddLogicFocus::InputTargetColumn => new_focus = AddLogicFocus::InputLogicName,
                AddLogicFocus::InputDescription => new_focus = AddLogicFocus::InputTargetColumn,
                AddLogicFocus::ScriptContentPreview => new_focus = AddLogicFocus::InputDescription,
                AddLogicFocus::SaveButton => new_focus = AddLogicFocus::ScriptContentPreview,
                AddLogicFocus::CancelButton => new_focus = AddLogicFocus::SaveButton,
                _ => handled = false,
            }
        }
        Some("move_down") => {
            match current_focus {
                AddLogicFocus::InputLogicName => new_focus = AddLogicFocus::InputTargetColumn,
                AddLogicFocus::InputTargetColumn => new_focus = AddLogicFocus::InputDescription,
                AddLogicFocus::InputDescription => {
                    add_logic_state.last_canvas_field = 2;
                    new_focus = AddLogicFocus::ScriptContentPreview;
                },
                AddLogicFocus::ScriptContentPreview => new_focus = AddLogicFocus::SaveButton,
                AddLogicFocus::SaveButton => new_focus = AddLogicFocus::CancelButton,
                AddLogicFocus::CancelButton => {
                    // Stay at bottom
                }
                _ => handled = false,
            }
        }
        Some("next_option") => {
            match current_focus {
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription =>
                    { new_focus = AddLogicFocus::ScriptContentPreview; }
                AddLogicFocus::ScriptContentPreview => new_focus = AddLogicFocus::SaveButton,
                AddLogicFocus::SaveButton => new_focus = AddLogicFocus::CancelButton,
                AddLogicFocus::CancelButton => { /* Stay at last */ }
                _ => handled = false,
            }
        }
        Some("previous_option") => {
            match current_focus {
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription =>
                    { /* Stay at first */ }
                AddLogicFocus::ScriptContentPreview => new_focus = AddLogicFocus::InputDescription,
                AddLogicFocus::SaveButton => new_focus = AddLogicFocus::ScriptContentPreview,
                AddLogicFocus::CancelButton => new_focus = AddLogicFocus::SaveButton,
                _ => handled = false,
            }
        }
        Some("next_field") => {
            new_focus = match current_focus {
                AddLogicFocus::InputLogicName => AddLogicFocus::InputTargetColumn,
                AddLogicFocus::InputTargetColumn => AddLogicFocus::InputDescription,
                AddLogicFocus::InputDescription => AddLogicFocus::ScriptContentPreview,
                AddLogicFocus::ScriptContentPreview => AddLogicFocus::SaveButton,
                AddLogicFocus::SaveButton => AddLogicFocus::CancelButton,
                AddLogicFocus::CancelButton => AddLogicFocus::InputLogicName,
                _ => current_focus,
            };
        }
        Some("prev_field") => {
            new_focus = match current_focus {
                AddLogicFocus::InputLogicName => AddLogicFocus::CancelButton,
                AddLogicFocus::InputTargetColumn => AddLogicFocus::InputLogicName,
                AddLogicFocus::InputDescription => AddLogicFocus::InputTargetColumn,
                AddLogicFocus::ScriptContentPreview => AddLogicFocus::InputDescription,
                AddLogicFocus::SaveButton => AddLogicFocus::ScriptContentPreview,
                AddLogicFocus::CancelButton => AddLogicFocus::SaveButton,
                _ => current_focus,
            };
        }
        Some("select") => {
            match current_focus {
                AddLogicFocus::ScriptContentPreview => {
                    new_focus = AddLogicFocus::InsideScriptContent;
                    *is_edit_mode = false; // Start in preview mode
                    app_state.ui.focus_outside_canvas = false; // Script is like canvas
                    let mode_hint = match add_logic_state.editor_keybinding_mode {
                        EditorKeybindingMode::Vim => "VIM mode - 'i'/'a'/'o' to edit",
                        _ => "Enter/Ctrl+E to edit",
                    };
                    *command_message = format!("Fullscreen script editing. {} or Esc to exit.", mode_hint);
                }
                AddLogicFocus::SaveButton => {
                    *command_message = "Save logic action".to_string();
                }
                AddLogicFocus::CancelButton => {
                    buffer_state.update_history(AppView::Admin);
                    app_state.ui.show_add_logic = false;
                    *command_message = "Cancelled Add Logic".to_string();
                    *is_edit_mode = false;
                }
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription => {
                    *is_edit_mode = !*is_edit_mode;
                    *command_message = format!("Field edit mode: {}", if *is_edit_mode { "ON" } else { "OFF" });
                }
                _ => handled = false,
            }
        }
        Some("toggle_edit_mode") => {
            match current_focus {
                AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription => {
                    *is_edit_mode = !*is_edit_mode;
                    *command_message = format!("Canvas field edit mode: {}", if *is_edit_mode { "ON" } else { "OFF" });
                }
                _ => {
                    *command_message = "Cannot toggle edit mode here.".to_string();
                }
            }
        }
        _ => handled = false,
    }

    if handled && current_focus != new_focus {
        add_logic_state.current_focus = new_focus;

        // Set edit mode and canvas focus based on new focus
        let new_is_canvas_input_focus = matches!(new_focus,
            AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription
        );

        if new_is_canvas_input_focus {
            // Entering canvas - start in readonly mode
            *is_edit_mode = false;
            app_state.ui.focus_outside_canvas = false;
        } else {
            // Outside canvas
            app_state.ui.focus_outside_canvas = true;
            if matches!(new_focus, AddLogicFocus::ScriptContentPreview) {
                *is_edit_mode = false;
            }
        }
    }

    handled
}

// Helper function for text replacement
fn replace_autocomplete_text(
    editor: &mut tui_textarea::TextArea,
    trigger_pos: (usize, usize),
    filter_len: usize,
    replacement: &str,
) {
    use tui_textarea::CursorMove;

    // Move cursor to the position right after the @ symbol (where filter text starts)
    let filter_start_pos = (trigger_pos.0, trigger_pos.1 + 1);
    editor.move_cursor(CursorMove::Jump(filter_start_pos.0 as u16, filter_start_pos.1 as u16));

    // Delete only the filter text (not the @ symbol)
    for _ in 0..filter_len {
        editor.delete_next_char();
    }

    // Insert replacement text (this will be appended to the @ symbol)
    editor.insert_str(replacement);
}
