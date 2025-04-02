// src/modes/canvas/read_only.rs

use crate::config::binds::config::Config;
use crate::config::binds::key_sequences::KeySequenceTracker;
use crate::services::grpc_client::GrpcClient;
use crate::state::canvas_state::CanvasState;
use crate::state::pages::auth::AuthState;
use crate::state::pages::form::FormState;
use crossterm::event::KeyEvent;

#[derive(PartialEq)]
enum CharType {
    Whitespace,
    Alphanumeric,
    Punctuation,
}

pub async fn handle_read_only_event(
    app_state: &crate::state::state::AppState,
    key: KeyEvent,
    config: &Config,
    form_state: &mut FormState,
    auth_state: &mut AuthState,
    key_sequence_tracker: &mut KeySequenceTracker,
    current_position: &mut u64,
    total_count: u64,
    grpc_client: &mut GrpcClient,
    command_message: &mut String,
    edit_mode_cooldown: &mut bool,
    ideal_cursor_column: &mut usize,
) -> Result<(bool, String), Box<dyn std::error::Error>> {
    if config.is_enter_edit_mode_before(key.code, key.modifiers) {
        *edit_mode_cooldown = true;
        *command_message = "Entering Edit mode".to_string();
        return Ok((false, command_message.clone()));
    }

    if config.is_enter_edit_mode_after(key.code, key.modifiers) {
        let (current_input, current_pos) = if app_state.ui.show_login {
            (
                auth_state.get_current_input(),
                auth_state.current_cursor_pos(),
            )
        } else {
            (
                form_state.get_current_input(),
                form_state.current_cursor_pos(),
            )
        };

        if !current_input.is_empty() && current_pos < current_input.len() {
            if app_state.ui.show_login {
                auth_state.set_current_cursor_pos(current_pos + 1);
                *ideal_cursor_column = auth_state.current_cursor_pos();
            } else {
                form_state.set_current_cursor_pos(current_pos + 1);
                *ideal_cursor_column = form_state.current_cursor_pos();
            }
        }
        *edit_mode_cooldown = true;
        *command_message = "Entering Edit mode (after cursor)".to_string();
        return Ok((false, command_message.clone()));
    }

    const CONTEXT_ACTIONS_FORM: &[&str] = &[
        "previous_entry",
        "next_entry",
        "move_up",
        "move_down",
        "move_first_line",
        "move_last_line",
    ];
    const CONTEXT_ACTIONS_LOGIN: &[&str] = &[
        "move_up",
        "move_down",
        "move_first_line",
        "move_last_line",
    ];

    if key.modifiers.is_empty() {
        key_sequence_tracker.add_key(key.code);
        let sequence = key_sequence_tracker.get_sequence();

        if let Some(action) = config.matches_key_sequence_generalized(&sequence)
        {
            let result = if app_state.ui.show_form && CONTEXT_ACTIONS_FORM.contains(&action) {
                crate::tui::functions::form::handle_action(
                    action,
                    form_state,
                    grpc_client,
                    current_position,
                    total_count,
                    ideal_cursor_column,
                )
                .await?
            } else if app_state.ui.show_login && CONTEXT_ACTIONS_LOGIN.contains(&action) {
                crate::tui::functions::login::handle_action(
                    action,
                    auth_state,
                    ideal_cursor_column,
                )
                .await?
            } else {
                if app_state.ui.show_login {
                    execute_action(
                        action,
                        auth_state,
                        ideal_cursor_column,
                        key_sequence_tracker,
                        command_message,
                    )
                    .await?
                } else {
                    execute_action(
                        action,
                        form_state,
                        ideal_cursor_column,
                        key_sequence_tracker,
                        command_message,
                    )
                    .await?
                }
            };
            key_sequence_tracker.reset();
            return Ok((false, result));
        }

        if config.is_key_sequence_prefix(&sequence) {
            return Ok((false, command_message.clone()));
        }

        if sequence.len() == 1 && !config.is_key_sequence_prefix(&sequence) {
            if let Some(action) =
                config.get_read_only_action_for_key(key.code, key.modifiers)
            {
                let result = if app_state.ui.show_form && CONTEXT_ACTIONS_FORM.contains(&action) {
                    crate::tui::functions::form::handle_action(
                        action,
                        form_state,
                        grpc_client,
                        current_position,
                        total_count,
                        ideal_cursor_column,
                    )
                    .await?
                } else if app_state.ui.show_login && CONTEXT_ACTIONS_LOGIN.contains(&action) {
                    crate::tui::functions::login::handle_action(
                        action,
                        auth_state,
                        ideal_cursor_column,
                    )
                    .await?
                } else {
                    if app_state.ui.show_login {
                        execute_action(
                            action,
                            auth_state,
                            ideal_cursor_column,
                            key_sequence_tracker,
                            command_message,
                        )
                        .await?
                    } else {
                        execute_action(
                            action,
                            form_state,
                            ideal_cursor_column,
                            key_sequence_tracker,
                            command_message,
                        )
                        .await?
                    }
                };
                key_sequence_tracker.reset();
                return Ok((false, result));
            }
        }
        key_sequence_tracker.reset();

    } else {
        key_sequence_tracker.reset();

        if let Some(action) =
            config.get_read_only_action_for_key(key.code, key.modifiers)
        {
            let result = if app_state.ui.show_form && CONTEXT_ACTIONS_FORM.contains(&action) {
                crate::tui::functions::form::handle_action(
                    action,
                    form_state,
                    grpc_client,
                    current_position,
                    total_count,
                    ideal_cursor_column,
                )
                .await?
            } else if app_state.ui.show_login && CONTEXT_ACTIONS_LOGIN.contains(&action) {
                crate::tui::functions::login::handle_action(
                    action,
                    auth_state,
                    ideal_cursor_column,
                )
                .await?
            } else {
                if app_state.ui.show_login {
                    execute_action(
                        action,
                        auth_state,
                        ideal_cursor_column,
                        key_sequence_tracker,
                        command_message,
                    )
                    .await?
                } else {
                    execute_action(
                        action,
                        form_state,
                        ideal_cursor_column,
                        key_sequence_tracker,
                        command_message,
                    )
                    .await?
                }
            };
            return Ok((false, result));
        }
    }

    if !*edit_mode_cooldown {
        let default_key = "i".to_string();
        let edit_key = config
            .keybindings
            .read_only
            .get("enter_edit_mode_before")
            .and_then(|keys| keys.first())
            .map(|k| k.to_string())
            .unwrap_or(default_key);
        *command_message = format!("Read-only mode - press {} to edit", edit_key);
    }

    *edit_mode_cooldown = false;

    Ok((false, command_message.clone()))
}

