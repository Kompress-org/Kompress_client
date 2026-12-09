//! Builds what the UI guide may know about this TUI. Every match below is exhaustive on
//! purpose: a new page or focus target must not compile until someone decides what the
//! guide sees of it, and page payloads (forms, buffers, credentials) are never read.
use crate::config::binds::config::{Config, Language as ConfigLanguage};
use crate::focus_manager::{ClientFocusManager, Control, FocusManagerExt, FocusTarget};
use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Result, anyhow};
use kompress_app::ui_guide::{GuidePublisher, GuideSession, GuideTask};
use ui_guide::snapshot::{
    ActiveKey, ModeBinding, NavEntry, ScreenSection, TABLE_FORM_PAGE, UiSnapshot, effective_keys,
    mode_kind,
};
use ui_guide::types::{
    AvailabilityActor, ClientKind, FocusKind, ItemAvailability, Language, ModeKind, OverlayKind,
    is_slug,
};

pub(crate) struct KeyRow {
    action: String,
    description: String,
    /// `(mode, key sequence)`, as the user's configuration binds them.
    bindings: Vec<(String, String)>,
}

pub struct TuiGuide {
    publisher: GuidePublisher,
    keys: Vec<KeyRow>,
    language: Language,
    _task: GuideTask,
}

impl TuiGuide {
    /// `None` unless the user turned the guide on, so no socket exists by default.
    pub fn start(config: &Config) -> Result<Option<Self>> {
        if !config.ui_guide.enabled {
            return Ok(None);
        }
        let keys = key_rows(config)?;
        let publisher = GuidePublisher::default();
        let task = kompress_app::ui_guide::start(&config.ui_guide, ClientKind::Tui, publisher.clone());
        Ok(Some(Self {
            publisher,
            keys,
            language: language(config.i18n.language),
            _task: task,
        }))
    }

    pub fn publish(
        &self,
        router: &Router,
        app_state: &AppState,
        focus: &ClientFocusManager,
        grpc_client: &GrpcClient,
    ) {
        let target = focus.current_target();
        let modes: Vec<String> = crate::interaction::input_context::mode_stack_for_focus(
            target.as_ref(),
            router,
            app_state,
        )
        .iter()
        .map(|mode| mode.as_str().to_string())
        .collect();
        let token = app_state.auth_state.auth_token.clone();
        let (screen_title, screen_sections, screen_actions) =
            screen_context(&router.current, token.is_some());
        let mut snapshot = UiSnapshot {
            client_kind: ClientKind::Tui,
            logged_in: token.is_some(),
            page: page_kind(&router.current).to_string(),
            current_table: None,
            mode: modes
                .iter()
                .find_map(|mode| mode_kind(mode))
                .unwrap_or(ModeKind::General),
            focus: focus_kind(target.as_ref()),
            overlay: overlay_kind(focus, target.as_ref()),
            active_keys: active_keys(&self.keys, &modes),
            navigation: navigation_entries(app_state),
            screen_title,
            screen_sections,
            screen_actions,
            language: self.language,
        };
        // Only the table name: the form path also holds the profile.
        snapshot.set_current_table(app_state.current_view_table_name.as_deref());
        let session = token.map(|token| GuideSession {
            channel: grpc_client.channel.clone(),
            token,
            profile: app_state.selected_profile.clone(),
        });
        self.publisher.publish(snapshot, session);
    }
}

fn language(language: ConfigLanguage) -> Language {
    match language {
        ConfigLanguage::English => Language::English,
        ConfigLanguage::Slovak => Language::Slovak,
        ConfigLanguage::Czech => Language::Czech,
    }
}

pub(crate) fn page_kind(page: &Page) -> &'static str {
    match page {
        Page::Welcome(_) => "welcome",
        Page::Connections(_) => "connections",
        Page::Intro(_) => "intro",
        Page::Auth(_) => "auth",
        Page::Login(_) => "login",
        Page::Register(_) => "register",
        Page::ChangePassword(_) => "change_password",
        Page::SshAuth(_) => "ssh_auth",
        Page::Security(_) => "security",
        Page::Admin(_) => "admin",
        Page::NonAdmin(_) => "non_admin",
        Page::Keybindings(_) => "keybinding_diagnostics",
        Page::Print(_) => "print",
        Page::PrintPreview(_) => "print_preview",
        Page::AddValidation(_) => "add_validation",
        Page::AddValidationSet(_) => "add_validation_set",
        Page::AddValidationRule(_) => "add_validation_rule",
        Page::AddValidationRulePicker(_) => "add_validation_rule_picker",
        Page::AddLogic(_) => "add_logic",
        Page::AddTable(_) => "add_table",
        Page::Import(_) => "import",
        Page::Export(_) => "export",
        Page::Form(_) => TABLE_FORM_PAGE,
        Page::PostingTemplates(_) | Page::PostingTemplate(_) => "posting_templates",
        Page::Accounting(_) => "accounting",
        Page::Preview(_) => "preview",
    }
}

