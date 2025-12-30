// src/pages/navigation.rs
//!
//! Centralized navigation logic for Router.
//! 
//! This module provides type-safe navigation methods that handle:
//! - Page state creation
//! - Focus target registration
//! - Router navigation
//!
//! # Usage
//! ```rust
//! // Instead of:
//! // let page = LoginFormState::new();
//! // orchestrator.apply_focus_intent(FocusIntent::RegisterPage(page.focus_targets()));
//! // router.navigate(Page::Login(page));
//!
//! // Now:
//! router.navigate_to_login(orchestrator);
//! ```

use crate::action_engine::orchestrator::logic::InputOrchestrator;
use crate::focus_manager::{FocusIntent, Focusable};
use crate::pages::{Page, Router};
use crate::pages::intro::state::IntroState;
use crate::pages::login::state::LoginFormState;
use crate::pages::register::state::RegisterFormState;
use crate::pages::admin::admin::state::AdminState;
use crate::state::app::state::AppState;

/// Result of an async navigation that may need additional work
pub enum NavigationResult {
    /// Navigation completed successfully
    Done,
    /// Navigation completed but admin state needs refresh
    NeedsAdminRefresh(AdminState),
    /// No navigation needed (already on target page)
    NoOp,
}

impl Router {
    // ═══════════════════════════════════════════════════════════════════════
    // SIMPLE NAVIGATION (no external dependencies)
    // ═══════════════════════════════════════════════════════════════════════

    /// Navigate to the intro page
    pub fn navigate_to_intro(&mut self) -> bool {
        if matches!(self.current, Page::Intro(_)) {
            return false;
        }
        self.navigate(Page::Intro(IntroState::default()));
        true
    }

    /// Navigate to the login page with focus registration
    pub fn navigate_to_login(&mut self, orchestrator: &mut InputOrchestrator) -> bool {
        if matches!(self.current, Page::Login(_)) {
            return false;
        }
        let page = LoginFormState::new();
        orchestrator.apply_focus_intent(FocusIntent::RegisterPage(page.focus_targets()));
        self.navigate(Page::Login(page));
        true
    }

    /// Navigate to the register page with focus registration
    pub fn navigate_to_register(&mut self, orchestrator: &mut InputOrchestrator) -> bool {
        if matches!(self.current, Page::Register(_)) {
            return false;
        }
        let page = RegisterFormState::new();
        orchestrator.apply_focus_intent(FocusIntent::RegisterPage(page.focus_targets()));
        self.navigate(Page::Register(page));
        true
    }

    /// Navigate to a form page by path
    /// 
    /// # Arguments
    /// * `path` - Form path in format "profile/table"
    /// * `app_state` - Mutable reference to update current view table
    pub fn navigate_to_form(
        &mut self,
        path: &str,
        app_state: &mut AppState,
    ) -> bool {
        // Update app_state with current view table
        if let Some((profile, table)) = path.split_once('/') {
            app_state.set_current_view_table(profile.to_string(), table.to_string());
        }
        self.navigate(Page::Form(path.to_string()));
        true
    }

    // ═══════════════════════════════════════════════════════════════════════
    // ADMIN NAVIGATION (requires async refresh)
    // ═══════════════════════════════════════════════════════════════════════

    /// Prepare admin navigation - returns state that needs async refresh
    /// 
    /// # Usage
    /// ```rust
    /// if let NavigationResult::NeedsAdminRefresh(mut admin_state) = router.prepare_admin_navigation() {
    ///     if let Err(e) = admin::loader::refresh_admin_state(grpc, app_state, &mut admin_state).await {
    ///         // handle error
    ///     }
    ///     router.complete_admin_navigation(admin_state);
    /// }
    /// ```
    pub fn prepare_admin_navigation(&self) -> NavigationResult {
        let admin_state = if let Page::Admin(current) = &self.current {
            current.clone()
        } else {
            AdminState::default()
        };
        NavigationResult::NeedsAdminRefresh(admin_state)
    }

    /// Complete admin navigation after async refresh
    pub fn complete_admin_navigation(&mut self, admin_state: AdminState) {
        self.navigate(Page::Admin(admin_state));
    }

    // ═══════════════════════════════════════════════════════════════════════
    // HELPER METHODS
    // ═══════════════════════════════════════════════════════════════════════

    /// Check if currently on a specific page type
    pub fn is_on_intro(&self) -> bool {
        matches!(self.current, Page::Intro(_))
    }

    pub fn is_on_login(&self) -> bool {
        matches!(self.current, Page::Login(_))
    }

    pub fn is_on_register(&self) -> bool {
        matches!(self.current, Page::Register(_))
    }

    pub fn is_on_admin(&self) -> bool {
        matches!(self.current, Page::Admin(_))
    }

    pub fn is_on_form(&self) -> bool {
        matches!(self.current, Page::Form(_))
    }

    /// Get current form path if on a form page
    pub fn current_form_path(&self) -> Option<&str> {
        match &self.current {
            Page::Form(path) => Some(path),
            _ => None,
        }
    }
}
