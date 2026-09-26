// src/navigation/coordinator.rs
//!
//! NavigationCoordinator - The SINGLE place where Buffer and Router sync.
//!
//! Buffer and Router are updated atomically here. Focus changes are returned
//! as FocusIntent values and applied by the tui-pages focus runtime.
//!

use crate::buffer::{AppView, BufferState};
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::navigation::{Page, Router};
use tracing::debug;

/// Navigation events that trigger coordinated state changes
#[derive(Debug, Clone)]
pub enum NavigationEvent {
    /// Navigate to a new view (adds to buffer history)
    NavigateTo(AppView),
    /// Close the current buffer and navigate to its replacement
    ReplaceCurrent(AppView),
    /// Switch to next buffer
    NextBuffer,
    /// Switch to previous buffer
    PreviousBuffer,
    /// Close current buffer
    CloseBuffer,
}

/// Result of navigation for logging/feedback
#[derive(Debug, Clone)]
pub enum NavigationResult {
    Navigated { to: AppView },
    Switched { from: AppView, to: AppView },
    Closed { closed: AppView, now_on: AppView },
    NoChange,
}

/// Coordinates navigation between Buffer, Router, and tui-pages focus intents.
pub struct NavigationCoordinator;

impl NavigationCoordinator {
    /// Processes navigation and returns the focus intent for tui-pages.
    pub fn navigate(
        event: NavigationEvent,
        router: &mut Router,
        buffer: &mut BufferState,
    ) -> (NavigationResult, Option<FocusIntent>) {
        match event {
            NavigationEvent::NavigateTo(view) => Self::navigate_to(view, router, buffer),
            NavigationEvent::ReplaceCurrent(view) => {
                let _ = Self::close_buffer(router, buffer);
                Self::navigate_to(view, router, buffer)
            }
            NavigationEvent::NextBuffer => Self::switch_buffer(true, router, buffer),
            NavigationEvent::PreviousBuffer => Self::switch_buffer(false, router, buffer),
            NavigationEvent::CloseBuffer => Self::close_buffer(router, buffer),
        }
    }

    /// Navigate to a specific view
    fn navigate_to(
        view: AppView,
        router: &mut Router,
        buffer: &mut BufferState,
    ) -> (NavigationResult, Option<FocusIntent>) {
        debug!("NavigateTo: {:?}", view);

        // 1. Update buffer history
        buffer.update_history(view.clone());
        let resolved_view = buffer.get_active_view().cloned().unwrap_or(view);

        // 2. Sync router to match
        Self::sync_router_to_view(router, &resolved_view);

        // 3. Return focus intent for the new page (caller applies it)
        let targets = Self::get_focus_targets_for_view(router);
        let focus_intent = if targets.is_empty() {
            None
        } else {
            Some(crate::focus_manager::register_page(targets))
        };

        (
            NavigationResult::Navigated { to: resolved_view },
            focus_intent,
        )
    }

    /// Switch between buffers (next/prev)
    fn switch_buffer(
        forward: bool,
        router: &mut Router,
        buffer: &mut BufferState,
    ) -> (NavigationResult, Option<FocusIntent>) {
        if buffer.history.len() <= 1 {
            return (NavigationResult::NoChange, None);
        }

        let old_index = buffer.active_index;
        let old_view = buffer.history.get(old_index).cloned();

        // Determine if current view is a workspace view (Form)
        let is_workspace = old_view.as_ref().is_some_and(AppView::is_form);

        // Find next/prev buffer in the same group
        let len = buffer.history.len();
        let mut new_index = old_index;
        let mut found = false;

        for _ in 0..len {
            new_index = if forward {
                (new_index + 1) % len
            } else {
                (new_index + len - 1) % len
            };

            let candidate = buffer.history.get(new_index).cloned();
            let candidate_is_workspace = candidate.as_ref().is_some_and(AppView::is_form);

            if candidate_is_workspace == is_workspace {
                found = true;
                break;
            }
        }

        if !found || new_index == old_index {
            return (NavigationResult::NoChange, None);
        }

        // 1. Update buffer
        buffer.active_index = new_index;
        buffer.sync_active_pane_to_active_buffer();

        // 2. Get the new active view
        let new_view = match buffer.history.get(new_index) {
            Some(v) => v.clone(),
            None => return (NavigationResult::NoChange, None),
        };

        debug!("SwitchBuffer: {:?} -> {:?}", old_view, new_view);

        // 3. Sync router
        Self::sync_router_to_view(router, &new_view);

        // 4. Return focus intent for new page (caller applies it)
        let targets = Self::get_focus_targets_for_view(router);
        let focus_intent = if targets.is_empty() {
            None
        } else {
            Some(crate::focus_manager::register_page(targets))
        };

        (
            NavigationResult::Switched {
                from: old_view.unwrap_or(AppView::Intro),
                to: new_view,
            },
            focus_intent,
        )
    }

