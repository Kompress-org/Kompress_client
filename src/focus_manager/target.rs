pub type FocusTarget = tui_pages::FocusTarget<Control>;

/// Keybinding modes — the `[keymap.<mode>]` section names in config.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Intro,
    General,
    Nor,
    Ins,
    Sel,
    Palette,
    Picker,
    Command,
    Common,
    Global,
}

/// Button and overlay controls registered with tui-pages focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    Button(PageButton),
    CommandBar,
    SearchPalette,
    FindFilePalette,
    Sidebar,
    Picker,
}

impl KeyMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            KeyMode::Intro => "intro",
            KeyMode::General => "general",
            KeyMode::Nor => "nor",
            KeyMode::Ins => "ins",
            KeyMode::Sel => "sel",
            KeyMode::Palette => "palette",
            KeyMode::Picker => "picker",
            KeyMode::Command => "command",
            KeyMode::Common => "common",
            KeyMode::Global => "global",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeHint {
    /// Canvas - resolves INS/NOR from app_state, then suffix
    Canvas(&'static [KeyMode]),
    /// Explicit full stack
    Stack(&'static [KeyMode]),
}


pub fn mode_hint(target: &FocusTarget) -> ModeHint {
    use KeyMode::*;
    match target {
        FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_) => {
            ModeHint::Canvas(&[Common, Global])
        }
        FocusTarget::Overlay(Control::CommandBar) => ModeHint::Stack(&[Command]),
        FocusTarget::Overlay(Control::FindFilePalette) => ModeHint::Stack(&[Palette, Command]),
        FocusTarget::Overlay(Control::Picker) => ModeHint::Stack(&[Picker]),
        _ => ModeHint::Stack(&[General, Global]),
    }
}


macro_rules! page_buttons {
    ($($variant:ident($button:ty)),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum PageButton { $($variant($button)),* }

        $(impl From<$button> for PageButton {
            fn from(button: $button) -> Self { Self::$variant(button) }
        }

        impl From<$button> for Control {
            fn from(button: $button) -> Self { Self::Button(button.into()) }
        })*
    };
}

page_buttons! {
    Security(crate::security::SecurityButton),
    Welcome(crate::connection_management::welcome::WelcomeButton),
    Connections(crate::connection_management::picker::Control),
    Export(crate::pages::import_export::export::state::ExportButton),
    Import(crate::pages::import_export::import::state::ImportButton),
    AddValidationSet(crate::pages::add_validation_set::state::AddValidationSetButton),
    Intro(crate::pages::intro::state::IntroButton),
    AddLogic(crate::pages::add_logic::state::AddLogicButton),
    AddTable(crate::pages::add_table::state::AddTableButton),
    Auth(crate::pages::auth::state::AuthButton),
    Login(crate::pages::login::state::LoginButton),
    Print(crate::pages::print::state::PrintButton),
    PrintPreview(crate::pages::print::state::PrintPreviewButton),
    AddValidationRulePicker(crate::pages::add_validation_rule_picker::state::AddValidationRulePickerButton),
    AddValidation(crate::pages::add_validation::state::AddValidationButton),
    AddValidationRule(crate::pages::add_validation_rule::state::AddValidationRuleButton),
    Register(crate::pages::register::state::RegisterButton),
    NonAdmin(crate::pages::admin::main::state::NonAdminButton),
    Admin(crate::pages::admin::admin::state::AdminButton),
    ChangePassword(crate::pages::change_password::state::ChangePasswordButton),
    Ssh(crate::ssh_auth::state::SshButton),
}
