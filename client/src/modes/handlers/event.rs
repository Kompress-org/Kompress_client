// src/modes/handlers/event.rs
use crossterm::event::Event;
use crossterm::cursor::SetCursorStyle;
use crate::tui::terminal::{
    core::TerminalCore,
    grpc_client::GrpcClient,
    commands::CommandHandler,
};
use crate::config::binds::config::Config;
use crate::ui::handlers::form::FormState;
use crate::ui::handlers::rat_state::UiStateHandler;
use crate::modes::{
    handlers::{command_mode},
    canvas::{edit, read_only, common},
};
use crate::config::binds::key_sequences::KeySequenceTracker;

pub struct EventHandler {
    pub command_mode: bool,
    pub command_input: String,
    pub command_message: String,
    pub is_edit_mode: bool,
    pub edit_mode_cooldown: bool,
    pub ideal_cursor_column: usize,
    pub key_sequence_tracker: KeySequenceTracker,
}

impl EventHandler {
    pub fn new() -> Self {
        EventHandler {
            command_mode: false,
            command_input: String::new(),
            command_message: String::new(),
            is_edit_mode: false,
            edit_mode_cooldown: false,
            ideal_cursor_column: 0,
            key_sequence_tracker: KeySequenceTracker::new(800),
        }
    }

