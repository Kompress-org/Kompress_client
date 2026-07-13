// src/pages/routing/router.rs
use std::collections::HashMap;

use crate::buffer::{AppView, PrintContext, PrintPreviewData};
use crate::components::PaneGroupState;
use crate::pages::add_logic::state::AddLogicPageState;
use crate::pages::add_table::state::AddTablePageState;
use crate::pages::add_validation::state::AddValidationPageState;
use crate::pages::add_validation_rule::state::AddValidationRulePageState;
use crate::pages::add_validation_rule_picker::state::AddValidationRulePickerPageState;
use crate::pages::add_validation_set::state::AddValidationSetPageState;
use crate::pages::admin::AdminState;
use crate::pages::admin::main::NonAdminState;
use crate::pages::import_export::{ExportPageState, ImportPageState};
use crate::pages::intro::IntroState;
use crate::pages::login::LoginFormState;
use crate::pages::print::{PrintPreviewState, PrintState};
use crate::pages::register::RegisterFormState;

#[derive(Debug)]
pub enum Page {
    Intro(IntroState),
    Login(LoginFormState),
    Register(RegisterFormState),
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
}

impl Page {
    fn pane_layout(&self) -> Option<(&'static str, &PaneGroupState)> {
        match self {
            Self::Admin(page) => Some(("admin", &page.pane_layout)),
            Self::NonAdmin(page) => Some(("non-admin", &page.pane_layout)),
            Self::Print(page) => Some(("print", &page.pane_layout)),
            Self::PrintPreview(page) => Some(("print-preview", &page.pane_layout)),
            Self::AddValidation(page) => Some(("add-validation", &page.pane_layout)),
            Self::AddValidationSet(page) => Some(("add-validation-set", &page.pane_layout)),
            Self::AddValidationRule(page) => Some(("add-validation-rule", &page.pane_layout)),
            Self::AddValidationRulePicker(page) => {
                Some(("add-validation-rule-picker", &page.pane_layout))
            }
            Self::AddTable(page) => Some(("add-table", &page.pane_layout)),
            _ => None,
        }
    }

    fn pane_layout_mut(&mut self) -> Option<(&'static str, &mut PaneGroupState)> {
        match self {
            Self::Admin(page) => Some(("admin", &mut page.pane_layout)),
            Self::NonAdmin(page) => Some(("non-admin", &mut page.pane_layout)),
            Self::Print(page) => Some(("print", &mut page.pane_layout)),
            Self::PrintPreview(page) => Some(("print-preview", &mut page.pane_layout)),
            Self::AddValidation(page) => Some(("add-validation", &mut page.pane_layout)),
            Self::AddValidationSet(page) => {
                Some(("add-validation-set", &mut page.pane_layout))
            }
            Self::AddValidationRule(page) => {
                Some(("add-validation-rule", &mut page.pane_layout))
            }
            Self::AddValidationRulePicker(page) => {
                Some(("add-validation-rule-picker", &mut page.pane_layout))
            }
            Self::AddTable(page) => Some(("add-table", &mut page.pane_layout)),
            _ => None,
        }
    }
}

pub struct Router {
    pub current: Page,
    pane_layouts: HashMap<&'static str, PaneGroupState>,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: Page::Intro(IntroState::default()),
            pane_layouts: HashMap::new(),
        }
    }

    fn set_current(&mut self, mut page: Page) {
        if let Some((key, layout)) = self.current.pane_layout() {
            self.pane_layouts.insert(key, layout.clone());
        }
        if let Some((key, layout)) = page.pane_layout_mut() {
            if let Some(saved) = self.pane_layouts.get(key) {
                *layout = saved.clone();
            }
        }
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
        self.set_current(Page::AddValidationSet(AddValidationSetPageState::new(profile_name)));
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
            Page::Login(_) => AppView::Login,
            Page::Register(_) => AppView::Register,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pane_layout_is_restored_after_navigation() {
        let mut router = Router::new();
        router.go_to_admin();
        let Page::Admin(page) = &mut router.current else {
            panic!("admin page was not opened");
        };
        page.pane_layout.set_weight("profiles", 73);

        router.go_to_intro();
        router.go_to_admin();

        let Page::Admin(page) = &router.current else {
            panic!("admin page was not restored");
        };
        assert_eq!(page.pane_layout.weight("profiles"), Some(73));
    }
}
