//! Builds what the UI guide may know about this TUI. Every match below is exhaustive on
//! purpose: a new page or focus target must not compile until someone decides what the
//! guide sees of it, and page payloads (forms, buffers, credentials) are never read.
use crate::config::binds::config::{Config, Language as ConfigLanguage};
use crate::focus_manager::{ClientFocusManager, Control, FocusManagerExt, FocusTarget};
use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use anyhow::{Result, anyhow};
use komp_app::ui_guide::{GuidePublisher, GuideSession, GuideTask};
use std::str::FromStr;
use ui_guide::protocol::{ActionKeys, CommandWords};
use ui_guide::snapshot::{ActiveAction, ActiveKey, UiSnapshot};
use ui_guide::types::{
    ActionId, ClientKind, CommandAlias, FocusKind, Language, ModeKind, OverlayKind, PageKind,
};

pub(crate) struct KeyRow {
    action: ActionId,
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
        publisher.set_action_keys(action_keys(&keys));
        publisher.set_commands(command_words(config));
        let task = komp_app::ui_guide::start(&config.ui_guide, ClientKind::Tui, publisher.clone());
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
        let mut snapshot = UiSnapshot {
            client_kind: ClientKind::Tui,
            logged_in: token.is_some(),
            page: page_kind(&router.current),
            current_table: None,
            mode: modes
                .iter()
                .find_map(|mode| mode_kind(mode))
                .unwrap_or(ModeKind::General),
            focus: focus_kind(target.as_ref()),
            overlay: overlay_kind(focus, target.as_ref()),
            active_keys: active_keys(&self.keys, &modes),
            language: self.language,
            last_error_key: None,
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

pub(crate) fn page_kind(page: &Page) -> PageKind {
    match page {
        Page::Welcome(_) => PageKind::Welcome,
        Page::Connections(_) => PageKind::Connections,
        Page::Intro(_) => PageKind::Intro,
        Page::Auth(_) => PageKind::Auth,
        Page::Login(_) => PageKind::Login,
        Page::Register(_) => PageKind::Register,
        Page::ChangePassword(_) => PageKind::ChangePassword,
        Page::SshAuth(_) => PageKind::SshAuth,
        Page::Security(_) => PageKind::Security,
        Page::Admin(_) => PageKind::Admin,
        Page::NonAdmin(_) => PageKind::NonAdmin,
        Page::Print(_) => PageKind::Print,
        Page::PrintPreview(_) => PageKind::PrintPreview,
        Page::AddValidation(_) => PageKind::AddValidation,
        Page::AddValidationSet(_) => PageKind::AddValidationSet,
        Page::AddValidationRule(_) => PageKind::AddValidationRule,
        Page::AddValidationRulePicker(_) => PageKind::AddValidationRulePicker,
        Page::AddLogic(_) => PageKind::AddLogic,
        Page::AddTable(_) => PageKind::AddTable,
        Page::Import(_) => PageKind::Import,
        Page::Export(_) => PageKind::Export,
        Page::Form(_) => PageKind::TableForm,
        Page::Accounting(_) => PageKind::Accounting,
        Page::Preview(_) => PageKind::Preview,
    }
}

/// Mode ids are strings in the keymap, parsed here at the edge. Page-specific modes such
/// as company completion sit above the real one, so they name nothing.
fn mode_kind(mode: &str) -> Option<ModeKind> {
    Some(match mode {
        "nor" => ModeKind::Normal,
        "ins" => ModeKind::Insert,
        "sel" => ModeKind::Select,
        "command" => ModeKind::Command,
        "form_search" => ModeKind::Search,
        "picker" | "carry" => ModeKind::Picker,
        "palette" => ModeKind::Palette,
        "intro" => ModeKind::Intro,
        "common" => ModeKind::Common,
        "global" => ModeKind::Global,
        "general" => ModeKind::General,
        _ => return None,
    })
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

/// Only actions in the guide's vocabulary pass: macros and anything else are not offered.
pub(crate) fn key_rows(config: &Config) -> Result<Vec<KeyRow>> {
    let rows = crate::command_palette::keybindings::bound_actions(config).map_err(|e| anyhow!(e))?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            Some(KeyRow {
                action: ActionId::from_str(row.name).ok()?,
                description: row.description.to_string(),
                bindings: row.bindings,
            })
        })
        .collect())
}

/// The modes a user is in when not typing, best first: `global` works on every such page.
const RESTING_MODES: [&str; 4] = ["global", "general", "common", "nor"];

/// One action's keys from the first resting mode that binds it, so a key from another
/// mode is never offered. An action no resting mode binds keeps what it has.
fn resting_keys(row: &KeyRow) -> Vec<String> {
    let of_mode = |wanted: &str| -> Vec<String> {
        row.bindings
            .iter()
            .filter(|(mode, _)| mode == wanted)
            .map(|(_, key)| key.clone())
            .collect()
    };
    let mut keys = RESTING_MODES
        .iter()
        .map(|mode| of_mode(mode))
        .find(|keys| !keys.is_empty())
        .unwrap_or_else(|| row.bindings.iter().map(|(_, key)| key.clone()).collect());
    keys.sort();
    keys.dedup();
    keys
}

