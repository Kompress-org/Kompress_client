// src/pages/routing/router.rs
use crate::buffer::{AppView, PrintContext, PrintPreviewData};
use crate::components::{PaneLayoutOwner, PaneLayoutStore};
use crate::pages::add_logic::state::AddLogicPageState;
use crate::pages::add_table::state::AddTablePageState;
use crate::pages::add_validation::state::AddValidationPageState;
use crate::pages::add_validation_rule::state::AddValidationRulePageState;
use crate::pages::add_validation_rule_picker::state::AddValidationRulePickerPageState;
use crate::pages::add_validation_set::state::AddValidationSetPageState;
use crate::pages::admin::AdminState;
use crate::pages::admin::main::NonAdminState;
use crate::pages::auth::AuthPageState;
use crate::pages::change_password::ChangePasswordFormState;
use crate::pages::import_export::{ExportPageState, ImportPageState};
use crate::pages::intro::IntroState;
use crate::pages::login::LoginFormState;
use crate::pages::print::{PrintPreviewState, PrintState};
use crate::pages::register::RegisterFormState;

#[derive(Debug)]
pub enum Page {
    Intro(IntroState),
    Auth(AuthPageState),
    Login(LoginFormState),
    Register(RegisterFormState),
    ChangePassword(ChangePasswordFormState),
    Admin(AdminState),
    NonAdmin(NonAdminState),
    Print(PrintState),
    PrintPreview(PrintPreviewState),
    AddValidation(AddValidationPageState),
    AddValidationSet(AddValidationSetPageState),
    AddValidationRule(AddValidationRulePageState),
    AddValidationRulePicker(AddValidationRulePickerPageState),
    AddLogic(AddLogicPageState),
    AddTable(AddTablePageState),
    Import(ImportPageState),
    Export(ExportPageState),
    Form(String),
    // TODO(preview-generalization): Replace the ledger-specific read-only page with a generic
    // preview page identity carrying a preview kind and resource key. Rendering and loading should
    // be dispatched through registered preview-kind handlers so documents, images, and other
    // physical records can use the same normal-buffer navigation and read-only input behavior.
    Ledger {
        profile_name: String,
        journal_id: i64,
    },
}

impl PaneLayoutOwner for Page {
    fn pane_layout_owner(&self) -> Option<&'static str> {
        match self {
            Self::Admin(_) => Some("admin"),
            Self::NonAdmin(_) => Some("non-admin"),
            Self::Print(_) => Some("print"),
            Self::PrintPreview(_) => Some("print-preview"),
            Self::AddValidation(_) => Some("add-validation"),
            Self::AddValidationSet(_) => Some("add-validation-set"),
            Self::AddValidationRule(_) => Some("add-validation-rule"),
            Self::AddValidationRulePicker(_) => Some("add-validation-rule-picker"),
            Self::AddTable(_) => Some("add-table"),
            _ => None,
        }
    }
}

