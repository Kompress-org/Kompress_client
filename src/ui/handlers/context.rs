// src/ui/handlers/context.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPurpose {
    LoginSuccess,
    LoginFailed,
    LogoutSuccess,
    RegisterSuccess,
    RegisterFailed,
    ConfirmDeleteColumns,
    SaveTableSuccess,
    SaveLogicSuccess,
    SaveValidationSuccess,
    SaveFormFailed,
    ExportFailed,
    ExportSuccess,
    AdminAddTableNeedsProfile,
    DiscardValidationRuleDraft,
    DiscardValidationSetDraft,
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
                | Self::SaveFormFailed
                | Self::ExportFailed
        )
    }

    /// Whether this purpose represents a success state.
    pub fn is_success(&self) -> bool {
        matches!(
            self,
            Self::LoginSuccess
                | Self::LogoutSuccess
                | Self::RegisterSuccess
                | Self::SaveTableSuccess
                | Self::SaveLogicSuccess
                | Self::SaveValidationSuccess
                | Self::ExportSuccess
        )
    }
}
