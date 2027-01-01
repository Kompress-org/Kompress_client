// src/executor/action.rs
use crate::buffer::AppView;
use crate::pages::add_logic::data::AddLogicState;
use crate::pages::add_table::data::AddTableState;
use crate::pages::add_validation::data::AddValidationState;
use crate::pages::add_validation_rule::data::AddValidationRuleState;
use crate::pages::add_validation_set::data::{AddValidationSetDeleteTarget, AddValidationSetState};
use crate::ui::handlers::context::DialogPurpose;

#[derive(Debug, Clone)]
pub enum AppAction {
    Ui(tui_pages::TuiEffect<crate::modes::handlers::event::ClientTuiApplication>),
    Accounting(crate::pages::accounting::AccountingAction),
    PostingTemplate(crate::pages::posting_templates::state::Key, crate::pages::posting_templates::state::Action),
    PostingTemplateApply(crate::pages::posting_templates::state::Key, common::proto::kompress::posting_templates::ApplyPostingTemplateRequest),
    AccountingMutation(crate::pages::accounting::state::Mutation),
    // LOGIN
    /// Request to perform a login over gRPC
    SshAuth(crate::ssh_auth::state::Operation),
    Security(crate::security::Operation),
    TriggerLogin {
        username: String,
        password: String,
        remember: bool,
    },
    LoginSecondary,
    Logout,
    /// Request to perform a registration over gRPC
    TriggerRegister {
        username: String,
        email: String,
        password: String,
        password_confirmation: String,
        timezone: String,
        phone_country: String,
    },
    /// Request to change the authenticated user's password over gRPC
    TriggerChangePassword {
        current_password: String,
        new_password: String,
        new_password_confirmation: String,
    },
    TriggerResetUserPassword {
        username: String,
        new_password: String,
        new_password_confirmation: String,
    },
    /// Request to show a global dialog box
    ShowDialog {
        title: String,
        message: String,
        buttons: Vec<String>,
        purpose: DialogPurpose,
    },
    /// Request to hide the current dialog
    HideDialog,
    /// Request to close the application immediately
    ForceQuit,

    // FORM
    /// Trigger the save logic for a specific form path
    FormSave {
        path: String,
    },
    FormSaveAndChangePosition {
        path: String,
        delta: i32,
    },
    /// Trigger the revert logic for a specific form path
    FormRevert {
        path: String,
    },
    FormRevertAndChangePosition {
        path: String,
        delta: i32,
    },
    /// Request to change the form record position
    FormChangePosition {
        path: String,
        delta: i32,
    },
    /// Request to fetch data for the current position from gRPC
    FormFetchData {
        path: String,
    },
    /// Open the table the form's current reference field points at, on the
    /// referenced row when the field holds one.
    FormGoToDefinition {
        path: String,
    },
    ConfirmDeleteFormRow {
        path: String,
        record_id: i64,
    },
    TriggerDeleteFormRow {
        path: String,
        record_id: i64,
    },
    ConfirmCreateRecordVersion {
        path: String,
        request: common::proto::kompress::tables_data::CreateRecordVersionRequest,
    },
    CreateRecordVersion {
        path: String,
        request: common::proto::kompress::tables_data::CreateRecordVersionRequest,
    },
    SetSelectedProfile {
        profile_name: Option<String>,
    },
    ContinueSelectedProfile,
    OpenAdminPicker,
    OpenAddTable {
        profile_name: String,
    },
    OpenAddValidation {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    },
    OpenAddValidationSet {
        profile_name: String,
    },
    OpenAddValidationRule {
        profile_name: String,
        set_local: bool,
        return_to_set: bool,
    },
    OpenAddValidationRuleForSet {
        draft: AddValidationSetState,
    },
    OpenAddLogic {
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    },
    OpenImport {
        profile_name: String,
        table_name: String,
    },
    OpenExport {
        profile_name: String,
        table_name: String,
    },
    PreviewCsvImport,
    ExportCsvImportHead,
    RunCsvImport,
    RunCsvExport,
    RunPrintJsonExport,
    OpenDocumentArchive,
    OpenPostingTemplates,
    OpenPreview {
        kind: String,
    },
    TriggerSaveTable {
        draft: AddTableState,
    },
    TriggerSaveLogic {
        draft: AddLogicState,
    },
    TriggerSaveValidation {
        draft: AddValidationState,
    },
    TriggerSaveValidationRule {
        draft: AddValidationRuleState,
    },
    TriggerSaveValidationSet {
        draft: AddValidationSetState,
    },
    TriggerDeleteValidationSetLibraryItems {
        targets: Vec<AddValidationSetDeleteTarget>,
    },
    ConfirmDeleteValidationSetLibraryItems {
        targets: Vec<AddValidationSetDeleteTarget>,
    },
    ToggleAddValidationLibrarySearch,
    SelectAddValidationLibrarySearchResult,
    ToggleAddValidationSetLibrarySearch,
    SelectAddValidationSetLibrarySearchResult,
    ReturnInlineValidationRuleToSet {
        draft: AddValidationRuleState,
    },

    Navigate(AppView),
    ReplaceCurrentBuffer(AppView),
    CloseCurrentBuffer,
    DiscardAndCloseCurrentFormRow,
    NextBuffer,
    PreviousBuffer,
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    FocusNextPane,
    FocusPrevPane,
}