fn focus_kind(target: Option<&FocusTarget>) -> FocusKind {
    let Some(target) = target else {
        return FocusKind::None;
    };
    match target {
        FocusTarget::Component(_) | FocusTarget::InternalComponent(_) => FocusKind::Input,
        FocusTarget::Button(_) => FocusKind::Button,
        FocusTarget::Section(_) | FocusTarget::SectionItem { .. } => FocusKind::Menu,
        FocusTarget::ModalItem(_) => FocusKind::Dialog,
        FocusTarget::Custom(_) => FocusKind::None,
        FocusTarget::Overlay(control) => match control {
            Control::CommandBar => FocusKind::CommandLine,
            Control::Sidebar => FocusKind::Sidebar,
            Control::Button(_) => FocusKind::Button,
            Control::SearchPalette | Control::FindFilePalette | Control::Picker => FocusKind::Menu,
        },
    }
}

fn overlay_kind(focus: &ClientFocusManager, target: Option<&FocusTarget>) -> OverlayKind {
    if focus.is_dialog_visible() {
        return OverlayKind::Dialog;
    }
    if focus.with_picker(|_| ()).is_some() {
        return OverlayKind::Picker;
    }
    match target {
        Some(FocusTarget::Overlay(Control::SearchPalette | Control::FindFilePalette)) => {
            OverlayKind::Palette
        }
        _ => OverlayKind::None,
    }
}

fn navigation_entries(app_state: &AppState) -> Vec<NavEntry> {
    let entry = |page: &str, label: String, section: Option<&str>, availability| NavEntry {
        page: page.to_string(),
        label,
        section: section.map(str::to_string),
        availability,
    };
    let logged_in = app_state.auth_state.auth_token.is_some();
    if !logged_in {
        return vec![
            entry("login", crate::tr!("intro-btn-login"), None, ItemAvailability::Ready),
            entry("register", crate::tr!("intro-btn-register"), None, ItemAvailability::Ready),
            entry(
                "keybinding_diagnostics",
                crate::tr!("intro-btn-keybindings"),
                None,
                ItemAvailability::Ready,
            ),
        ];
    }
    let is_admin = app_state
        .auth_state
        .role
        .as_ref()
        .is_some_and(|role| role.is_admin());
    let admin_availability = if is_admin {
        ItemAvailability::Ready
    } else {
        ItemAvailability::NoAccess {
            ask: AvailabilityActor::Administrator,
        }
    };
    let admin_section = Some("Admin");
    vec![
        entry(TABLE_FORM_PAGE, crate::tr!("intro-btn-continue"), None, ItemAvailability::Ready),
        entry(
            if is_admin { "admin" } else { "non_admin" },
            crate::tr!("intro-btn-admin"),
            None,
            ItemAvailability::Ready,
        ),
        entry("auth", crate::tr!("intro-btn-auth"), None, ItemAvailability::Ready),
        entry(
            "posting_templates",
            crate::tr!("intro-btn-posting-templates"),
            None,
            ItemAvailability::Ready,
        ),
        entry("print", crate::tr!("common-print"), None, ItemAvailability::Ready),
        entry(
            "change_password",
            crate::tr!("password-button-change"),
            None,
            ItemAvailability::Ready,
        ),
        entry(
            "keybinding_diagnostics",
            crate::tr!("intro-btn-keybindings"),
            None,
            ItemAvailability::Ready,
        ),
        entry("add_table", crate::tr!("admin-btn-add-table"), admin_section, admin_availability),
        entry("add_logic", crate::tr!("admin-btn-add-logic"), admin_section, admin_availability),
        entry(
            "add_validation",
            crate::tr!("admin-btn-add-validation"),
            admin_section,
            admin_availability,
        ),
        entry("import", crate::tr!("common-import"), admin_section, admin_availability),
        entry("export", crate::tr!("common-export"), admin_section, admin_availability),
    ]
}

