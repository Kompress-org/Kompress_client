// src/ui/handlers/context.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiContext {
    Intro,
    Login,
    Register,
    Admin,
    Dialog,
}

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
    AdminAddTableNeedsProfile,
    // TODO in the future:
    // ConfirmQuit,
}