    /// Close current buffer
    fn close_buffer(
        router: &mut Router,
        buffer: &mut BufferState,
    ) -> (NavigationResult, Option<FocusIntent>) {
        if buffer.history.is_empty() {
            return (NavigationResult::NoChange, None);
        }

        let closed_view = buffer.history.get(buffer.active_index).cloned();

        // 1. Remove from buffer
        buffer.history.remove(buffer.active_index);

        // Ensure we have at least Intro
        if buffer.history.is_empty() {
            buffer.history.push(AppView::Intro);
        }

        let preferred_view_after_close = match closed_view.as_ref() {
            Some(AppView::AddValidationRule {
                profile_name,
                return_to_set: true,
                ..
            }) => Some(AppView::AddValidationSet {
                profile_name: profile_name.clone(),
            }),
            Some(AppView::AddValidationRule {
                return_to_set: false,
                ..
            }) => Some(AppView::Admin),
            _ => None,
        };

        if let Some(preferred_view) = preferred_view_after_close {
            if let Some(index) = buffer
                .history
                .iter()
                .position(|view| view == &preferred_view)
            {
                buffer.active_index = index;
            } else {
                buffer.history.push(preferred_view);
                buffer.active_index = buffer.history.len().saturating_sub(1);
            }
        } else if buffer.active_index >= buffer.history.len() {
            // Adjust index
            buffer.active_index = buffer.history.len().saturating_sub(1);
        }

        // 2. Get new active view
        let new_view = buffer
            .history
            .get(buffer.active_index)
            .cloned()
            .unwrap_or(AppView::Intro);

        debug!("CloseBuffer: {:?} -> {:?}", closed_view, new_view);
        if let Some(closed_view) = closed_view.as_ref() {
            buffer.replace_workspace_view(closed_view, new_view.clone());
        }
        buffer.sync_active_pane_to_active_buffer();

        // 3. Sync router
        Self::sync_router_to_view(router, &new_view);

        // 4. Return focus intent (caller applies it)
        let targets = Self::get_focus_targets_for_view(router);
        let focus_intent = if targets.is_empty() {
            None
        } else {
            Some(crate::focus_manager::register_page(targets))
        };

        (
            NavigationResult::Closed {
                closed: closed_view.unwrap_or(AppView::Intro),
                now_on: new_view,
            },
            focus_intent,
        )
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // SYNC HELPERS
    // ═══════════════════════════════════════════════════════════════════════════

    /// Sync Router.current to match the given AppView
    fn sync_router_to_view(router: &mut Router, view: &AppView) {
        // Only update if different to avoid unnecessary state resets
        let current_view = Self::router_to_view(router);
        if current_view == *view {
            return;
        }

        match view {
            AppView::Connections => router.go_to_connections(),
            AppView::Intro => router.go_to_intro(),
            AppView::Auth => router.go_to_auth(),
            AppView::Login => router.go_to_login(),
            AppView::Register => router.go_to_register(),
            AppView::ChangePassword => router.go_to_change_password(),
            AppView::SshLogin => router.go_to_ssh_auth(crate::ssh_auth::state::Mode::Login),
            AppView::SshKeys => router.go_to_ssh_auth(crate::ssh_auth::state::Mode::Manage),
            AppView::Security => router.go_to_security(crate::security::Mode::Settings),
            AppView::VerifyLogin => router.go_to_security(crate::security::Mode::Verify),
            AppView::ResetPassword => router.go_to_reset_password(),
            AppView::Admin => router.go_to_admin(),
            AppView::NonAdmin => router.go_to_non_admin(),
            AppView::Print { context } => router.go_to_print(context.clone()),
            AppView::PrintPreview { data } => router.go_to_print_preview(data.clone()),
            AppView::AddValidation {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => router.go_to_add_validation(
                profile_name.clone(),
                *table_id,
                table_name.clone(),
                target_column.clone(),
            ),
            AppView::AddValidationSet { profile_name } => {
                router.go_to_add_validation_set(profile_name.clone())
            }
            AppView::AddValidationRule {
                profile_name,
                set_local,
                return_to_set,
            } => router.go_to_add_validation_rule(profile_name.clone(), *set_local, *return_to_set),
            AppView::AddValidationRulePicker { profile_name } => {
                router.go_to_add_validation_rule_picker(profile_name.clone())
            }
            AppView::AddTable { profile_name } => router.go_to_add_table(profile_name.clone()),
            AppView::AddLogic {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => router.go_to_add_logic(
                profile_name.clone(),
                *table_id,
                table_name.clone(),
                target_column.clone(),
            ),
            AppView::Import {
                profile_name,
                table_name,
            } => router.go_to_import(profile_name.clone(), table_name.clone()),
            AppView::Export {
                profile_name,
                table_name,
            } => router.go_to_export(profile_name.clone(), table_name.clone()),
            AppView::Form(path) | AppView::FormBuffer { path, .. } => router.go_to_form(path),
            AppView::Preview { target } => router.go_to_preview(target.clone()),
            AppView::Accounting { profile_name } => router.go_to_accounting(profile_name),
            AppView::Scratch => {} // Scratch is virtual, no page
        }
    }

    /// Convert Router.current to AppView
    fn router_to_view(router: &Router) -> AppView {
        match &router.current {
            Page::Connections(_) => AppView::Connections,
            Page::Intro(_) => AppView::Intro,
            Page::Auth(_) => AppView::Auth,
            Page::Login(_) => AppView::Login,
            Page::Register(_) => AppView::Register,
            Page::ChangePassword(state) => state.app_view(),
            Page::SshAuth(page) => page.app_view(),
            Page::Security(page) => page.app_view(),
            Page::Admin(_) => AppView::Admin,
            Page::NonAdmin(_) => AppView::NonAdmin,
            Page::Print(page) => AppView::Print {
                context: page.context.clone(),
            },
            Page::PrintPreview(page) => AppView::PrintPreview {
                data: page.data.clone(),
            },
            Page::AddValidation(page) => AppView::AddValidation {
                profile_name: page.state.profile_name.clone(),
                table_id: page.state.selected_table_id.unwrap_or_default(),
                table_name: page.state.selected_table_name.clone().unwrap_or_default(),
                target_column: page.state.target_column.clone(),
            },
            Page::AddValidationSet(page) => AppView::AddValidationSet {
                profile_name: page.state.profile_name.clone(),
            },
            Page::AddValidationRule(page) => AppView::AddValidationRule {
                profile_name: page.state.profile_name.clone(),
                set_local: page.state.set_local,
                return_to_set: page.state.return_to_set,
            },
            Page::AddValidationRulePicker(page) => AppView::AddValidationRulePicker {
                profile_name: page.state.profile_name.clone(),
            },
            Page::AddTable(page) => AppView::AddTable {
                profile_name: page.state.profile_name.clone(),
            },
            Page::AddLogic(page) => AppView::AddLogic {
                profile_name: page.state.profile_name.clone(),
                table_id: page.state.selected_table_id.unwrap_or_default(),
                table_name: page.state.selected_table_name.clone().unwrap_or_default(),
                target_column: page.state.target_column.clone(),
            },
            Page::Import(page) => AppView::Import {
                profile_name: page.state.target_profile.clone(),
                table_name: page.state.target_table.clone(),
            },
            Page::Export(page) => AppView::Export {
                profile_name: page.state.target_profile.clone(),
                table_name: page.state.target_table.clone(),
            },
            Page::Form(path) => AppView::Form(path.clone()),
            Page::Accounting(profile) => AppView::Accounting { profile_name: profile.clone() },
            Page::Preview(target) => AppView::Preview {
                target: target.clone(),
            },
        }
    }

    /// Get the focus targets for a given view by asking the page's Focusable implementation
    /// For Form pages, returns empty vec - focus registration is handled separately via loader.rs
    fn get_focus_targets_for_view(router: &Router) -> Vec<FocusTarget> {
        match &router.current {
            Page::Connections(state) => state.focus_targets(),
            Page::Intro(state) => state.focus_targets(),
            Page::Auth(state) => state.focus_targets(),
            Page::Login(state) => state.focus_targets(),
            Page::Register(state) => state.focus_targets(),
            Page::ChangePassword(state) => state.focus_targets(),
            Page::SshAuth(page) => page.focus_targets(),
            Page::Security(page) => page.focus_targets(),
            Page::Admin(state) => state.focus_targets(),
            Page::NonAdmin(state) => state.focus_targets(),
            Page::Print(state) => state.focus_targets(),
            Page::PrintPreview(state) => state.focus_targets(),
            Page::AddValidation(state) => state.focus_targets(),
            Page::AddValidationSet(state) => state.focus_targets(),
            Page::AddValidationRule(state) => state.focus_targets(),
            Page::AddValidationRulePicker(state) => state.focus_targets(),
            Page::AddLogic(state) => state.focus_targets(),
            Page::AddTable(state) => state.focus_targets(),
            Page::Import(state) => state.focus_targets(),
            Page::Export(state) => state.focus_targets(),
            Page::Form(_) => vec![], // Form focus handled separately via loader.rs
            Page::Preview(_) => vec![FocusTarget::Section(0)],
            Page::Accounting(_) => vec![FocusTarget::CanvasField(0)],
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// CONVENIENCE: Conversion between AppView and PageIdentifier
// ═══════════════════════════════════════════════════════════════════════════════

use crate::interaction::routing::handler::PageIdentifier;

impl From<&AppView> for PageIdentifier {
    fn from(view: &AppView) -> Self {
        match view {
            AppView::Connections => PageIdentifier::Connections,
            AppView::Intro => PageIdentifier::Intro,
            AppView::Auth => PageIdentifier::Auth,
            AppView::Login => PageIdentifier::Login,
            AppView::Register => PageIdentifier::Register,
            AppView::ChangePassword => PageIdentifier::ChangePassword,
            AppView::SshLogin | AppView::SshKeys => PageIdentifier::SshAuth,
            AppView::Security | AppView::VerifyLogin => PageIdentifier::Security,
            AppView::ResetPassword => PageIdentifier::ResetPassword,
            AppView::Admin => PageIdentifier::Admin,
            AppView::NonAdmin => PageIdentifier::NonAdmin,
            AppView::Print { .. } | AppView::PrintPreview { .. } => PageIdentifier::NonAdmin,
            AppView::AddValidation { .. } => PageIdentifier::AddValidation,
            AppView::AddValidationSet { .. } => PageIdentifier::AddValidationSet,
            AppView::AddValidationRule { .. } => PageIdentifier::AddValidationRule,
            AppView::AddValidationRulePicker { .. } => PageIdentifier::AddValidationRulePicker,
            AppView::AddTable { .. } => PageIdentifier::AddTable,
            AppView::AddLogic { .. } => PageIdentifier::AddLogic,
            AppView::Import { .. } => PageIdentifier::Admin,
            AppView::Export { .. } => PageIdentifier::Admin,
            AppView::Form(path) | AppView::FormBuffer { path, .. } => {
                PageIdentifier::Form(path.clone())
            }
            AppView::Preview { .. } => PageIdentifier::Preview,
            AppView::Accounting { .. } => PageIdentifier::Accounting,
            AppView::Scratch => PageIdentifier::Admin, // fallback
        }
    }
}