fn screen_context(page: &Page, logged_in: bool) -> (Option<String>, Vec<ScreenSection>, Vec<String>) {
    use crate::pages::add_table::data::AddTableStep;
    match page {
        Page::Welcome(_) => (None, Vec::new(), Vec::new()),
        Page::Connections(_) => (None, Vec::new(), Vec::new()),
        Page::Intro(_) => (
            Some(crate::tr!("intro-forms-title")),
            Vec::new(),
            vec![
                crate::tr!("intro-btn-continue"),
                crate::tr!("intro-btn-admin"),
                crate::tr!("intro-btn-auth"),
                crate::tr!("intro-btn-document-archive"),
                crate::tr!("intro-btn-posting-templates"),
                crate::tr!("intro-btn-keybindings"),
            ],
        ),
        Page::Auth(_) => {
            let mut actions = vec![
                crate::tr!("intro-btn-login"),
                crate::tr!("intro-btn-register"),
                crate::tr!("password-button-change"),
                crate::tr!("password-button-reset"),
            ];
            if logged_in {
                actions.push(crate::tr!("common-logout"));
            }
            actions.push(crate::tr!("common-cancel"));
            (Some(crate::tr!("auth-title")), Vec::new(), actions)
        }
        Page::Login(_) => (Some(crate::tr!("login-title")), Vec::new(), Vec::new()),
        Page::Register(_) => (Some(crate::tr!("register-title")), Vec::new(), Vec::new()),
        Page::ChangePassword(_) => (Some(crate::tr!("password-title")), Vec::new(), Vec::new()),
        Page::SshAuth(_) => (Some(crate::tr!("auth-title")), Vec::new(), Vec::new()),
        Page::Security(_) => (Some(crate::tr!("auth-title")), Vec::new(), Vec::new()),
        Page::Admin(_) => (
            Some(crate::tr!("admin-title")),
            vec![
                ScreenSection {
                    id: "profiles".into(),
                    label: crate::tr!("admin-profiles-title"),
                    active: false,
                    availability: None,
                },
                ScreenSection {
                    id: "details".into(),
                    label: crate::tr!("admin-details-title"),
                    active: false,
                    availability: None,
                },
            ],
            vec![
                crate::tr!("admin-btn-add-logic"),
                crate::tr!("admin-btn-add-validation"),
                crate::tr!("admin-btn-add-rules"),
                crate::tr!("admin-btn-add-table"),
                crate::tr!("common-import"),
                crate::tr!("common-export"),
            ],
        ),
        Page::NonAdmin(_) => (
            Some(crate::tr!("admin-title")),
            vec![
                ScreenSection {
                    id: "profiles".into(),
                    label: crate::tr!("admin-profiles-title"),
                    active: false,
                    availability: None,
                },
                ScreenSection {
                    id: "details".into(),
                    label: crate::tr!("admin-details-title"),
                    active: false,
                    availability: None,
                },
            ],
            vec![crate::tr!("common-print"), crate::tr!("common-cancel")],
        ),
        Page::Keybindings(_) => (
            Some(crate::tr!("palette-keybindings-title")),
            Vec::new(),
            Vec::new(),
        ),
        Page::Print(_) => (
            Some(crate::tr!("print-title")),
            vec![
                ScreenSection {
                    id: "templates".into(),
                    label: crate::tr!("print-templates-title"),
                    active: false,
                    availability: None,
                },
                ScreenSection {
                    id: "targets".into(),
                    label: crate::tr!("print-targets-title"),
                    active: false,
                    availability: None,
                },
                ScreenSection {
                    id: "sources".into(),
                    label: crate::tr!("print-sources-title"),
                    active: false,
                    availability: None,
                },
                ScreenSection {
                    id: "selection".into(),
                    label: crate::tr!("print-selection-title"),
                    active: false,
                    availability: None,
                },
            ],
            vec![crate::tr!("common-export"), crate::tr!("common-cancel")],
        ),
        Page::PrintPreview(_) => (
            Some(crate::tr!("print-title")),
            Vec::new(),
            vec![
                crate::tr!("common-edit"),
                crate::tr!("common-save"),
                crate::tr!("common-close"),
            ],
        ),
        Page::AddValidation(_)
        | Page::AddValidationSet(_)
        | Page::AddValidationRule(_)
        | Page::AddValidationRulePicker(_) => (
            Some(crate::tr!("add-validation-title")),
            Vec::new(),
            Vec::new(),
        ),
        Page::AddLogic(_) => (Some(crate::tr!("add-logic-title")), Vec::new(), Vec::new()),
        Page::AddTable(state) => {
            let step = state.state().step;
            (
                Some(crate::tr!("add-table-title")),
                vec![
                    ScreenSection {
                        id: "columns".into(),
                        label: "Columns".into(),
                        active: step == AddTableStep::Columns,
                        availability: None,
                    },
                    ScreenSection {
                        id: "options".into(),
                        label: "Options".into(),
                        active: step == AddTableStep::Options,
                        availability: None,
                    },
                ],
                Vec::new(),
            )
        }
        Page::Import(_) => (
            Some(crate::tr!("import-title")),
            Vec::new(),
            vec![
                crate::tr!("common-preview"),
                crate::tr!("common-import"),
                crate::tr!("common-cancel"),
            ],
        ),
        Page::Export(_) => (
            Some(crate::tr!("export-title")),
            Vec::new(),
            vec![crate::tr!("common-export"), crate::tr!("common-cancel")],
        ),
        Page::Form(_) => (Some(crate::tr!("intro-forms-title")), Vec::new(), Vec::new()),
        Page::PostingTemplates(_) | Page::PostingTemplate(_) => (
            Some(crate::tr!("intro-btn-posting-templates")),
            Vec::new(),
            Vec::new(),
        ),
        Page::Accounting(_) => (None, Vec::new(), Vec::new()),
        Page::Preview(_) => (Some(crate::tr!("common-preview")), Vec::new(), Vec::new()),
    }
}

