// src/ui/handlers/context.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPurpose {
    ConfirmSwitchConnection,
    TrustServerIdentity,
    DiscardConnectionEdits,
    LoginSuccess,
    LoginFailed,
    LogoutSuccess,
    RegisterSuccess,
    RegisterFailed,
    ChangePasswordSuccess,
    ChangePasswordFailed,
    ConfirmDeleteColumns,
    ConfirmDeleteFormRow,
    ConfirmSaveFormRowVersion,
    ConfirmDeleteValidationLibraryItems,
    SaveTableSuccess,
    SaveLogicSuccess,
    SaveValidationSuccess,
    DeleteValidationSuccess,
    SaveFormFailed,
    MissingAccount,
    RowStale,
    ConfirmPostAsNew,
    ConfirmVersionedUpdate,
    ConfirmRateReview,
    ConfirmCalculatedSave,
    ComputedValuesChanged,
    ComputedRefreshFailed,
    ExportFailed,
    ExportSuccess,
    PrintExportSuccess,
    ImportFailed,
    ImportSuccess,
    AdminAddTableNeedsProfile,
    DiscardValidationRuleDraft,
    DiscardValidationSetDraft,
    ConfirmCloseUnsavedBuffer,
    DiscardCarryRules,
    /// Intro's Continue could not reach the form page.
    ContinueFailed,
    ServerRequestFailed,
    PostingTemplateApply,
    DiscardPostingTemplate,
    AccountingMutation,
    DiscardAccountingDraft,
    // TODO in the future:
    // ConfirmQuit,
}

impl DialogPurpose {
    /// Whether this purpose represents a failure/error state.
    pub fn is_error(&self) -> bool {
        matches!(
            self,
            Self::LoginFailed
                | Self::RegisterFailed
                | Self::ChangePasswordFailed
                | Self::SaveFormFailed
                | Self::MissingAccount
                | Self::RowStale
                | Self::ComputedRefreshFailed
                | Self::ExportFailed
                | Self::ImportFailed
                | Self::ContinueFailed
                | Self::ServerRequestFailed
        )
    }

    /// Whether this purpose represents a success state.
    pub fn is_success(&self) -> bool {
        matches!(
            self,
            Self::LoginSuccess
                | Self::LogoutSuccess
                | Self::RegisterSuccess
                | Self::ChangePasswordSuccess
                | Self::SaveTableSuccess
                | Self::SaveLogicSuccess
                | Self::SaveValidationSuccess
                | Self::DeleteValidationSuccess
                | Self::ExportSuccess
                | Self::PrintExportSuccess
                | Self::ImportSuccess
        )
    }
}
