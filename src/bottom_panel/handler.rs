// src/bottom_panel/handler.rs

use crate::action_engine::canvas_action::KeybindActionCommand;
use crate::action_engine::canvas_action::KeybindDefaults;
use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::action_handlers::overlay_input;
use crate::command_pipeline::resolver::CommandResolver;
use crate::config::binds::Config;
use crate::executor::action::AppAction;
use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::modes::general::command_navigation::NavigationState;
use crate::services::GrpcClient;
use crate::state::app::state::AppState;
// use crate::navigation::{Router, Page, AppEvent};
use crate::buffer::AppView;
use crate::navigation::{Page, Router};
use tracing::debug;

pub struct CommandHandler;

impl CommandHandler {
    pub fn command_execute(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        orchestrator: &mut InputOrchestrator,
        command_resolver: &mut CommandResolver,
        navigation_state: &mut NavigationState,
        router: &mut Router,
        grpc: &mut GrpcClient,
        config: &Config,
    ) -> Option<AppAction> {
        match target {
            Some(FocusTarget::CommandBar) => {
                if let Some(event) = handle_command_bar_nav(
                    &KeybindDefaults::Select,
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                ) {
                    return event;
                }
                None
            }
            Some(FocusTarget::FindFilePalette) => {
                if let Some(event) = handle_find_file_nav(
                    &KeybindDefaults::Select,
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                    router,
                    grpc,
                    config,
                ) {
                    return event;
                }
                None
            }
            _ => None,
        }
    }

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
            FocusTarget::CommandBar => {}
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

    pub fn open_find_file(
        state: &AppState,
        orchestrator: &mut InputOrchestrator,
        navigation_state: &mut NavigationState,
    ) {
        orchestrator.apply_focus_intent(FocusIntent::Open(FocusTarget::FindFilePalette));
        crate::action_handlers::palette::PaletteHandler::activate_find_file(
            state,
            navigation_state,
        );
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
) -> Option<Option<AppAction>> {
    // only find palette handling
    if !matches!(
        orchestrator.focus().current(),
        Some(FocusTarget::FindFilePalette)
    ) {
        return None; // Not handled
    }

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
            // Inline the original FindFilePalette command_execute logic
            let path = navigation_state.get_selected_path()?;
            debug!("Navigate to: {}", path);

            CommandHandler::close(
                orchestrator.focus().current().as_ref(),
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );

            let resolved_path = if matches!(
                navigation_state.navigation_type,
                crate::modes::general::command_navigation::NavigationType::TableTree
            ) {
                let table = path.rsplit('/').next().unwrap_or(path.as_str());
                if let Some(selected_profile) = state.selected_profile.as_ref() {
                    format!("{}/{}", selected_profile, table)
                } else {
                    path
                }
            } else {
                path
            };

            let parts: Vec<&str> = resolved_path.split('/').collect();
            if parts.len() != 2 {
                state.interaction.command_message = "[Invalid Path Format]".to_string();
                return Some(None);
            }

            let (profile, table) = (parts[0], parts[1]);
            let result = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(
                    crate::pages::forms::loader::ensure_form_loaded_and_count(
                        grpc,
                        state,
                        config,
                        orchestrator,
                        profile,
                        table,
                    ),
                )
            });

            if let Err(e) = result {
                tracing::error!("Failed to load form: {}", e);
                state.interaction.command_message = format!("[Load Error: {}]", e);
                return Some(None);
            }

            router.current = Page::Form(resolved_path.clone());
            Some(Some(AppAction::Navigate(AppView::Form(resolved_path))))
        }
        KeybindDefaults::Escape => {
            CommandHandler::close(
                orchestrator.focus().current().as_ref(),
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );
            Some(None)
        }
        _ => None,
    }
}

/// Returns Some(event) if handled, None to fall through to default
pub fn handle_command_bar_nav(
    nav: &KeybindDefaults,
    state: &mut AppState,
    orchestrator: &mut InputOrchestrator,
    command_resolver: &mut CommandResolver,
    navigation_state: &mut NavigationState,
) -> Option<Option<AppAction>> {
    // only handle when CommandBar is focused
    if !matches!(
        orchestrator.focus().current(),
        Some(FocusTarget::CommandBar)
    ) {
        return None;
    }

    match nav {
        KeybindDefaults::Select => {
            // Enter submits the command and closes the command bar if it’s valid
            let msg = &state.interaction.command_message;
            if !msg.contains("Unknown") {
                CommandHandler::close(
                    orchestrator.focus().current().as_ref(),
                    state,
                    orchestrator,
                    command_resolver,
                    navigation_state,
                );
            }
            Some(None)
        }
        KeybindDefaults::Escape => {
            // ESC closes the command bar entirely
            CommandHandler::close(
                orchestrator.focus().current().as_ref(),
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );
            Some(None)
        }
        _ => None,
    }
}