/// Only valid snake_case action identifiers pass: macros and anything else are not offered.
pub(crate) fn key_rows(config: &Config) -> Result<Vec<KeyRow>> {
    let rows =
        crate::command_palette::keybindings::bound_actions(config).map_err(|e| anyhow!(e))?;
    Ok(rows
        .into_iter()
        .filter(|row| is_slug(row.name))
        .map(|row| KeyRow {
            action: row.name.to_string(),
            description: row.description.to_string(),
            bindings: row.bindings,
        })
        .collect())
}

pub(crate) fn active_keys(rows: &[KeyRow], modes: &[String]) -> Vec<ActiveKey> {
    let bindings: Vec<ModeBinding> = rows
        .iter()
        .flat_map(|row| {
            row.bindings.iter().map(|(mode, key)| ModeBinding {
                mode,
                key,
                action: &row.action,
                description: &row.description,
            })
        })
        .collect();
    effective_keys(modes, &bindings)
}

#[cfg(test)]
mod ui_guide_tests {
    use super::*;
    use ui_guide::snapshot::ActiveAction;

    fn row() -> KeyRow {
        KeyRow {
            action: "save".into(),
            description: "Save".into(),
            bindings: vec![
                ("nor".into(), "ctrl+s".into()),
                ("ins".into(), "ctrl+s".into()),
                ("general".into(), "g s".into()),
            ],
        }
    }

    #[test]
    fn ui_guide_only_keys_of_active_modes_count() {
        let active = active_keys(&[row()], &["nor".into(), "global".into()]);
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].keys, ["ctrl+s"]);
        assert!(active_keys(&[row()], &["palette".into()]).is_empty());
    }

    /// The dispatcher takes the first mode that binds a key, so only that action is listed.
    #[test]
    fn ui_guide_a_key_means_what_the_first_mode_says() {
        let exit = KeyRow {
            action: "exit".into(),
            description: "Exit".into(),
            bindings: vec![("common".into(), "ctrl+s".into())],
        };
        let active = active_keys(&[exit, row()], &["nor".into(), "common".into()]);
        assert_eq!(active.len(), 1);
        assert!(matches!(active[0].action, ActiveAction::Action(ref id) if id == "save"));
    }

    #[test]
    fn ui_guide_table_name_only_on_a_table_page() {
        let mut snapshot = UiSnapshot {
            client_kind: ClientKind::Tui,
            logged_in: true,
            page: "intro".into(),
            current_table: None,
            mode: ModeKind::General,
            focus: FocusKind::None,
            overlay: OverlayKind::None,
            active_keys: Vec::new(),
            navigation: Vec::new(),
            screen_title: None,
            screen_sections: Vec::new(),
            screen_actions: Vec::new(),
            language: Language::English,
        };
        snapshot.set_current_table(Some("orders"));
        assert!(snapshot.current_table.is_none());
        snapshot.page = TABLE_FORM_PAGE.into();
        snapshot.set_current_table(Some("orders"));
        assert_eq!(snapshot.current_table.unwrap().as_str(), "orders");
    }
}
