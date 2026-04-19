// src/pages/routing/router.rs
use crate::buffer::AppView;
use crate::pages::admin::AdminState;
use crate::pages::admin::main::NonAdminState;
use crate::pages::admin_panel::add_logic::state::AddLogicFormState;
use crate::pages::admin_panel::add_logic::state::AddLogicState;
use crate::pages::admin_panel::add_table::state::AddTableFormState;
use crate::pages::admin_panel::add_table::state::AddTableState;
use crate::pages::admin_panel::add_table2::state::AddTable2State;
use crate::pages::forms::FormState;
use crate::pages::intro::IntroState;
use crate::pages::login::LoginFormState;
use crate::pages::register::RegisterFormState;
use crate::pages::register::RegisterState;
use crate::state::pages::auth::AuthState;

#[derive(Debug)]
pub enum Page {
    Intro(IntroState),
    Login(LoginFormState),
    Register(RegisterFormState),
    Admin(AdminState),
    NonAdmin(NonAdminState),
    AddLogic(AddLogicFormState),
    AddTable(AddTableFormState),
    AddTable2(AddTable2State),
    Form(String),
}

pub struct Router {
    pub current: Page,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: Page::Intro(IntroState::default()),
        }
    }

    pub fn navigate(&mut self, page: Page) {
        self.current = page;
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // NAVIGATION METHODS - Called by NavigationCoordinator
    // ═══════════════════════════════════════════════════════════════════════════

    /// Navigate to Intro page
    pub fn go_to_intro(&mut self) {
        // Only recreate if not already on intro
        if !matches!(self.current, Page::Intro(_)) {
            self.current = Page::Intro(IntroState::default());
        }
    }

    /// Navigate to Login page
    pub fn go_to_login(&mut self) {
        if !matches!(self.current, Page::Login(_)) {
            self.current = Page::Login(LoginFormState::new());
        }
    }

    /// Navigate to Register page
    pub fn go_to_register(&mut self) {
        if !matches!(self.current, Page::Register(_)) {
            self.current = Page::Register(RegisterFormState::new());
        }
    }

    /// Navigate to Admin page
    pub fn go_to_admin(&mut self) {
        if !matches!(self.current, Page::Admin(_)) {
            self.current = Page::Admin(AdminState::default());
        }
    }

    /// Navigate to NonAdmin page (for non-admin users)
    pub fn go_to_non_admin(&mut self) {
        if !matches!(self.current, Page::NonAdmin(_)) {
            self.current = Page::NonAdmin(NonAdminState::default());
        }
    }

    /// Navigate to AddTable page
    pub fn go_to_add_table(&mut self) {
        // TODO idk what to do, just migrate it later
        // if !matches!(self.current, Page::AddTable(_)) {
        //     self.current = Page::AddTable(AddTableFormState::new());
        // }
    }

    /// Navigate to AddTable2 page
    pub fn go_to_add_table2(&mut self, profile_name: String) {
        if !matches!(self.current, Page::AddTable2(_)) {
            self.current = Page::AddTable2(AddTable2State::new(profile_name));
        }
    }

    /// Navigate to AddLogic page
    pub fn go_to_add_logic(&mut self) {
        // TODO idk what to do, just migrate it later
        // if !matches!(self.current, Page::AddLogic(_)) {
        //     self.current = Page::AddLogic(AddLogicState::default());
        // }
    }

    /// Navigate to a Form page by path
    pub fn go_to_form(&mut self, path: &str) {
        // Check if already on this exact form
        if let Page::Form(current_path) = &self.current {
            if current_path == path {
                return;
            }
        }
        self.current = Page::Form(path.to_string());
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // QUERY METHODS
    // ═══════════════════════════════════════════════════════════════════════════

    /// Get the current page as AppView (for buffer sync)
    pub fn current_as_view(&self) -> AppView {
        match &self.current {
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

    /// Check if current page matches a view
    pub fn is_on(&self, view: &AppView) -> bool {
        self.current_as_view() == *view
    }
}
