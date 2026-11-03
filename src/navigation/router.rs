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
use crate::pages::preview::PreviewTarget;
use crate::pages::print::{PrintPreviewState, PrintState};
use crate::pages::register::RegisterFormState;

#[derive(Debug)]
pub enum Page {
    Welcome(crate::connection_management::welcome::WelcomePage),
    Connections(crate::connection_management::picker::ConnectionPage),
    Intro(IntroState),
    Auth(AuthPageState),
    Login(LoginFormState),
    Register(RegisterFormState),
    ChangePassword(ChangePasswordFormState),
    SshAuth(crate::ssh_auth::state::SshPage),
    Security(crate::security::SecurityPage),
    Admin(AdminState),
    NonAdmin(NonAdminState),
    Keybindings(crate::pages::keybindings::KeybindingsPageState),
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
    PostingTemplates(String),
    PostingTemplate(crate::pages::posting_templates::state::Key),
    RateChoice(String),
    Accounting(String),
    Preview(PreviewTarget),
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
    /// Where the Keybindings page was left, restored on coming back to it.
    keybindings_page: crate::pages::keybindings::KeybindingsPageState,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: Page::Intro(IntroState::default()),
            pane_layouts: PaneLayoutStore::default(),
            keybindings_page: Default::default(),
        }
    }

    pub fn load(&mut self, view: &AppView) {
        // Only update if different to avoid unnecessary state resets
        let current_view = self.current_as_view();
        if current_view == *view {
            return;
        }

        match view {
            AppView::Welcome => self.set_current(Page::Welcome(Default::default())),
            AppView::Connections => self.go_to_connections(),
            AppView::Intro => self.go_to_intro(),
            AppView::Auth => self.go_to_auth(),
            AppView::Login => self.go_to_login(),
            AppView::Register => self.go_to_register(),
            AppView::ChangePassword => self.go_to_change_password(),
            AppView::SshLogin => self.go_to_ssh_auth(crate::ssh_auth::state::Mode::Login),
            AppView::SshKeys => self.go_to_ssh_auth(crate::ssh_auth::state::Mode::Manage),
            AppView::Security => self.go_to_security(crate::security::Mode::Settings),
            AppView::VerifyLogin => self.go_to_security(crate::security::Mode::Verify),
            AppView::ResetPassword => self.go_to_reset_password(),
            AppView::Admin => self.go_to_admin(),
            AppView::NonAdmin => self.go_to_non_admin(),
            AppView::Keybindings => {
                let page = std::mem::take(&mut self.keybindings_page);
                self.set_current(Page::Keybindings(page));
            }
            AppView::Print { context } => self.go_to_print(context.clone()),
            AppView::PrintPreview { data } => self.go_to_print_preview(data.clone()),
            AppView::AddValidation {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => self.go_to_add_validation(
                profile_name.clone(),
                *table_id,
                table_name.clone(),
                target_column.clone(),
            ),
            AppView::AddValidationSet { profile_name } => {
                self.go_to_add_validation_set(profile_name.clone())
            }
            AppView::AddValidationRule {
                profile_name,
                set_local,
                return_to_set,
            } => self.go_to_add_validation_rule(profile_name.clone(), *set_local, *return_to_set),
            AppView::AddValidationRulePicker { profile_name } => {
                self.go_to_add_validation_rule_picker(profile_name.clone())
            }
            AppView::AddTable { profile_name } => self.go_to_add_table(profile_name.clone()),
            AppView::AddLogic {
                profile_name,
                table_id,
                table_name,
                target_column,
            } => self.go_to_add_logic(
                profile_name.clone(),
                *table_id,
                table_name.clone(),
                target_column.clone(),
            ),
            AppView::Import {
                profile_name,
                table_name,
            } => self.go_to_import(profile_name.clone(), table_name.clone()),
            AppView::Export {
                profile_name,
                table_name,
            } => self.go_to_export(profile_name.clone(), table_name.clone()),
            AppView::Form(path) | AppView::FormBuffer { path, .. } => self.go_to_form(path),
            AppView::Preview { target } => self.go_to_preview(target.clone()),
            AppView::PostingTemplates { profile_name } => self.set_current(Page::PostingTemplates(profile_name.clone())),
            AppView::PostingTemplate { profile_name, template_id } => self.set_current(Page::PostingTemplate((profile_name.clone(), *template_id))),
            AppView::RateChoice { form_path } => self.set_current(Page::RateChoice(form_path.clone())),
            AppView::Accounting { profile_name } => self.go_to_accounting(profile_name),
            AppView::Scratch => {} // Scratch is virtual, no page
        }
    }

    pub fn matches_view(&self, view: &AppView) -> bool {
        if matches!(view, AppView::Scratch) {
            return true;
        }
        let current = self.current_as_view();
        if current.form_path().is_some() || view.form_path().is_some() {
            return current.form_path() == view.form_path();
        }
        std::mem::discriminant(&current) == std::mem::discriminant(view)
            || matches!(
                (&self.current, view),
                (
                    Page::AddValidationRule(_),
                    AppView::AddValidationRulePicker { .. }
                )
            )
    }

    pub fn page_and_pane_layouts_mut(&mut self) -> (&mut Page, &mut PaneLayoutStore) {
        (&mut self.current, &mut self.pane_layouts)
    }

    fn set_current(&mut self, page: Page) {
        if let Page::Keybindings(left) = std::mem::replace(&mut self.current, page) {
            self.keybindings_page = left;
        }
    }

    // ═══════════════════════════════════════════════════════════════════════════
    // NAVIGATION METHODS - Called by NavigationCoordinator
    // ═══════════════════════════════════════════════════════════════════════════

    fn go_to_connections(&mut self) {
        if !matches!(self.current, Page::Connections(_)) {
            self.set_current(Page::Connections(
                crate::connection_management::picker::ConnectionPage::new(),
            ));
        }
    }

    /// Navigate to Intro page
    fn go_to_intro(&mut self) {
        // Only recreate if not already on intro
        if !matches!(self.current, Page::Intro(_)) {
            self.set_current(Page::Intro(IntroState::default()));
        }
    }

    fn go_to_auth(&mut self) {
        if !matches!(self.current, Page::Auth(_)) {
            self.set_current(Page::Auth(AuthPageState));
        }
    }

    /// Navigate to Login page
    fn go_to_login(&mut self) {
        if !matches!(self.current, Page::Login(_)) {
            self.set_current(Page::Login(LoginFormState::new()));
        }
    }

    /// Navigate to Register page
    fn go_to_register(&mut self) {
        if !matches!(self.current, Page::Register(_)) {
            self.set_current(Page::Register(RegisterFormState::new()));
        }
    }

    /// Navigate to the Change Password page
    fn go_to_change_password(&mut self) {
        if !matches!(self.current, Page::ChangePassword(_)) {
            self.set_current(Page::ChangePassword(ChangePasswordFormState::new()));
        }
    }

    fn go_to_security(&mut self, mode: crate::security::Mode) {
        if !matches!(&self.current, Page::Security(page) if page.mode() == mode) {
            self.set_current(Page::Security(crate::security::SecurityPage::new(mode)));
        }
    }
    fn go_to_ssh_auth(&mut self, mode: crate::ssh_auth::state::Mode) {
        if !matches!(&self.current, Page::SshAuth(page) if page.mode() == mode) {
            self.set_current(Page::SshAuth(crate::ssh_auth::state::SshPage::new(mode)));
        }
    }

    fn go_to_reset_password(&mut self) {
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
    fn go_to_admin(&mut self) {
        if !matches!(self.current, Page::Admin(_)) {
            self.set_current(Page::Admin(AdminState::default()));
        }
    }

    /// Navigate to NonAdmin page (for non-admin users)
    fn go_to_non_admin(&mut self) {
        if !matches!(self.current, Page::NonAdmin(_)) {
            self.set_current(Page::NonAdmin(NonAdminState::default()));
        }
    }

    fn go_to_accounting(&mut self, profile: &str) {
        if !matches!(&self.current, Page::Accounting(current) if current == profile) {
            self.set_current(Page::Accounting(profile.to_string()));
        }
    }

    fn go_to_preview(&mut self, target: PreviewTarget) {
        if !matches!(&self.current, Page::Preview(current) if current == &target) {
            self.set_current(Page::Preview(target));
        }
    }

    fn go_to_print(&mut self, context: Option<PrintContext>) {
        if !matches!(&self.current, Page::Print(page) if page.context == context) {
            self.set_current(Page::Print(PrintState::new(context)));
        }
    }

    fn go_to_print_preview(&mut self, data: PrintPreviewData) {
        self.set_current(Page::PrintPreview(PrintPreviewState::new(data)));
    }

    /// Navigate to AddTable page
    fn go_to_add_table(&mut self, profile_name: String) {
        self.set_current(Page::AddTable(AddTablePageState::new(profile_name)));
    }

    /// Navigate to AddValidation page
    fn go_to_add_validation(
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

    fn go_to_add_validation_set(&mut self, profile_name: String) {
        self.set_current(Page::AddValidationSet(AddValidationSetPageState::new(
            profile_name,
        )));
    }

    fn go_to_add_validation_rule(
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

    fn go_to_add_validation_rule_picker(&mut self, profile_name: String) {
        self.go_to_add_validation_rule(profile_name, false, false);
    }

    /// Navigate to AddLogic page
    fn go_to_add_logic(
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

    fn go_to_import(&mut self, profile_name: String, table_name: String) {
        self.set_current(Page::Import(ImportPageState::new(profile_name, table_name)));
    }

    fn go_to_export(&mut self, profile_name: String, table_name: String) {
        self.set_current(Page::Export(ExportPageState::new(profile_name, table_name)));
    }

    /// Navigate to a Form page by path
    fn go_to_form(&mut self, path: &str) {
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
            Page::Connections(_) => AppView::Connections,
            Page::Intro(_) => AppView::Intro,
            Page::Auth(_) => AppView::Auth,
            Page::Welcome(_) => AppView::Welcome,
            Page::Login(_) => AppView::Login,
            Page::Register(_) => AppView::Register,
            Page::ChangePassword(state) => state.app_view(),
            Page::SshAuth(page) => page.app_view(),
            Page::Security(page) => page.app_view(),
            Page::Admin(_) => AppView::Admin,
            Page::NonAdmin(_) => AppView::NonAdmin,
            Page::Keybindings(_) => AppView::Keybindings,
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
            Page::PostingTemplates(profile_name) => AppView::PostingTemplates { profile_name: profile_name.clone() },
            Page::PostingTemplate(key) => AppView::PostingTemplate { profile_name: key.0.clone(), template_id: key.1 },
            Page::RateChoice(path) => AppView::RateChoice { form_path: path.clone() },
            Page::Accounting(profile) => AppView::Accounting {
                profile_name: profile.clone(),
            },
            Page::Preview(target) => AppView::Preview {
                target: target.clone(),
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
