// src/navigation/coordinator.rs
//!
//! NavigationCoordinator - The SINGLE place where Buffer and Router sync.
//!
//! Buffer and Router are updated atomically here. Focus changes are returned
//! as FocusIntent values and applied by the tui-pages focus runtime.
//!

use crate::buffer::{AppView, BufferState, PaneEditors};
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
        pane_editors: &mut PaneEditors,
    ) -> (NavigationResult, Option<FocusIntent>) {
        match event {
            NavigationEvent::NavigateTo(view) => Self::navigate_to(view, router, buffer, pane_editors),
            NavigationEvent::ReplaceCurrent(view) => {
                let _ = Self::close_buffer(router, buffer, pane_editors);
                Self::navigate_to(view, router, buffer, pane_editors)
            }
            NavigationEvent::NextBuffer => Self::switch_buffer(true, router, buffer, pane_editors),
            NavigationEvent::PreviousBuffer => Self::switch_buffer(false, router, buffer, pane_editors),
            NavigationEvent::CloseBuffer => Self::close_buffer(router, buffer, pane_editors),
        }
    }

    /// Navigate to a specific view
    fn navigate_to(
        view: AppView,
        router: &mut Router,
        buffer: &mut BufferState,
        pane_editors: &mut PaneEditors,
    ) -> (NavigationResult, Option<FocusIntent>) {
        debug!("NavigateTo: {:?}", view);

        // 1. Update buffer history
        pane_editors.navigate_to(buffer, view.clone());
        let resolved_view = buffer.get_active_view().cloned().unwrap_or(view);

        // 2. Sync router to match
        router.load(&resolved_view);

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
        pane_editors: &mut PaneEditors,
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
        pane_editors.sync_editor_pane(buffer);

        // 2. Get the new active view
        let new_view = match buffer.history.get(new_index) {
            Some(v) => v.clone(),
            None => return (NavigationResult::NoChange, None),
        };

        debug!("SwitchBuffer: {:?} -> {:?}", old_view, new_view);

        // 3. Sync router
        router.load(&new_view);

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
        pane_editors: &mut PaneEditors,
    ) -> (NavigationResult, Option<FocusIntent>) {
        if buffer.history.is_empty() {
            return (NavigationResult::NoChange, None);
        }

        let closed_view = buffer.get_active_view().cloned();

        // 1. Remove from buffer
        let active_index = buffer.active_index;
        buffer.history.remove(active_index);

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
            pane_editors.replace_client_view(buffer, closed_view, new_view.clone());
        }
        pane_editors.sync_editor_pane(buffer);

        // 3. Sync router
        router.load(&new_view);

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

    /// Get the focus targets for a given view by asking the page's Focusable implementation
    /// For Form pages, returns empty vec - focus registration is handled separately via loader.rs
    fn get_focus_targets_for_view(router: &Router) -> Vec<FocusTarget> {
        match &router.current {
            Page::Welcome(state) => state.focus_targets(),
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
            AppView::Welcome => PageIdentifier::Welcome,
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
