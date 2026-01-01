// src/navigation/coordinator.rs
//!
//! NavigationCoordinator - The SINGLE place where Buffer, Router, and FocusManager sync.
//!
//! BEFORE: Buffer, Router, FocusManager updated separately → desync bugs
//! AFTER:  All three updated atomically through this coordinator
//!

use crate::buffer::{AppView, BufferState};
use crate::focus_manager::{FocusManager, FocusTarget};
use crate::navigation::{Page, Router};
use tracing::debug;

/// Navigation events that trigger coordinated state changes
#[derive(Debug, Clone)]
pub enum NavigationEvent {
    /// Navigate to a new view (adds to buffer history)
    NavigateTo(AppView),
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

/// Coordinates navigation between Buffer, Router, and FocusManager.
/// This ensures all three stay in sync.
pub struct NavigationCoordinator;

impl NavigationCoordinator {
    /// Main entry point - processes navigation and syncs all systems
    pub fn navigate(
        event: NavigationEvent,
        router: &mut Router,
        buffer: &mut BufferState,
        focus_manager: &mut FocusManager,
    ) -> NavigationResult {
        match event {
            NavigationEvent::NavigateTo(view) => {
                Self::navigate_to(view, router, buffer, focus_manager)
            }
            NavigationEvent::NextBuffer => {
                Self::switch_buffer(true, router, buffer, focus_manager)
            }
            NavigationEvent::PreviousBuffer => {
                Self::switch_buffer(false, router, buffer, focus_manager)
            }
            NavigationEvent::CloseBuffer => {
                Self::close_buffer(router, buffer, focus_manager)
            }
        }
    }

    /// Navigate to a specific view
    fn navigate_to(
        view: AppView,
        router: &mut Router,
        buffer: &mut BufferState,
        focus_manager: &mut FocusManager,
    ) -> NavigationResult {
        debug!("NavigateTo: {:?}", view);

        // 1. Update buffer history
        buffer.update_history(view.clone());

        // 2. Sync router to match
        Self::sync_router_to_view(router, &view);

        // 3. Register focus targets for the new page
        let targets = Self::get_focus_targets_for_view(&view, router);
        focus_manager.register_page(targets);

        NavigationResult::Navigated { to: view }
    }

    /// Switch between buffers (next/prev)
    fn switch_buffer(
        forward: bool,
        router: &mut Router,
        buffer: &mut BufferState,
        focus_manager: &mut FocusManager,
    ) -> NavigationResult {
        if buffer.history.len() <= 1 {
            return NavigationResult::NoChange;
        }

        let old_index = buffer.active_index;
        let old_view = buffer.history.get(old_index).cloned();

        // Calculate new index
        let len = buffer.history.len();
        let new_index = if forward {
            (buffer.active_index + 1) % len
        } else {
            (buffer.active_index + len - 1) % len
        };

        if new_index == old_index {
            return NavigationResult::NoChange;
        }

        // 1. Update buffer
        buffer.active_index = new_index;

        // 2. Get the new active view
        let new_view = match buffer.history.get(new_index) {
            Some(v) => v.clone(),
            None => return NavigationResult::NoChange,
        };

        debug!("SwitchBuffer: {:?} -> {:?}", old_view, new_view);

        // 3. Sync router
        Self::sync_router_to_view(router, &new_view);

        // 4. Register focus targets for new page
        let targets = Self::get_focus_targets_for_view(&new_view, router);
        focus_manager.register_page(targets);

        NavigationResult::Switched {
            from: old_view.unwrap_or(AppView::Intro),
            to: new_view,
        }
    }

    /// Close current buffer
    fn close_buffer(
        router: &mut Router,
        buffer: &mut BufferState,
        focus_manager: &mut FocusManager,
    ) -> NavigationResult {
        if buffer.history.is_empty() {
            return NavigationResult::NoChange;
        }

        let closed_view = buffer.history.get(buffer.active_index).cloned();

        // 1. Remove from buffer
        buffer.history.remove(buffer.active_index);

        // Ensure we have at least Intro
        if buffer.history.is_empty() {
            buffer.history.push(AppView::Intro);
        }

        // Adjust index
        if buffer.active_index >= buffer.history.len() {
            buffer.active_index = buffer.history.len().saturating_sub(1);
        }

        // 2. Get new active view
        let new_view = buffer.history.get(buffer.active_index).cloned()
            .unwrap_or(AppView::Intro);

        debug!("CloseBuffer: {:?} -> {:?}", closed_view, new_view);

        // 3. Sync router
        Self::sync_router_to_view(router, &new_view);

        // 4. Register focus targets
        let targets = Self::get_focus_targets_for_view(&new_view, router);
        focus_manager.register_page(targets);

        NavigationResult::Closed {
            closed: closed_view.unwrap_or(AppView::Intro),
            now_on: new_view,
        }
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
            AppView::Intro => router.go_to_intro(),
            AppView::Login => router.go_to_login(),
            AppView::Register => router.go_to_register(),
            AppView::Admin => router.go_to_admin(),
            AppView::AddTable => router.go_to_add_table(),
            AppView::AddLogic => router.go_to_add_logic(),
            AppView::Form(path) => router.go_to_form(path),
            AppView::Scratch => {} // Scratch is virtual, no page
        }
    }

