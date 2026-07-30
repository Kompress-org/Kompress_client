// src/bottom_panel/handler.rs

use crate::buffer::AppView;
use crate::config::binds::Config;
use crate::executor::action::AppAction;
use crate::focus_manager::{ClientFocusManager, FocusManagerExt, FocusTarget};
use crate::interaction::action::KeybindDefaults;
use crate::interaction::action::ResolvedAction;
use crate::modes::general::command_navigation::NavigationState;
use crate::services::GrpcClient;
use crate::state::app::state::AppState;
use tracing::debug;
use tui_pages::CommandResolver;

pub struct CommandHandler;

impl CommandHandler {
    pub fn command_execute(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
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
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
    ) {
        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();
        state
            .interaction
            .command_input
            .refresh_completions(&command_resolver.registry);
        orchestrator
            .apply_client_focus_intent(crate::focus_manager::focus_open(FocusTarget::CommandBar));
    }

    pub fn close(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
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
        orchestrator.apply_client_focus_intent(crate::focus_manager::focus_close(t.clone()));
    }

    pub fn backspace(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) {
        let Some(t) = target else { return };

        match t {
            FocusTarget::CommandBar => {
                state.interaction.command_input.backspace();
                command_resolver.touch();
                state
                    .interaction
                    .command_input
                    .refresh_completions(&command_resolver.registry);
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
        orchestrator: &mut ClientFocusManager,
        navigation_state: &mut NavigationState,
    ) {
        orchestrator.apply_client_focus_intent(crate::focus_manager::focus_open(
            FocusTarget::FindFilePalette,
        ));
        crate::bottom_panel::find_file_palette::activate_find_file(state, navigation_state);
    }

    pub fn show_incomplete(state: &mut AppState) {
        state.interaction.command_message = crate::tr!("cmdline-incomplete");
    }

    pub fn show_unknown(state: &mut AppState) {
        let cmd = state.interaction.command_input.text().to_string();
        state.interaction.command_message = crate::tr!("cmdline-unknown", "cmd" => cmd.to_string());
    }
}

/// Returns Some(event) if handled, None to fall through to default
pub fn handle_find_file_nav(
    nav: &KeybindDefaults,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
    grpc: &mut GrpcClient,
    config: &Config,
) -> Option<Option<AppAction>> {
    // only find palette handling
    if !matches!(
        orchestrator.current_target(),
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
                orchestrator.current_target().as_ref(),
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
                state.interaction.command_message = crate::tr!("cmdline-invalid-path");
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
                state.interaction.command_message =
                    crate::tr!("cmdline-load-error", "error" => e.to_string());
                return Some(None);
            }

            Some(Some(AppAction::Navigate(AppView::Form(resolved_path))))
        }
        KeybindDefaults::Escape => {
            CommandHandler::close(
                orchestrator.current_target().as_ref(),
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
    orchestrator: &mut ClientFocusManager,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
) -> Option<Option<AppAction>> {
    // only handle when CommandBar is focused
    if !matches!(orchestrator.current_target(), Some(FocusTarget::CommandBar)) {
        return None;
    }

    match nav {
        KeybindDefaults::Up | KeybindDefaults::Prev => {
            if state.interaction.command_input.history_previous() {
                state
                    .interaction
                    .command_input
                    .refresh_completions(&command_resolver.registry);
            }
            Some(None)
        }
        KeybindDefaults::Down | KeybindDefaults::Next => {
            if state.interaction.command_input.history_next() {
                state
                    .interaction
                    .command_input
                    .refresh_completions(&command_resolver.registry);
            }
            Some(None)
        }
        KeybindDefaults::Select => {
            // Enter submits the command and closes the command bar if it’s valid
            let msg = &state.interaction.command_message;
            if !msg.contains("Unknown") {
                CommandHandler::close(
                    orchestrator.current_target().as_ref(),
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
                orchestrator.current_target().as_ref(),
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
