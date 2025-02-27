// src/modes/handlers/edit.rs

use crossterm::event::{KeyEvent, KeyCode, KeyModifiers};
use crate::tui::terminal::AppTerminal;
use crate::config::config::Config;
use crate::ui::handlers::form::FormState;
use crate::modes::handlers::command_mode::handle_command_event;

pub async fn handle_edit_event(
    key: KeyEvent,
    config: &Config,
    form_state: &mut FormState,
    is_edit_mode: &mut bool,
    edit_mode_cooldown: &mut bool,
    ideal_cursor_column: &mut usize,
    command_message: &mut String,
    command_mode: &mut bool,
    command_input: &mut String,
    app_terminal: &mut AppTerminal,
    is_saved: &mut bool,
    current_position: &mut u64,
    total_count: u64,
) -> Result<(bool, String), Box<dyn std::error::Error>> {
    if *command_mode {
        // Delegate to the command mode handler
        let (should_exit, message, exit_command_mode) = handle_command_event(
            key,
            config,
            form_state,
            command_input,
            command_message,
            app_terminal,
            is_saved,
            current_position,
            total_count,
        ).await?;
        
        if exit_command_mode {
            *command_mode = false;
        }
        
        if !message.is_empty() {
            return Ok((should_exit, message));
        }
    } else {
        match key.code {
            KeyCode::Left => {
                form_state.current_cursor_pos = form_state.current_cursor_pos.saturating_sub(1);
                *ideal_cursor_column = form_state.current_cursor_pos;
                return Ok((false, "".to_string()));
            }
            KeyCode::Right => {
                let current_input = form_state.get_current_input();
                if form_state.current_cursor_pos < current_input.len() {
                    form_state.current_cursor_pos += 1;
                    *ideal_cursor_column = form_state.current_cursor_pos;
                }
                return Ok((false, "".to_string()));
            }
            KeyCode::Char(':') => {
                *command_mode = true;
                command_input.clear();
                command_message.clear();
            }
            KeyCode::Esc => {
                if config.is_exit_edit_mode(key.code, key.modifiers) {
                    if form_state.has_unsaved_changes {
                        *command_message = "Unsaved changes! Use :w to save or :q! to discard".to_string();
                        return Ok((false, command_message.clone()));
                    }
                    *is_edit_mode = false;
                    *edit_mode_cooldown = true;
                    *command_message = "Read-only mode".to_string();

                    let current_input = form_state.get_current_input();
                    if !current_input.is_empty() && form_state.current_cursor_pos >= current_input.len() {
                        form_state.current_cursor_pos = current_input.len() - 1;
                        *ideal_cursor_column = form_state.current_cursor_pos;
                    }

                    return Ok((false, command_message.clone()));
                }
            }
            KeyCode::Down => {
                form_state.current_field = (form_state.current_field + 1) % form_state.fields.len();
                let current_input = form_state.get_current_input();
                let max_cursor_pos = current_input.len();
                form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }
            KeyCode::Up => {
                if form_state.current_field == 0 {
                    form_state.current_field = form_state.fields.len() - 1;
                } else {
                    form_state.current_field = form_state.current_field.saturating_sub(1);
                }
                let current_input = form_state.get_current_input();
                let max_cursor_pos = current_input.len();
                form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }
            KeyCode::Tab => {
                if key.modifiers.contains(KeyModifiers::SHIFT) {
                    if form_state.current_field == 0 {
                        form_state.current_field = form_state.fields.len() - 1;
                    } else {
                        form_state.current_field = form_state.current_field.saturating_sub(1);
                    }
                } else {
                    form_state.current_field = (form_state.current_field + 1) % form_state.fields.len();
                }
                let current_input = form_state.get_current_input();
                let max_cursor_pos = current_input.len();
                form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }
            KeyCode::BackTab => {
                if form_state.current_field == 0 {
                    form_state.current_field = form_state.fields.len() - 1;
                } else {
                    form_state.current_field = form_state.current_field.saturating_sub(1);
                }
                let current_input = form_state.get_current_input();
                let max_cursor_pos = current_input.len();
                form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }
            KeyCode::Enter => {
                form_state.current_field = (form_state.current_field + 1) % form_state.fields.len();
                let current_input = form_state.get_current_input();
                let max_cursor_pos = current_input.len();
                form_state.current_cursor_pos = (*ideal_cursor_column).min(max_cursor_pos);
            }
            KeyCode::Char(c) => {
                let cursor_pos = form_state.current_cursor_pos;
                let field_value = form_state.get_current_input_mut();
                let mut chars: Vec<char> = field_value.chars().collect();
                if cursor_pos <= chars.len() {
                    chars.insert(cursor_pos, c);
                    *field_value = chars.into_iter().collect();
                    form_state.current_cursor_pos = cursor_pos + 1;
                    *ideal_cursor_column = form_state.current_cursor_pos;
                    form_state.has_unsaved_changes = true;
                }
            }
            KeyCode::Backspace => {
                if form_state.current_cursor_pos > 0 {
                    let cursor_pos = form_state.current_cursor_pos;
                    let field_value = form_state.get_current_input_mut();
                    let mut chars: Vec<char> = field_value.chars().collect();
                    if cursor_pos <= chars.len() && cursor_pos > 0 {
                        chars.remove(cursor_pos - 1);
                        *field_value = chars.into_iter().collect();
                        form_state.current_cursor_pos = cursor_pos - 1;
                        *ideal_cursor_column = form_state.current_cursor_pos;
                        form_state.has_unsaved_changes = true;
                    }
                }
            }
            KeyCode::Delete => {
                let cursor_pos = form_state.current_cursor_pos;
                let field_value = form_state.get_current_input_mut();
                let chars: Vec<char> = field_value.chars().collect();
                if cursor_pos < chars.len() {
                    let mut new_chars = chars.clone();
                    new_chars.remove(cursor_pos);
                    *field_value = new_chars.into_iter().collect();
                    form_state.has_unsaved_changes = true;
                }
            }
            _ => {}
        }
    }

    *edit_mode_cooldown = false;
    Ok((false, command_message.clone()))
}