    /// Convert Router.current to AppView
    fn router_to_view(router: &Router) -> AppView {
        match &router.current {
            Page::Intro(_) => AppView::Intro,
            Page::Login(_) => AppView::Login,
            Page::Register(_) => AppView::Register,
            Page::Admin(_) => AppView::Admin,
            Page::AddTable(_) => AppView::AddTable,
            Page::AddLogic(_) => AppView::AddLogic,
            Page::Form(path) => AppView::Form(path.clone()),
        }
    }

    /// Get the focus targets for a given view
    /// This centralizes "what's focusable on each page"
    fn get_focus_targets_for_view(view: &AppView, router: &Router) -> Vec<FocusTarget> {
        match view {
            AppView::Intro => vec![
                FocusTarget::Button("continue".into()),
                FocusTarget::Button("admin".into()),
                FocusTarget::Button("login".into()),
                FocusTarget::Button("register".into()),
            ],

            AppView::Login => vec![
                FocusTarget::CanvasField(0), // username
                FocusTarget::CanvasField(1), // password
                FocusTarget::Button("login".into()),
                FocusTarget::Button("return".into()),
            ],

            AppView::Register => vec![
                FocusTarget::CanvasField(0), // username
                FocusTarget::CanvasField(1), // password
                FocusTarget::CanvasField(2), // confirm password
                FocusTarget::Button("register".into()),
                FocusTarget::Button("return".into()),
            ],

            AppView::Admin => vec![
                FocusTarget::Button("add_table".into()),
                FocusTarget::Button("add_logic".into()),
                FocusTarget::Button("logout".into()),
            ],

            AppView::AddTable => vec![
                FocusTarget::CanvasField(0),
                FocusTarget::Button("submit".into()),
                FocusTarget::Button("cancel".into()),
            ],

            AppView::AddLogic => vec![
                FocusTarget::CanvasField(0),
                FocusTarget::Button("submit".into()),
                FocusTarget::Button("cancel".into()),
            ],

            AppView::Form(path) => {
                // Get field count from form - you may need to adjust this
                // based on how you get field count from the router/state
                Self::get_form_targets(path, router)
            }

            AppView::Scratch => vec![],
        }
    }

    /// Get focus targets for a form page
    fn get_form_targets(path: &str, router: &Router) -> Vec<FocusTarget> {
        // Try to get field count from the current page state
        let field_count = match &router.current {
            Page::Form(form_path) if form_path == path => {
                // TODO: Get actual field count from form state
                // For now, use a reasonable default
                5
            }
            _ => 5,
        };

        let mut targets: Vec<FocusTarget> = (0..field_count)
            .map(FocusTarget::CanvasField)
            .collect();

        targets.push(FocusTarget::Button("save".into()));
        targets.push(FocusTarget::Button("revert".into()));

        targets
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// CONVENIENCE: Conversion between AppView and PageIdentifier
// ═══════════════════════════════════════════════════════════════════════════════

use crate::action_engine::action_decider::handler::PageIdentifier;

impl From<&AppView> for PageIdentifier {
    fn from(view: &AppView) -> Self {
        match view {
            AppView::Intro => PageIdentifier::Intro,
            AppView::Login => PageIdentifier::Login,
            AppView::Register => PageIdentifier::Register,
            AppView::Admin => PageIdentifier::Admin,
            AppView::AddTable => PageIdentifier::AddTable,
            AppView::AddLogic => PageIdentifier::AddLogic,
            AppView::Form(path) => PageIdentifier::Form(path.clone()),
            AppView::Scratch => PageIdentifier::Admin, // fallback
        }
    }
}

impl From<&PageIdentifier> for AppView {
    fn from(page: &PageIdentifier) -> Self {
        match page {
            PageIdentifier::Intro => AppView::Intro,
            PageIdentifier::Login => AppView::Login,
            PageIdentifier::Register => AppView::Register,
            PageIdentifier::Admin => AppView::Admin,
            PageIdentifier::AddTable => AppView::AddTable,
            PageIdentifier::AddLogic => AppView::AddLogic,
            PageIdentifier::Form(path) => AppView::Form(path.clone()),
        }
    }
}