    pub async fn handle_event(
        &mut self,
        event: Event,
        config: &Config,
        terminal: &mut TerminalCore,
        grpc_client: &mut GrpcClient,
        command_handler: &mut CommandHandler,
        form_state: &mut FormState,
        app_state: &mut crate::state::state::AppState,
        total_count: u64,
        current_position: &mut u64,
    ) -> Result<(bool, String), Box<dyn std::error::Error>> {
        if let Event::Key(key) = event {
            let key_code = key.code;
            let modifiers = key.modifiers;

            // Handle general mode (replaces intro and admin)
            if app_state.ui.show_intro || app_state.ui.show_admin {
                if let Some(action) = config.get_general_action(key_code, modifiers) {
                    match action {
                        "move_up" => {
                            app_state.general.selected_item = app_state.general.selected_item.saturating_sub(1);
                            return Ok((false, String::new()));
                        }
                        "move_down" => {
                            app_state.general.selected_item = app_state.general.selected_item.saturating_add(1);
                            return Ok((false, String::new()));
                        }
                        "next_option" => {
                            app_state.general.current_option = app_state.general.current_option.saturating_add(1);
                            return Ok((false, String::new()));
                        }
                        "previous_option" => {
                            app_state.general.current_option = app_state.general.current_option.saturating_sub(1);
                            return Ok((false, String::new()));
                        }
                        "select" => {
                            if app_state.ui.show_intro {
                                app_state.ui.show_intro = false;
                            } else if app_state.ui.show_admin {
                                app_state.ui.show_admin = false;
                            }
                            return Ok((false, "Selected".to_string()));
                        }
                        "toggle_sidebar" => {
                            app_state.ui.show_sidebar = !app_state.ui.show_sidebar;
                            return Ok((false, format!("Sidebar {}",
                                if app_state.ui.show_sidebar { "shown" } else { "hidden" }
                            )));
                        }
                        "next_field" => {
                            // Increment field navigation
                            if form_state.fields.len() > 0 {
                                form_state.current_field = (form_state.current_field + 1) % form_state.fields.len();
                            }
                            return Ok((false, String::new()));
                        }
                        "prev_field" => {
                            // Decrement field navigation
                            if form_state.fields.len() > 0 {
                                form_state.current_field = if form_state.current_field == 0 {
                                    form_state.fields.len() - 1
                                } else {
                                    form_state.current_field - 1
                                };
                            }
                            return Ok((false, String::new()));
                        }
                        "enter_command_mode" => {
                            self.command_mode = true;
                            self.command_input.clear();
                            self.command_message.clear();
                            return Ok((false, String::new()));
                        }
                        _ => {}
                    }
                }

                if let Some("enter_command_mode") = config.get_action_for_key_in_mode(
                    &config.keybindings.global,
                    key_code,
                    modifiers
                ) {
                    self.command_mode = true;
                    return Ok((false, String::new()));
                }
                
                // If no general action matched, return to stay in general mode
                return Ok((false, String::new()));
            }
            
            // The rest of the function handles other modes as before
            // Handle toggling sidebar which is common across modes
            if UiStateHandler::toggle_sidebar(
                &mut app_state.ui,
                config,
                key_code,
                modifiers,
            ) {
                return Ok((false, format!("Sidebar {}",
                    if app_state.ui.show_sidebar { "shown" } else { "hidden" }
                )));
            }

                // Handle edit mode first to allow normal character input
                if self.is_edit_mode {
                    if config.is_exit_edit_mode(key_code, modifiers) {
                        if form_state.has_unsaved_changes {
                            self.command_message = "Unsaved changes! Use :w to save or :q! to discard".to_string();
                            return Ok((false, self.command_message.clone()));
                        }
                        self.is_edit_mode = false;
                        self.edit_mode_cooldown = true;
                        self.command_message = "Read-only mode".to_string();
                        terminal.set_cursor_style(SetCursorStyle::SteadyBlock)?;

                        let current_input = form_state.get_current_input();
                        if !current_input.is_empty() && form_state.current_cursor_pos >= current_input.len() {
                            form_state.current_cursor_pos = current_input.len() - 1;
                            self.ideal_cursor_column = form_state.current_cursor_pos;
                        }
                        return Ok((false, self.command_message.clone()));
                    }

                    let result = edit::handle_edit_event_internal(
                        key,
                        config,
                        form_state,
                        &mut self.ideal_cursor_column,
                        &mut self.command_message,
                        &mut app_state.ui.is_saved,
                        current_position,
                        total_count,
                        grpc_client,
                    ).await?;

                    self.key_sequence_tracker.reset();
                    return Ok((false, result));
                }

                // Global command mode activation
                let context_action = config.get_action_for_current_context(
                    self.is_edit_mode,
                    self.command_mode,
                    key_code,
                    modifiers
                );

                // Block command mode entry from edit mode
                if let Some("enter_command_mode") = context_action {
                    if !self.is_edit_mode {
                        self.command_mode = true;
                        self.command_input.clear();
                        self.command_message.clear();
                        return Ok((false, String::new()));
                    }
                }

                if let Some(action) = config.get_action_for_key_in_mode(
                    &config.keybindings.common,
                    key_code,
                    modifiers
                ) {
                    match action {
                        "save" => {
                            let message = common::save(
                                form_state,
                                grpc_client,
                                &mut app_state.ui.is_saved,
                                current_position,
                                total_count,
                            ).await?;
                            return Ok((false, message));
                        },
                        "force_quit" => {
                            let (should_exit, message) = command_handler.handle_command("force_quit", terminal).await?;
                            return Ok((should_exit, message));
                        },
                        "save_and_quit" => {
                            let (should_exit, message) = command_handler.handle_command("save_and_quit", terminal).await?;
                            return Ok((should_exit, message));
                        },
                        "revert" => {
                            let message = common::revert(
                                form_state,
                                grpc_client,
                                current_position,
                                total_count,
                            ).await?;
                            return Ok((false, message));
                        },
                        _ => {}
                    }
                }

                if self.command_mode {
                    let (should_exit, message, exit_command_mode) = command_mode::handle_command_event(
                        key,
                        config,
                        form_state,
                        &mut self.command_input,
                        &mut self.command_message,
                        grpc_client,
                        &mut app_state.ui.is_saved,
                        current_position,
                        total_count,
                    ).await?;

                    if exit_command_mode {
                        self.command_mode = false;
                    }

                    return Ok((should_exit, message));
                }

                if let Some(action) = config.get_read_only_action_for_key(key_code, modifiers) {
                    if action == "enter_command_mode" {
                        self.command_mode = true;
                        self.command_input.clear();
                        self.command_message.clear();
                        return Ok((false, String::new()));
                    }
                }

                if config.is_enter_edit_mode_before(key_code, modifiers) {
                    self.is_edit_mode = true;
                    self.edit_mode_cooldown = true;
                    self.command_message = "Edit mode".to_string();
                    terminal.set_cursor_style(SetCursorStyle::BlinkingBar)?;
                    return Ok((false, self.command_message.clone()));
                }

                if config.is_enter_edit_mode_after(key_code, modifiers) {
                    let current_input = form_state.get_current_input();
                    if !current_input.is_empty() && form_state.current_cursor_pos < current_input.len() {
                        form_state.current_cursor_pos += 1;
                        self.ideal_cursor_column = form_state.current_cursor_pos;
                    }
                    self.is_edit_mode = true;
                    self.edit_mode_cooldown = true;
                    self.command_message = "Edit mode (after cursor)".to_string();
                    terminal.set_cursor_style(SetCursorStyle::BlinkingBar)?;
                    return Ok((false, self.command_message.clone()));
                }

                return read_only::handle_read_only_event(
                    key,
                    config,
                    form_state,
                    &mut self.key_sequence_tracker,
                    current_position,
                    total_count,
                    grpc_client,
                    &mut self.command_message,
                    &mut self.edit_mode_cooldown,
                    &mut self.ideal_cursor_column,
                ).await;
            }

        self.edit_mode_cooldown = false;
        Ok((false, self.command_message.clone()))
    }
}
