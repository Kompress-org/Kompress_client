// src/modes/handlers/event.rs
use crossterm::event::{Event, KeyEvent};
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
    common::{command_mode},
    canvas::{edit, read_only, common},
};
use crate::modes::navigation;
use crate::config::binds::key_sequences::KeySequenceTracker;
use crate::modes::handlers::mode_manager::{ModeManager, AppMode};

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
        // Determine current mode based on app state and event handler state
        let current_mode = ModeManager::derive_mode(app_state, self);
        app_state.update_mode(current_mode);

        if let Event::Key(key) = event {
            let key_code = key.code;
            let modifiers = key.modifiers;

            // Handle common actions across all modes
            if UiStateHandler::toggle_sidebar(&mut app_state.ui, config, key_code, modifiers) {
                return Ok((false, format!("Sidebar {}", 
                    if app_state.ui.show_sidebar { "shown" } else { "hidden" }
                )));
            }

            // Mode-specific handling
            match current_mode {
                AppMode::General => {
                    return self.handle_general_mode(
                        key, 
                        config, 
                        form_state,
                        app_state,
                    );
                },
                
                AppMode::ReadOnly => {
                    // Check for mode transitions first
                    if config.is_enter_edit_mode_before(key_code, modifiers) && 
                       ModeManager::can_enter_edit_mode(current_mode) {
                        self.is_edit_mode = true;
                        self.edit_mode_cooldown = true;
                        self.command_message = "Edit mode".to_string();
                        terminal.set_cursor_style(SetCursorStyle::BlinkingBar)?;
                        return Ok((false, self.command_message.clone()));
                    }
                    
                    if config.is_enter_edit_mode_after(key_code, modifiers) && 
                       ModeManager::can_enter_edit_mode(current_mode) {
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
                    
                    // Check for entering command mode
                    if let Some(action) = config.get_read_only_action_for_key(key_code, modifiers) {
                        if action == "enter_command_mode" && ModeManager::can_enter_command_mode(current_mode) {
                            self.command_mode = true;
                            self.command_input.clear();
                            self.command_message.clear();
                            return Ok((false, String::new()));
                        }
                    }
                    
                    // Handle common actions
                    if let Some(action) = config.get_action_for_key_in_mode(
                        &config.keybindings.common,
                        key_code,
                        modifiers
                    ) {
                        return self.handle_common_action(
                            action, 
                            form_state, 
                            grpc_client, 
                            command_handler,
                            terminal,
                            app_state,
                            current_position,
                            total_count,
                        ).await;
                    }
                    
                    // Handle read-only mode specific actions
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
                },
                
                AppMode::Edit => {
                    // Check for exiting edit mode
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
                    
                    // Handle common actions
                    if let Some(action) = config.get_action_for_key_in_mode(
                        &config.keybindings.common,
                        key_code,
                        modifiers
                    ) {
                        return self.handle_common_action(
                            action, 
                            form_state, 
                            grpc_client, 
                            command_handler,
                            terminal,
                            app_state,
                            current_position,
                            total_count,
                        ).await;
                    }

                    // Handle edit mode actions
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
                },
                
                AppMode::Command => {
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
            }
        }

        // Non-key events or if no specific handler was matched
        self.edit_mode_cooldown = false;
        Ok((false, self.command_message.clone()))
    }

    // Helper method for handling general mode actions
    fn handle_general_mode(
        &mut self,
        key: KeyEvent,
        config: &Config,
        form_state: &mut FormState,
        app_state: &mut crate::state::state::AppState,
    ) -> Result<(bool, String), Box<dyn std::error::Error>> {
        if let Some(action) = config.get_general_action(key.code, key.modifiers) {
            match action {
                "move_up" => {
                    navigation::move_up(app_state);
                    return Ok((false, String::new()));
                }
                "move_down" => {
                    let item_count = if app_state.ui.show_intro {
                        2 // Intro options count
                    } else {
                        app_state.profile_tree.profiles.len() // Admin panel items
                    };
                    navigation::move_down(app_state, item_count);
                    return Ok((false, String::new()));
                }
                "next_option" => {
                    navigation::next_option(app_state, 2); // Intro has 2 options
                    return Ok((false, String::new()));
                }
                "previous_option" => {
                    navigation::previous_option(app_state);
                    return Ok((false, String::new()));
                }
                "select" => {
                    navigation::select(app_state);
                    return Ok((false, "Selected".to_string()));
                }
                "toggle_sidebar" => {
                    navigation::toggle_sidebar(app_state);
                    return Ok((false, format!("Sidebar {}",
                        if app_state.ui.show_sidebar { "shown" } else { "hidden" }
                    )));
                }
                "next_field" => {
                    navigation::next_field(form_state);
                    return Ok((false, String::new()));
                }
                "prev_field" => {
                    navigation::prev_field(form_state);
                    return Ok((false, String::new()));
                }
                "enter_command_mode" => {
                    navigation::handle_enter_command_mode(self);
                    return Ok((false, String::new()));
                }
                _ => {}
            }
        }
        Ok((false, String::new()))
    }

    // Helper method for handling common actions across modes
    async fn handle_common_action(
        &mut self,
        action: &str,
        form_state: &mut FormState,
        grpc_client: &mut GrpcClient,
        command_handler: &mut CommandHandler,
        terminal: &mut TerminalCore,
        app_state: &mut crate::state::state::AppState,
        current_position: &mut u64,
        total_count: u64,
    ) -> Result<(bool, String), Box<dyn std::error::Error>> {
        match action {
            "save" => {
                let message = common::save(
                    form_state,
                    grpc_client,
                    &mut app_state.ui.is_saved,
                    current_position,
                    total_count,
                ).await?;
                Ok((false, message))
            },
            "force_quit" => {
                let (should_exit, message) = command_handler.handle_command("force_quit", terminal).await?;
                Ok((should_exit, message))
            },
            "save_and_quit" => {
                let (should_exit, message) = command_handler.handle_command("save_and_quit", terminal).await?;
                Ok((should_exit, message))
            },
            "revert" => {
                let message = common::revert(
                    form_state,
                    grpc_client,
                    current_position,
                    total_count,
                ).await?;
                Ok((false, message))
            },
            "move_up" => {
                if form_state.current_field == 0 {
                    form_state.current_field = form_state.fields.len() - 1;
                } else {
                    form_state.current_field = form_state.current_field.saturating_sub(1);
                }
                let current_input = form_state.get_current_input();
                let max_cursor_pos = if !current_input.is_empty() {
                    current_input.len() - 1
                } else {
                    0
                };
                form_state.current_cursor_pos = self.ideal_cursor_column.min(max_cursor_pos);
                Ok((false, String::new()))
            },
            "move_down" => {
                form_state.current_field = (form_state.current_field + 1) % form_state.fields.len();
                let current_input = form_state.get_current_input();
                let max_cursor_pos = if !current_input.is_empty() {
                    current_input.len() - 1
                } else {
                    0
                };
                form_state.current_cursor_pos = self.ideal_cursor_column.min(max_cursor_pos);
                Ok((false, String::new()))
            },
            "toggle_sidebar" => {
                navigation::toggle_sidebar(app_state);
                Ok((false, format!("Sidebar {}",
                    if app_state.ui.show_sidebar { "shown" } else { "hidden" }
                )))
            },
            _ => Ok((false, format!("Unknown common action: {}", action))),
        }
    }
}
