// src/bottom_panel/handler.rs

use crate::action_engine::canvas_action::KeybindActionCommand;
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::action_handlers::overlay_input;
use crate::command_pipeline::resolver::CommandResolver;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::modes::general::command_navigation::NavigationState;
use crate::state::app::state::AppState;
use crate::config::binds::Config;
use crate::services::GrpcClient;
use crate::pages::{Router, Page};
use tracing::debug;

pub struct CommandHandler;

impl CommandHandler {
    pub fn open(
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        command_resolver: &mut CommandResolver,
    ) {
        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();
        orchestrator.apply_focus_intent(FocusIntent::Open(FocusTarget::CommandBar));
    }

    pub fn close(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
    ) {
        let Some(t) = target else { return };

        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();

        match t {
            FocusTarget::CommandBar => {
            }
            FocusTarget::FindFilePalette => {
                navigation_state.deactivate();
            }
            _ => {}
        }
        orchestrator.apply_focus_intent(FocusIntent::Close(t.clone()));
    }

    pub fn backspace(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
    ) {
        let Some(t) = target else { return };

        match t {
            FocusTarget::CommandBar => {
                state.interaction.command_input.pop();
                command_resolver.touch();
            }
            FocusTarget::FindFilePalette => {
                navigation_state.backspace();
                state.interaction.command_message.clear();
            }
            _ => {}
        }
    }

    pub fn command_execute(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
        router: &mut Router,
        grpc: &mut GrpcClient,
        config: &Config,
    ) {
        let Some(t) = target else { return };

        match t {
            FocusTarget::CommandBar => {
                if !state.interaction.command_message.contains("Unknown") {
                    Self::close(target, state, orchestrator, command_resolver, navigation_state);
                }
            }
            FocusTarget::FindFilePalette => {
                if let Some(path) = navigation_state.get_selected_path() {
                    debug!("Navigate to: {}", path);
                    Self::close(target, state, orchestrator, command_resolver, navigation_state);

                    // Parse path into profile/table
                    let parts: Vec<&str> = path.split('/').collect();
                    if parts.len() == 2 {
                        let profile = parts[0];
                        let table = parts[1];

                        // Actually load the form data!
                        let result = tokio::task::block_in_place(|| {
                            tokio::runtime::Handle::current().block_on(
                                crate::pages::forms::loader::ensure_form_loaded_and_count(
                                    grpc,
                                    state,
                                    config,
                                    orchestrator,
                                    profile,
                                    table,
                                )
                            )
                        });

                        if let Err(e) = result {
                            tracing::error!("Failed to load form: {}", e);
                            state.interaction.command_message = format!("[Load Error: {}]", e);
                            return;
                        }

                        // Navigate to the form page
                        router.current = Page::Form(path);
                    } else {
                        state.interaction.command_message = "[Invalid Path Format]".to_string();
                    }
                } else {
                    state.interaction.command_message = "[Invalid Path]".to_string();
                }
            }
            _ => {
                Self::close(target, state, orchestrator, command_resolver, navigation_state);
            }
        }
    }

    pub fn open_find_file(
        state: &AppState,
        orchestrator: &mut InputOrchestrator,
        navigation_state: &mut NavigationState,
    ) {
        orchestrator.apply_focus_intent(FocusIntent::Open(FocusTarget::FindFilePalette));
        crate::action_handlers::palette::PaletteHandler::activate_find_file(state, navigation_state);
    }

    pub fn show_incomplete(state: &mut AppState) {
        state.interaction.command_message = "[Incomplete]".to_string();
    }

    pub fn show_unknown(state: &mut AppState) {
        let cmd = state.interaction.command_input.clone();
        state.interaction.command_message = format!("[Unknown: {}]", cmd);
    }
}