pub struct Router {
    pub current: Page,
    pub pane_layouts: PaneLayoutStore,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: Page::Intro(IntroState::default()),
            pane_layouts: PaneLayoutStore::default(),
        }
    }

    pub fn page_and_pane_layouts_mut(&mut self) -> (&mut Page, &mut PaneLayoutStore) {
        (&mut self.current, &mut self.pane_layouts)
    }

    fn set_current(&mut self, page: Page) {
        self.current = page;
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // NAVIGATION METHODS - Called by NavigationCoordinator
    // ═══════════════════════════════════════════════════════════════════════════

    /// Navigate to Intro page
    pub fn go_to_intro(&mut self) {
        // Only recreate if not already on intro
        if !matches!(self.current, Page::Intro(_)) {
            self.set_current(Page::Intro(IntroState::default()));
        }
    }

    pub fn go_to_auth(&mut self) {
        if !matches!(self.current, Page::Auth(_)) {
            self.set_current(Page::Auth(AuthPageState));
        }
    }

    /// Navigate to Login page
    pub fn go_to_login(&mut self) {
        if !matches!(self.current, Page::Login(_)) {
            self.set_current(Page::Login(LoginFormState::new()));
        }
    }

    /// Navigate to Register page
    pub fn go_to_register(&mut self) {
        if !matches!(self.current, Page::Register(_)) {
            self.set_current(Page::Register(RegisterFormState::new()));
        }
    }

    /// Navigate to the Change Password page
    pub fn go_to_change_password(&mut self) {
        if !matches!(self.current, Page::ChangePassword(_)) {
            self.set_current(Page::ChangePassword(ChangePasswordFormState::new()));
        }
    }

    pub fn go_to_reset_password(&mut self) {
        if !matches!(
            &self.current,
            Page::ChangePassword(state)
                if state.operation()
                    == crate::pages::change_password::PasswordOperation::ResetUser
        ) {
            self.set_current(Page::ChangePassword(ChangePasswordFormState::new_reset()));
        }
    }

    /// Navigate to Admin page
    pub fn go_to_admin(&mut self) {
        if !matches!(self.current, Page::Admin(_)) {
            self.set_current(Page::Admin(AdminState::default()));
        }
    }

    /// Navigate to NonAdmin page (for non-admin users)
    pub fn go_to_non_admin(&mut self) {
        if !matches!(self.current, Page::NonAdmin(_)) {
            self.set_current(Page::NonAdmin(NonAdminState::default()));
        }
    }

    pub fn go_to_ledger(&mut self, profile_name: String, journal_id: i64) {
        if !matches!(
            &self.current,
            Page::Ledger {
                profile_name: current_profile,
                journal_id: current_journal,
            } if current_profile == &profile_name && *current_journal == journal_id
        ) {
            self.set_current(Page::Ledger {
                profile_name,
                journal_id,
            });
        }
    }

    pub fn go_to_print(&mut self, context: Option<PrintContext>) {
        if !matches!(&self.current, Page::Print(page) if page.context == context) {
            self.set_current(Page::Print(PrintState::new(context)));
        }
    }

    pub fn go_to_print_preview(&mut self, data: PrintPreviewData) {
        self.set_current(Page::PrintPreview(PrintPreviewState::new(data)));
    }

    /// Navigate to AddTable page
    pub fn go_to_add_table(&mut self, profile_name: String) {
        self.set_current(Page::AddTable(AddTablePageState::new(profile_name)));
    }

    /// Navigate to AddValidation page
    pub fn go_to_add_validation(
        &mut self,
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) {
        self.set_current(Page::AddValidation(AddValidationPageState::new(
            profile_name,
            table_id,
            table_name,
            target_column,
        )));
    }

    pub fn go_to_add_validation_set(&mut self, profile_name: String) {
        self.set_current(Page::AddValidationSet(AddValidationSetPageState::new(
            profile_name,
        )));
    }

    pub fn go_to_add_validation_rule(
        &mut self,
        profile_name: String,
        set_local: bool,
        return_to_set: bool,
    ) {
        self.set_current(Page::AddValidationRule(AddValidationRulePageState::new(
            profile_name,
            set_local,
            return_to_set,
        )));
    }

    pub fn go_to_add_validation_rule_picker(&mut self, profile_name: String) {
        self.go_to_add_validation_rule(profile_name, false, false);
    }

    /// Navigate to AddLogic page
    pub fn go_to_add_logic(
        &mut self,
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) {
        self.set_current(Page::AddLogic(AddLogicPageState::new(
            profile_name,
            table_id,
            table_name,
            target_column,
        )));
    }

    pub fn go_to_import(&mut self, profile_name: String, table_name: String) {
        self.set_current(Page::Import(ImportPageState::new(profile_name, table_name)));
    }

    pub fn go_to_export(&mut self, profile_name: String, table_name: String) {
        self.set_current(Page::Export(ExportPageState::new(profile_name, table_name)));
    }

    /// Navigate to a Form page by path
    pub fn go_to_form(&mut self, path: &str) {
        // Check if already on this exact form
        if let Page::Form(current_path) = &self.current {
            if current_path == path {
                return;
            }
        }
        self.set_current(Page::Form(path.to_string()));
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // QUERY METHODS
    // ═══════════════════════════════════════════════════════════════════════════

    /// Get the current page as AppView (for buffer sync)
    pub fn current_as_view(&self) -> AppView {
        match &self.current {
            Page::Intro(_) => AppView::Intro,
            Page::Auth(_) => AppView::Auth,
            Page::Login(_) => AppView::Login,
            Page::Register(_) => AppView::Register,
            Page::ChangePassword(state) => state.app_view(),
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
            Page::Ledger {
                profile_name,
                journal_id,
            } => AppView::Ledger {
                profile_name: profile_name.clone(),
                journal_id: *journal_id,
            },
        }
    }

    /// Check if current page matches a view
    pub fn is_on(&self, view: &AppView) -> bool {
        self.current_as_view() == *view
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}