/// Moving focus has to work from buttons and out of form fields alike, and `Tab` only
/// cycles inside a form, so only keys that move down in both count.
fn focus_keys(rows: &[KeyRow], keys: Vec<String>) -> Vec<String> {
    let Some(field) = rows.iter().find(|row| row.action == ActionId::MoveDown) else {
        return keys;
    };
    let in_fields = |key: &String| {
        field
            .bindings
            .iter()
            .any(|(mode, bound)| mode == "nor" && bound == key)
    };
    let both: Vec<String> = keys.iter().filter(|key| in_fields(key)).cloned().collect();
    if both.is_empty() { keys } else { both }
}

pub(crate) fn action_keys(rows: &[KeyRow]) -> Vec<ActionKeys> {
    rows.iter()
        .map(|row| {
            let keys = resting_keys(row);
            ActionKeys {
                action: row.action,
                keys: if row.action == ActionId::NavDown {
                    focus_keys(rows, keys)
                } else {
                    keys
                },
            }
        })
        .collect()
}

/// A built-in word always works and an alias from the config is added to it.
pub(crate) fn command_words(config: &Config) -> Vec<CommandWords> {
    let words = |alias: CommandAlias, configured: &[String]| {
        let mut words = vec![alias.as_str().to_string()];
        words.extend(configured.iter().cloned());
        words.dedup();
        CommandWords { alias, words }
    };
    vec![
        words(CommandAlias::FindFile, &config.commands.find_file_palette_toggle),
        words(CommandAlias::Print, &config.commands.print),
    ]
}

pub(crate) fn active_keys(rows: &[KeyRow], modes: &[String]) -> Vec<ActiveKey> {
    rows.iter()
        .filter_map(|row| {
            let keys: Vec<String> = row
                .bindings
                .iter()
                .filter(|(mode, _)| modes.contains(mode))
                .map(|(_, key)| key.clone())
                .collect();
            (!keys.is_empty()).then(|| ActiveKey {
                keys,
                action: ActiveAction::Action(row.action),
                description: row.description.clone(),
            })
        })
        .collect()
}

/// The page a guide destination is, as the client names its pages.
#[cfg(test)]
pub(crate) fn destination_page(id: ui_guide::types::DestinationId) -> PageKind {
    ui_guide::catalog::data::seed()
        .destinations
        .iter()
        .find(|d| d.destination.id == id && d.clients.contains(&ClientKind::Tui))
        .map(|d| d.page)
        .expect("a TUI destination")
}

#[cfg(test)]
mod ui_guide_tests {
    use super::*;

    fn row() -> KeyRow {
        KeyRow {
            action: ActionId::Save,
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

    #[test]
    fn ui_guide_action_keys_list_each_key_once() {
        // `general` comes before `nor`, so the key bound only in `nor` is not offered.
        assert_eq!(action_keys(&[row()])[0].keys, ["g s"]);
    }

    #[test]
    fn ui_guide_table_name_only_on_a_table_page() {
        let mut snapshot = UiSnapshot {
            client_kind: ClientKind::Tui,
            logged_in: true,
            page: PageKind::Intro,
            current_table: None,
            mode: ModeKind::General,
            focus: FocusKind::None,
            overlay: OverlayKind::None,
            active_keys: Vec::new(),
            language: Language::English,
            last_error_key: None,
        };
        snapshot.set_current_table(Some("orders"));
        assert!(snapshot.current_table.is_none());
        snapshot.page = PageKind::TableForm;
        snapshot.set_current_table(Some("orders"));
        assert_eq!(snapshot.current_table.unwrap().as_str(), "orders");
    }

    /// A step with no key leaves the user stuck, so with the shipped config every action
    /// the catalog can ask for has to have one.
    #[test]
    fn ui_guide_tui_catalog_actions_exist_in_the_client() {
        use ui_guide::catalog::StepKind;
        let config: Config = toml::from_str(include_str!("../default_config.toml")).unwrap();
        let known = action_keys(&key_rows(&config).unwrap());
        let has_key = |action: &ActionId| {
            known
                .iter()
                .any(|entry| entry.action == *action && !entry.keys.is_empty())
        };
        let catalog = ui_guide::catalog::data::seed();
        let edges = catalog
            .edges
            .iter()
            .filter(|edge| edge.client == ClientKind::Tui)
            .map(|edge| &edge.step);
        let steps = catalog
            .workflows
            .iter()
            .flat_map(|workflow| &workflow.variants)
            .filter(|variant| variant.client == ClientKind::Tui)
            .flat_map(|variant| &variant.steps);
        let mut missing: Vec<&str> = edges
            .chain(steps)
            .filter_map(|step| match step {
                StepKind::Action(action) if !has_key(action) => {
                    Some(action.as_str())
                }
                _ => None,
            })
            .collect();
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "no key in the shipped config: {missing:?}");
    }
}
