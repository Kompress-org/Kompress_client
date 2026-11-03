#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppView {
    Welcome,
    Connections,
    Intro,
    Auth,
    Login,
    Register,
    ChangePassword,
    SshLogin,
    SshKeys,
    Security,
    VerifyLogin,
    ResetPassword,
    Admin,
    NonAdmin,
    Keybindings,
    Print {
        context: Option<PrintContext>,
    },
    PrintPreview {
        data: PrintPreviewData,
    },
    AddValidation {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    },
    AddValidationSet {
        profile_name: String,
    },
    AddValidationRule {
        profile_name: String,
        set_local: bool,
        return_to_set: bool,
    },
    AddValidationRulePicker {
        profile_name: String,
    },
    AddTable {
        profile_name: String,
    },
    AddLogic {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    },
    Import {
        profile_name: String,
        table_name: String,
    },
    Export {
        profile_name: String,
        table_name: String,
    },
    Form(String),
    PostingTemplates { profile_name: String },
    PostingTemplate { profile_name: String, template_id: i64 },
    RateChoice { form_path: String },
    Accounting {
        profile_name: String,
    },
    FormBuffer {
        path: String,
        key: usize,
    },
    Preview {
        target: PreviewTarget,
    },
    Scratch,
}

impl AppView {
    pub fn form_path(&self) -> Option<&str> {
        match self {
            AppView::Form(path) | AppView::FormBuffer { path, .. } => Some(path),
            _ => None,
        }
    }

    pub fn print_preview_document_run_id(&self) -> Option<i64> {
        match self {
            AppView::PrintPreview { data } if data.document_run_id != 0 => {
                Some(data.document_run_id)
            }
            _ => None,
        }
    }

    pub fn is_form(&self) -> bool {
        self.form_path().is_some()
    }

    pub fn is_preview(&self) -> bool {
        matches!(self, AppView::Preview { .. })
    }

    /// Returns the display name for the view.
    /// For Form, pass the current table name to get dynamic naming.
    pub fn display_name(&self) -> &str {
        match self {
            AppView::Welcome => "Welcome",
            AppView::Connections => "Connections",
            AppView::Intro => "Intro",
            AppView::Auth => "Auth",
            AppView::Login => "Login",
            AppView::Register => "Register",
            AppView::ChangePassword => "Change Password",
            AppView::SshLogin => "SSH Sign-in",
            AppView::SshKeys => "SSH Keys",
            AppView::Security => "Account Security",
            AppView::VerifyLogin => "Verify Sign-in",
            AppView::ResetPassword => "Reset Password",
            AppView::Admin => "Admin_Panel",
            AppView::NonAdmin => "NonAdmin_Panel",
            AppView::Keybindings => "Keybindings",
            AppView::Print { .. } => "Print",
            AppView::PrintPreview { .. } => "Documents",
            AppView::AddValidation { .. } => "Add_Validation",
            AppView::AddValidationSet { .. } => "Add_Rules",
            AppView::AddValidationRule { .. } => "Add_Rule",
            AppView::AddValidationRulePicker { .. } => "Add_Rule",
            AppView::AddTable { .. } => "Add_Table",
            AppView::AddLogic { .. } => "Add_Logic",
            AppView::Import { .. } => "Import",
            AppView::Export { .. } => "Export",
            AppView::Form(_) | AppView::FormBuffer { .. } => "Form",
            AppView::Preview { .. } => "Preview",
            AppView::PostingTemplates { .. } => "Posting templates",
            AppView::PostingTemplate { .. } => "Post from template",
            AppView::RateChoice { .. } => "Exchange rate",
            AppView::Accounting { .. } => "Accounting",
            AppView::Scratch => "*scratch*",
        }
    }

    /// Returns the display name with dynamic context (for Form buffers)
    pub fn display_name_with_context(&self, current_table_name: Option<&str>) -> String {
        match self {
            AppView::PostingTemplates { profile_name } => format!("{profile_name} / {}", crate::tr!("intro-btn-posting-templates")),
            AppView::PostingTemplate { profile_name, template_id } => format!("{profile_name} / {} #{template_id}", crate::tr!("intro-btn-posting-templates")),
            AppView::RateChoice { form_path } => format!("Exchange rate: {form_path}"),
            AppView::Accounting { profile_name } => format!("{profile_name} / periods"),
            AppView::Form(path) | AppView::FormBuffer { path, .. } => {
                // Derive table name from "profile/table" path
                let table = path.split('/').nth(1).unwrap_or("");
                if !table.is_empty() {
                    table.to_string()
                } else {
                    current_table_name.unwrap_or("Data Form").to_string()
                }
            }
            AppView::Preview { target } => crate::pages::preview::provider(&target.kind)
                .map(|provider| provider.pending_title(target))
                .unwrap_or_else(|| format!("{} preview", target.kind)),
            _ => self.display_name().to_string(),
        }
    }
}