async fn execute_action<S: CanvasState>(
    action: &str,
    state: &mut S,
    ideal_cursor_column: &mut usize,
    key_sequence_tracker: &mut KeySequenceTracker,
    command_message: &mut String,
) -> Result<String, Box<dyn std::error::Error>> {
    match action {
        "previous_entry" | "next_entry" | "move_up" | "move_down" |
        "move_first_line" | "move_last_line" => {
            key_sequence_tracker.reset();
            Ok(format!(
                "Action '{}' should be handled by context-specific logic",
                action
            ))
        }
        "exit_edit_mode" => {
            key_sequence_tracker.reset();
            command_message.clear();
            Ok("".to_string())
        }
        "move_left" => {
            let current_pos = state.current_cursor_pos();
            let new_pos = current_pos.saturating_sub(1);
            state.set_current_cursor_pos(new_pos);
            *ideal_cursor_column = new_pos;
            Ok("".to_string())
        }
        "move_right" => {
            let current_input = state.get_current_input();
            let current_pos = state.current_cursor_pos();
            if !current_input.is_empty()
                && current_pos < current_input.len().saturating_sub(1)
            {
                let new_pos = current_pos + 1;
                state.set_current_cursor_pos(new_pos);
                *ideal_cursor_column = new_pos;
            }
            Ok("".to_string())
        }
        "move_word_next" => {
            let current_input = state.get_current_input();
            if !current_input.is_empty() {
                let new_pos =
                    find_next_word_start(current_input, state.current_cursor_pos());
                let final_pos = new_pos.min(current_input.len().saturating_sub(1));
                state.set_current_cursor_pos(final_pos);
                *ideal_cursor_column = final_pos;
            }
            Ok("".to_string())
        }
        "move_word_end" => {
            let current_input = state.get_current_input();
            if !current_input.is_empty() {
                let current_pos = state.current_cursor_pos();
                let new_pos = find_word_end(current_input, current_pos);

                // Only move if we're not already at the found position
                let final_pos = if new_pos != current_pos {
                    new_pos
                } else {
                    // If already at a word end, jump to next word's end
                    find_word_end(current_input, new_pos + 1)
                };

                let max_valid_index = current_input.len().saturating_sub(1);
                let clamped_pos = final_pos.min(max_valid_index);
                state.set_current_cursor_pos(clamped_pos);
                *ideal_cursor_column = clamped_pos;
            }
            Ok("".to_string())
        }
        "move_word_prev" => {
            let current_input = state.get_current_input();
            if !current_input.is_empty() {
                let new_pos = find_prev_word_start(
                    current_input,
                    state.current_cursor_pos(),
                );
                state.set_current_cursor_pos(new_pos);
                *ideal_cursor_column = new_pos;
            }
            Ok("".to_string())
        }
        "move_word_end_prev" => {
            let current_input = state.get_current_input();
            if !current_input.is_empty() {
                let new_pos = find_prev_word_end(
                    current_input,
                    state.current_cursor_pos(),
                );
                state.set_current_cursor_pos(new_pos);
                *ideal_cursor_column = new_pos;
            }
            Ok("Moved to previous word end".to_string())
        }
        "move_line_start" => {
            state.set_current_cursor_pos(0);
            *ideal_cursor_column = 0;
            Ok("".to_string())
        }
        "move_line_end" => {
            let current_input = state.get_current_input();
            if !current_input.is_empty() {
                let new_pos = current_input.len().saturating_sub(1);
                state.set_current_cursor_pos(new_pos);
                *ideal_cursor_column = new_pos;
            } else {
                state.set_current_cursor_pos(0);
                *ideal_cursor_column = 0;
            }
            Ok("".to_string())
        }
        _ => {
             key_sequence_tracker.reset();
             Ok(format!("Unknown read-only action: {}", action))
        },
    }
}

