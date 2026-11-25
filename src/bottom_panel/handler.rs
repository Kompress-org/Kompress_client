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
use tui_pages::{CommandResolver, RoutingOutcome};

pub struct CommandHandler;

impl CommandHandler {
    pub fn refresh_completions(
        state: &mut AppState,
        command_resolver: &CommandResolver<ResolvedAction>,
    ) {
        let profile_names = state
            .profile_tree
            .profiles
            .iter()
            .map(|profile| profile.name.clone())
            .collect::<Vec<_>>();
        let form = state
            .current_view_profile_name
            .as_deref()
            .zip(state.current_view_table_name.as_deref())
            .and_then(|(profile, table)| {
                state.form_state_for_path_ref(&format!("{profile}/{table}"))
            });
        let form_columns = form
            .map(|form| {
                form.fields
                    .iter()
                    .enumerate()
                    .filter(|(index, field)| {
                        !field.is_computed && !form.is_filter_locked_field(*index)
                    })
                    .map(|(_, field)| field.data_key.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let carry_rules = form
            .and_then(|form| crate::pages::forms::behaviour::carry_fields(
                state.carry_edit_scope().rules(&form.carry_rules),
                &common::carry::CarryDestination::This,
            ))
            .map(|fields| fields.iter()
                .map(|(field, rule)| (field.clone(), rule.kind()))
                .collect())
            .unwrap_or_default();
        let command_input = &state.interaction.command_input;
        let context = crate::bottom_panel::commands::CommandCompletionContext {
            theme_names: command_input.theme_names(),
            profile_names: &profile_names,
            form_columns: &form_columns,
            carry_rules,
        };
        let entries = crate::bottom_panel::commands::completions(
            command_input.text(),
            &command_resolver.registry,
            &context,
        );
        state.interaction.command_input.set_completions(entries);
        crate::bottom_panel::commands::theme::preview::sync(state);
    }

    /// Tab / Shift-Tab through the completion menu.
    ///
    /// Cycling only writes the selected entry into the input, leaving the
    /// cursor at its end. The candidate list is never rebuilt here: the menu
    /// belongs to the text the user typed, so repeated Tab walks the same
    /// candidates instead of descending into whatever the entry it just
    /// inserted offers next. Typing is what moves to the next level.
    pub fn cycle_completions(
        state: &mut AppState,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        forward: bool,
    ) {
        let moved = if forward {
            state.interaction.command_input.completion_next()
        } else {
            state.interaction.command_input.completion_previous()
        };
        if !moved {
            return;
        }
        command_resolver.touch();
        crate::bottom_panel::commands::theme::preview::sync(state);
    }

    pub fn open(
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
    ) {
        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();
        Self::refresh_completions(state, command_resolver);
        orchestrator.apply_client_focus_intent(crate::focus_manager::focus_open(
            FocusTarget::Overlay(crate::focus_manager::Control::CommandBar),
        ));
    }

    pub fn close(
        target: Option<&FocusTarget>,
        state: &mut AppState,
        orchestrator: &mut ClientFocusManager,
        command_resolver: &mut CommandResolver<ResolvedAction>,
        navigation_state: &mut NavigationState,
    ) {
        let Some(t) = target else { return };

        crate::bottom_panel::commands::theme::preview::restore(state);
        state.interaction.command_input.clear();
        state.interaction.command_message.clear();
        command_resolver.reset();

        match t {
            FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) => {}
            FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => {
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
            FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) => {
                state.interaction.command_input.backspace();
                command_resolver.touch();
                Self::refresh_completions(state, command_resolver);
            }
            FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => {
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
            FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette),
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

pub fn handle_find_file_nav(
    nav: &KeybindDefaults,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
    grpc: &mut GrpcClient,
    config: &Config,
) -> RoutingOutcome<AppAction> {
    // only find palette handling
    if !matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Overlay(
            crate::focus_manager::Control::FindFilePalette
        ))
    ) {
        return RoutingOutcome::continue_routing();
    }

    match nav {
        KeybindDefaults::Up | KeybindDefaults::Prev => {
            navigation_state.select_previous();
            state.interaction.command_message.clear();
            RoutingOutcome::none()
        }
        KeybindDefaults::Down | KeybindDefaults::Next => {
            navigation_state.select_next();
            state.interaction.command_message.clear();
            RoutingOutcome::none()
        }
        KeybindDefaults::Select => {
            // Inline the original FindFilePalette command_execute logic
            let Some(path) = navigation_state.get_selected_path() else {
                return RoutingOutcome::continue_routing();
            };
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
                return RoutingOutcome::none();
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
                let reason = e
                    .chain()
                    .rev()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(": ");
                state.interaction.command_message =
                    crate::tr!("cmdline-load-error", "error" => reason);
                return RoutingOutcome::none();
            }

            RoutingOutcome::effect(AppAction::Navigate(AppView::Form(resolved_path)))
        }
        KeybindDefaults::Escape => {
            CommandHandler::close(
                orchestrator.current_target().as_ref(),
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );
            RoutingOutcome::none()
        }
        _ => RoutingOutcome::continue_routing(),
    }
}

pub fn handle_command_bar_nav(
    nav: &KeybindDefaults,
    state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
    command_resolver: &mut CommandResolver<ResolvedAction>,
    navigation_state: &mut NavigationState,
) -> RoutingOutcome<AppAction> {
    // only handle when CommandBar is focused
    if !matches!(
        orchestrator.current_target(),
        Some(FocusTarget::Overlay(
            crate::focus_manager::Control::CommandBar
        ))
    ) {
        return RoutingOutcome::continue_routing();
    }

    match nav {
        KeybindDefaults::Up | KeybindDefaults::Prev => {
            let completion_active = state.interaction.command_input.is_completion_cycle_active();
            let outcome = state.interaction.command_input.handle_interaction_intent(
                tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Previous),
            );
            if !outcome.is_handled() {
                return RoutingOutcome::continue_routing();
            }
            if completion_active {
                crate::bottom_panel::commands::theme::preview::sync(state);
            } else {
                CommandHandler::refresh_completions(state, command_resolver);
            }
            RoutingOutcome::none()
        }
        KeybindDefaults::Down | KeybindDefaults::Next => {
            let completion_active = state.interaction.command_input.is_completion_cycle_active();
            let outcome = state.interaction.command_input.handle_interaction_intent(
                tui_pages::InteractionIntent::Move(tui_pages::InteractionMovement::Next),
            );
            if !outcome.is_handled() {
                return RoutingOutcome::continue_routing();
            }
            if completion_active {
                crate::bottom_panel::commands::theme::preview::sync(state);
            } else {
                CommandHandler::refresh_completions(state, command_resolver);
            }
            RoutingOutcome::none()
        }
        KeybindDefaults::Select | KeybindDefaults::Escape => {
            // The command text was already submitted while the action was
            // resolved; unknown and incomplete commands never reach here.
            let intent = if matches!(nav, KeybindDefaults::Select) {
                tui_pages::InteractionIntent::Select
            } else {
                tui_pages::InteractionIntent::Exit
            };
            let outcome = state.interaction.command_input.handle_interaction_intent(intent);
            if !outcome.effects.iter().any(|effect| matches!(
                effect,
                tui_pages::PromptEffect::SubmitRequested | tui_pages::PromptEffect::CloseRequested
            )) {
                return RoutingOutcome::continue_routing();
            }
            CommandHandler::close(
                orchestrator.current_target().as_ref(),
                state,
                orchestrator,
                command_resolver,
                navigation_state,
            );
            RoutingOutcome::none()
        }
        _ => RoutingOutcome::continue_routing(),
    }
}
