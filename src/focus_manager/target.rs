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

            FocusTarget::Overlay(crate::focus_manager::Control::CommandBar) => ModeHint::Stack(&[Command]),
            FocusTarget::Overlay(crate::focus_manager::Control::FindFilePalette) => ModeHint::Stack(&[Palette, Command]),

            FocusTarget::Button(crate::focus_manager::Control::Button(_)) => ModeHint::Stack(&[General, Global]),
            FocusTarget::Section(_) => ModeHint::Stack(&[General, Global]),
            FocusTarget::SectionItem { .. } => ModeHint::Stack(&[General, Global]),
            FocusTarget::ModalItem(_) => ModeHint::Stack(&[General, Global]),
            FocusTarget::Overlay(crate::focus_manager::Control::Picker) => ModeHint::Stack(&[Picker]),
            FocusTarget::Overlay(crate::focus_manager::Control::SearchPalette) => ModeHint::Stack(&[General, Global]),
            _ => ModeHint::Stack(&[General, Global]),
        }
    }


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageButton {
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

impl From<crate::security::SecurityButton> for PageButton {
    fn from(button: crate::security::SecurityButton) -> Self { Self::Security(button) }
}

impl From<crate::security::SecurityButton> for Control {
    fn from(button: crate::security::SecurityButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::connection_management::welcome::WelcomeButton> for PageButton {
    fn from(button: crate::connection_management::welcome::WelcomeButton) -> Self { Self::Welcome(button) }
}

impl From<crate::connection_management::welcome::WelcomeButton> for Control {
    fn from(button: crate::connection_management::welcome::WelcomeButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::connection_management::picker::Control> for PageButton {
    fn from(button: crate::connection_management::picker::Control) -> Self { Self::Connections(button) }
}

impl From<crate::connection_management::picker::Control> for Control {
    fn from(button: crate::connection_management::picker::Control) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::import_export::export::state::ExportButton> for PageButton {
    fn from(button: crate::pages::import_export::export::state::ExportButton) -> Self { Self::Export(button) }
}

impl From<crate::pages::import_export::export::state::ExportButton> for Control {
    fn from(button: crate::pages::import_export::export::state::ExportButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::import_export::import::state::ImportButton> for PageButton {
    fn from(button: crate::pages::import_export::import::state::ImportButton) -> Self { Self::Import(button) }
}

impl From<crate::pages::import_export::import::state::ImportButton> for Control {
    fn from(button: crate::pages::import_export::import::state::ImportButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::add_validation_set::state::AddValidationSetButton> for PageButton {
    fn from(button: crate::pages::add_validation_set::state::AddValidationSetButton) -> Self { Self::AddValidationSet(button) }
}

impl From<crate::pages::add_validation_set::state::AddValidationSetButton> for Control {
    fn from(button: crate::pages::add_validation_set::state::AddValidationSetButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::intro::state::IntroButton> for PageButton {
    fn from(button: crate::pages::intro::state::IntroButton) -> Self { Self::Intro(button) }
}

impl From<crate::pages::intro::state::IntroButton> for Control {
    fn from(button: crate::pages::intro::state::IntroButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::add_logic::state::AddLogicButton> for PageButton {
    fn from(button: crate::pages::add_logic::state::AddLogicButton) -> Self { Self::AddLogic(button) }
}

impl From<crate::pages::add_logic::state::AddLogicButton> for Control {
    fn from(button: crate::pages::add_logic::state::AddLogicButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::add_table::state::AddTableButton> for PageButton {
    fn from(button: crate::pages::add_table::state::AddTableButton) -> Self { Self::AddTable(button) }
}

impl From<crate::pages::add_table::state::AddTableButton> for Control {
    fn from(button: crate::pages::add_table::state::AddTableButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::auth::state::AuthButton> for PageButton {
    fn from(button: crate::pages::auth::state::AuthButton) -> Self { Self::Auth(button) }
}

impl From<crate::pages::auth::state::AuthButton> for Control {
    fn from(button: crate::pages::auth::state::AuthButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::login::state::LoginButton> for PageButton {
    fn from(button: crate::pages::login::state::LoginButton) -> Self { Self::Login(button) }
}

impl From<crate::pages::login::state::LoginButton> for Control {
    fn from(button: crate::pages::login::state::LoginButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::print::state::PrintButton> for PageButton {
    fn from(button: crate::pages::print::state::PrintButton) -> Self { Self::Print(button) }
}

impl From<crate::pages::print::state::PrintButton> for Control {
    fn from(button: crate::pages::print::state::PrintButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::print::state::PrintPreviewButton> for PageButton {
    fn from(button: crate::pages::print::state::PrintPreviewButton) -> Self { Self::PrintPreview(button) }
}

impl From<crate::pages::print::state::PrintPreviewButton> for Control {
    fn from(button: crate::pages::print::state::PrintPreviewButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::add_validation_rule_picker::state::AddValidationRulePickerButton> for PageButton {
    fn from(button: crate::pages::add_validation_rule_picker::state::AddValidationRulePickerButton) -> Self { Self::AddValidationRulePicker(button) }
}

impl From<crate::pages::add_validation_rule_picker::state::AddValidationRulePickerButton> for Control {
    fn from(button: crate::pages::add_validation_rule_picker::state::AddValidationRulePickerButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::add_validation::state::AddValidationButton> for PageButton {
    fn from(button: crate::pages::add_validation::state::AddValidationButton) -> Self { Self::AddValidation(button) }
}

impl From<crate::pages::add_validation::state::AddValidationButton> for Control {
    fn from(button: crate::pages::add_validation::state::AddValidationButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::add_validation_rule::state::AddValidationRuleButton> for PageButton {
    fn from(button: crate::pages::add_validation_rule::state::AddValidationRuleButton) -> Self { Self::AddValidationRule(button) }
}

impl From<crate::pages::add_validation_rule::state::AddValidationRuleButton> for Control {
    fn from(button: crate::pages::add_validation_rule::state::AddValidationRuleButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::register::state::RegisterButton> for PageButton {
    fn from(button: crate::pages::register::state::RegisterButton) -> Self { Self::Register(button) }
}

impl From<crate::pages::register::state::RegisterButton> for Control {
    fn from(button: crate::pages::register::state::RegisterButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::admin::main::state::NonAdminButton> for PageButton {
    fn from(button: crate::pages::admin::main::state::NonAdminButton) -> Self { Self::NonAdmin(button) }
}

impl From<crate::pages::admin::main::state::NonAdminButton> for Control {
    fn from(button: crate::pages::admin::main::state::NonAdminButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::admin::admin::state::AdminButton> for PageButton {
    fn from(button: crate::pages::admin::admin::state::AdminButton) -> Self { Self::Admin(button) }
}

impl From<crate::pages::admin::admin::state::AdminButton> for Control {
    fn from(button: crate::pages::admin::admin::state::AdminButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::pages::change_password::state::ChangePasswordButton> for PageButton {
    fn from(button: crate::pages::change_password::state::ChangePasswordButton) -> Self { Self::ChangePassword(button) }
}

impl From<crate::pages::change_password::state::ChangePasswordButton> for Control {
    fn from(button: crate::pages::change_password::state::ChangePasswordButton) -> Self { Self::Button(button.into()) }
}

impl From<crate::ssh_auth::state::SshButton> for PageButton {
    fn from(button: crate::ssh_auth::state::SshButton) -> Self { Self::Ssh(button) }
}

impl From<crate::ssh_auth::state::SshButton> for Control {
    fn from(button: crate::ssh_auth::state::SshButton) -> Self { Self::Button(button.into()) }
}