fn get_char_type(c: char) -> CharType {
    if c.is_whitespace() {
        CharType::Whitespace
    } else if c.is_alphanumeric() {
        CharType::Alphanumeric
    } else {
        CharType::Punctuation
    }
}

fn find_next_word_start(text: &str, current_pos: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return 0;
    }
    let current_pos = current_pos.min(chars.len());

    if current_pos == chars.len() {
        return current_pos;
    }

    let mut pos = current_pos;
    let initial_type = get_char_type(chars[pos]);

    while pos < chars.len() && get_char_type(chars[pos]) == initial_type {
        pos += 1;
    }

    while pos < chars.len() && get_char_type(chars[pos]) == CharType::Whitespace {
        pos += 1;
    }

    pos
}

fn find_next_word_end(text: &str, current_pos: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return 0;
    }

    // Find start of next word
    let next_start = find_next_word_start(text, current_pos);

    // Find end of that word
    if next_start >= chars.len() {
        return chars.len().saturating_sub(1);
    }

    let mut pos = next_start;
    let word_type = get_char_type(chars[pos]);

    while pos < chars.len() && get_char_type(chars[pos]) == word_type {
        pos += 1;
    }

    pos.saturating_sub(1).min(chars.len().saturating_sub(1))
}

fn find_word_end(text: &str, current_pos: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 {
        return 0;
    }

    let mut pos = current_pos.min(len - 1);
    let original_pos = pos;

    // First try to find end of current word
    let current_type = get_char_type(chars[pos]);
    if current_type != CharType::Whitespace {
        // Move forward to word end
        while pos < len && get_char_type(chars[pos]) == current_type {
            pos += 1;
        }
        return pos.saturating_sub(1);
    }

    // If in whitespace, find next word's end
    pos = find_next_word_start(text, pos);
    if pos >= len {
        return len.saturating_sub(1);
    }
    
    let word_type = get_char_type(chars[pos]);
    while pos < len && get_char_type(chars[pos]) == word_type {
        pos += 1;
    }
    
    pos.saturating_sub(1).min(len.saturating_sub(1))
}

fn find_prev_word_start(text: &str, current_pos: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() || current_pos == 0 {
        return 0;
    }

    let mut pos = current_pos.saturating_sub(1);

    while pos > 0 && get_char_type(chars[pos]) == CharType::Whitespace {
        pos -= 1;
    }

    if get_char_type(chars[pos]) != CharType::Whitespace {
        let word_type = get_char_type(chars[pos]);
        while pos > 0 && get_char_type(chars[pos - 1]) == word_type {
            pos -= 1;
        }
    }

    if pos == 0 && get_char_type(chars[0]) == CharType::Whitespace {
         0
    } else {
        pos
    }
}

fn find_prev_word_end(text: &str, current_pos: usize) -> usize {
     let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() || current_pos == 0 {
        return 0;
    }

    let mut pos = current_pos.saturating_sub(1);

    while pos > 0 && get_char_type(chars[pos]) == CharType::Whitespace {
        pos -= 1;
    }

    if pos == 0 && get_char_type(chars[0]) == CharType::Whitespace {
        return 0;
    }
     if pos == 0 && get_char_type(chars[0]) != CharType::Whitespace {
         return 0;
     }

    let word_type = get_char_type(chars[pos]);
     while pos > 0 && get_char_type(chars[pos - 1]) == word_type {
        pos -= 1;
    }

    while pos > 0 && get_char_type(chars[pos - 1]) == CharType::Whitespace {
        pos -= 1;
    }

    if pos > 0 {
        pos - 1
    } else {
        0
    }
}

