// src/navigation/coordinator.rs
//!
//! NavigationCoordinator - The SINGLE place where Buffer and Router sync.
//!
//! BEFORE: Buffer, Router, FocusManager updated separately → desync bugs
//! AFTER:  Buffer and Router updated atomically; FocusIntent returned to caller
//!
//! The coordinator is now a "pure" decision-maker. It returns a FocusIntent
//! instead of applying changes itself. The InputOrchestrator is the sole mutation point.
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
    ) -> (NavigationResult, Option<FocusIntent>) {
        match event {
            NavigationEvent::NavigateTo(view) => Self::navigate_to(view, router, buffer),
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

        // 2. Sync router to match
        Self::sync_router_to_view(router, &view);

        // 3. Return focus intent for the new page (caller applies it)
        let targets = Self::get_focus_targets_for_view(&view, router);
        let focus_intent = if targets.is_empty() {
            None
        } else {
            Some(FocusIntent::RegisterPage(targets))
        };

        (NavigationResult::Navigated { to: view }, focus_intent)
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

        // Calculate new index
        let len = buffer.history.len();
        let new_index = if forward {
            (buffer.active_index + 1) % len
        } else {
            (buffer.active_index + len - 1) % len
        };

        if new_index == old_index {
            return (NavigationResult::NoChange, None);
        }

        // 1. Update buffer
        buffer.active_index = new_index;

        // 2. Get the new active view
        let new_view = match buffer.history.get(new_index) {
            Some(v) => v.clone(),
            None => return (NavigationResult::NoChange, None),
        };

        debug!("SwitchBuffer: {:?} -> {:?}", old_view, new_view);

        // 3. Sync router
        Self::sync_router_to_view(router, &new_view);

        // 4. Return focus intent for new page (caller applies it)
        let targets = Self::get_focus_targets_for_view(&new_view, router);
        let focus_intent = if targets.is_empty() {
            None
        } else {
            Some(FocusIntent::RegisterPage(targets))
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

        // Adjust index
        if buffer.active_index >= buffer.history.len() {
            buffer.active_index = buffer.history.len().saturating_sub(1);
        }

        // 2. Get new active view
        let new_view = buffer
            .history
            .get(buffer.active_index)
            .cloned()
            .unwrap_or(AppView::Intro);

        debug!("CloseBuffer: {:?} -> {:?}", closed_view, new_view);

        // 3. Sync router
        Self::sync_router_to_view(router, &new_view);

        // 4. Return focus intent (caller applies it)
        let targets = Self::get_focus_targets_for_view(&new_view, router);
        let focus_intent = if targets.is_empty() {
            None
        } else {
            Some(FocusIntent::RegisterPage(targets))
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
            AppView::Intro => router.go_to_intro(),
            AppView::Login => router.go_to_login(),
            AppView::Register => router.go_to_register(),
            AppView::Admin => router.go_to_admin(),
            AppView::NonAdmin => router.go_to_non_admin(),
            AppView::AddTable => router.go_to_add_table(),
            AppView::AddTable2 => router.go_to_add_table2("default".to_string()),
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
            Page::NonAdmin(_) => AppView::NonAdmin,
            Page::AddTable(_) => AppView::AddTable,
            Page::AddTable2(_) => AppView::AddTable2,
            Page::AddLogic(_) => AppView::AddLogic,
            Page::Form(path) => AppView::Form(path.clone()),
        }
    }

    /// Get the focus targets for a given view by asking the page's Focusable implementation
    /// For Form pages, returns empty vec - focus registration is handled separately via loader.rs
    fn get_focus_targets_for_view(view: &AppView, router: &Router) -> Vec<FocusTarget> {
        match &router.current {
            Page::Intro(state) => state.focus_targets(),
            Page::Login(state) => state.focus_targets(),
            Page::Register(state) => state.focus_targets(),
            Page::Admin(state) => state.focus_targets(),
            Page::NonAdmin(state) => state.focus_targets(),
            Page::AddLogic(state) => state.focus_targets(),
            Page::AddTable(state) => state.focus_targets(),
            Page::AddTable2(state) => state.focus_targets(),
            Page::Form(_) => vec![], // Form focus handled separately via loader.rs
        }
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
            AppView::NonAdmin => PageIdentifier::NonAdmin,
            AppView::AddTable => PageIdentifier::AddTable,
            AppView::AddTable2 => PageIdentifier::AddTable2,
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
            PageIdentifier::NonAdmin => AppView::NonAdmin,
            PageIdentifier::AddTable => AppView::AddTable,
            PageIdentifier::AddTable2 => AppView::AddTable2,
            PageIdentifier::AddLogic => AppView::AddLogic,
            PageIdentifier::Form(path) => AppView::Form(path.clone()),
        }
    }
}
