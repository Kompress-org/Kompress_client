// src/bottom_panel/handler.rs

use crate::action_engine::canvas_action::KeybindActionCommand;
use crate::action_engine::canvas_action::KeybindDefaults;
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::action_handlers::overlay_input;
use crate::command_pipeline::resolver::CommandResolver;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::modes::general::command_navigation::NavigationState;
use crate::state::app::state::AppState;
use crate::config::binds::Config;
use crate::services::GrpcClient;
use crate::navigation::{Router, Page, AppEvent};
use crate::buffer::AppView;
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
    ) -> Option<AppEvent> {
        let t = target?;

        match t {
            FocusTarget::CommandBar => {
                if !state.interaction.command_message.contains("Unknown") {
                    Self::close(target, state, orchestrator, command_resolver, navigation_state);
                }
                None
            }
            
            FocusTarget::FindFilePalette => {
                let path = navigation_state.get_selected_path()?;
                debug!("Navigate to: {}", path);
                
                Self::close(target, state, orchestrator, command_resolver, navigation_state);

                let parts: Vec<&str> = path.split('/').collect();
                if parts.len() != 2 {
                    state.interaction.command_message = "[Invalid Path Format]".to_string();
                    return None;
                }

                let (profile, table) = (parts[0], parts[1]);

                let result = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(
                        crate::pages::forms::loader::ensure_form_loaded_and_count(
                            grpc, state, config, orchestrator, profile, table,
                        )
                    )
                });

                if let Err(e) = result {
                    tracing::error!("Failed to load form: {}", e);
                    state.interaction.command_message = format!("[Load Error: {}]", e);
                    return None;
                }

                router.current = Page::Form(path.clone());
                Some(AppEvent::Navigate(AppView::Form(path)))
            }
            
            _ => {
                Self::close(target, state, orchestrator, command_resolver, navigation_state);
                None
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

/// Returns Some(event) if handled, None to fall through to default
pub fn handle_find_file_nav(
    nav: &KeybindDefaults,
    state: &mut AppState,
    orchestrator: &mut InputOrchestrator,
    command_resolver: &mut CommandResolver,
    navigation_state: &mut NavigationState,
    router: &mut Router,
    grpc: &mut GrpcClient,
    config: &Config,
) -> Option<Option<AppEvent>> {
    // only find palette handling
    if !matches!(orchestrator.focus().current(), Some(FocusTarget::FindFilePalette)) {
        return None; // Not handled
    }

    let current = orchestrator.focus().current();
    let target = current.as_ref();

    match nav {
        KeybindDefaults::Up | KeybindDefaults::Prev => {
            navigation_state.select_previous();
            state.interaction.command_message.clear();
            Some(None)
        }
        KeybindDefaults::Down | KeybindDefaults::Next => {
            navigation_state.select_next();
            state.interaction.command_message.clear();
            Some(None)
        }
        KeybindDefaults::Select => {
            let event = CommandHandler::command_execute(
                target, state, orchestrator, command_resolver,
                navigation_state, router, grpc, config,
            );
            Some(event)
        }
        KeybindDefaults::Escape => {
            CommandHandler::close(target, state, orchestrator, command_resolver, navigation_state);
            Some(None)
        }
        _ => None,
    }
}
