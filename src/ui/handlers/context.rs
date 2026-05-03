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
    AdminAddTableNeedsProfile,
    // TODO in the future:
    // ConfirmQuit,
}
