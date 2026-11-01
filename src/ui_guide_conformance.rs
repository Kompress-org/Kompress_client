//! Follows the guide's TUI routes with the keys it lists, through the real key handling,
//! and checks the user ends up where the guide said. A route that compiles but leads
//! nowhere fails here, which no check of names could catch.
use crate::config::binds::config::Config;
use crate::focus_manager::{Control, FocusManagerExt, FocusTarget};
use crate::modes::handlers::event::{ClientTuiState, EventHandler};
use crate::navigation::{NavigationCoordinator, NavigationEvent, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::state::pages::auth::UserRole;
use crate::tui::terminal::TerminalCore;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::mem::ManuallyDrop;
use tui_pages::{Key, parse_key_sequence};
use ui_guide::catalog::data::{reference, seed};
use ui_guide::catalog::{Catalog, Edge, StepKind};
use ui_guide::protocol::{ActionKeys, CommandWords};
use ui_guide::snapshot::ActiveAction;
use ui_guide::types::{
    ActionId, ClientKind, CommandAlias, DestinationId as D, InstructionId as I, PageKind,
};
use crate::buffer::state::AppView;

struct Drive {
    handler: EventHandler,
    router: Router,
    state: AppState,
    terminal: ManuallyDrop<TerminalCore>,
    grpc: GrpcClient,
    config: Config,
    start: AppView,
    keys: Vec<ActionKeys>,
    commands: Vec<CommandWords>,
}

impl Drive {
    fn at(view: AppView, role: UserRole) -> Self {
        let config: Config = toml::from_str(include_str!("../default_config.toml")).unwrap();
        let rows = crate::ui_guide::key_rows(&config).unwrap();
        let (keys, commands) = (
            crate::ui_guide::action_keys(&rows),
            crate::ui_guide::command_words(&config),
        );
        let mut state = AppState::new(
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
        )
        .unwrap();
        state.auth_state.auth_token = Some("token".into());
        state.auth_state.role = Some(role);
        state.selected_profile = Some("books".into());
        state.accounting.pages.insert(
            "books".into(),
            crate::pages::accounting::state::AccountingPage::new(
                "books".into(),
                Vec::new(),
                Default::default(),
                Default::default(),
            ),
        );
        let channel = tonic::transport::Channel::from_static("http://127.0.0.1:9").connect_lazy();
        let mut drive = Self {
            handler: EventHandler::with_initial_view(&config, "", view.clone()).unwrap(),
            router: Router::new(),
            state,
            terminal: ManuallyDrop::new(TerminalCore::headless().unwrap()),
            grpc: GrpcClient::from_channel(channel).unwrap(),
            config,
            start: view.clone(),
            keys,
            commands,
        };
        drive.go(view);
        drive
    }

    fn go(&mut self, view: AppView) {
        let (_, intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(view),
            &mut self.router,
            &mut self.handler.tui.buffer,
            &mut self.handler.pane_editors,
            &self.state,
        );
        if let Some(intent) = intent {
            self.handler.tui.focus.apply_client_focus_intent(intent);
        }
        self.refresh();
    }

    /// A form the page loaders would have filled by now, with no field in it.
    fn load_form(&mut self, path: &str) {
        let (profile, table) = path.split_once('/').unwrap();
        self.state.ensure_form_editor(path, &self.config, || {
            crate::pages::forms::FormState::new(
                profile.to_string(),
                table.to_string(),
                Vec::new(),
            )
        });
    }

    fn refresh(&mut self) {
        use crate::pages::widgets::ActivePageWidgets;
        self.handler.tui.refresh_page(&ActivePageWidgets::new(
            &mut self.state,
            &mut self.router,
            None,
        ));
    }

    fn event(&mut self, key: KeyEvent) {
        let mut tui_state = ClientTuiState::new(
            &mut self.state,
            &mut self.router,
            &mut self.terminal,
            &mut self.grpc,
            &mut self.handler.navigation_state,
            &self.config,
            &mut self.handler.pane_editors,
            self.handler.tui.focus.current_target(),
        );
        self.handler.tui.handle_key(key, &mut tui_state).unwrap();
    }

    /// Presses a binding as the config spells it, such as `space+a` or `tab`.
    fn press(&mut self, binding: &str) {
        for stroke in parse_key_sequence(binding).unwrap() {
            let code = match stroke.key {
                Key::Char(c) => KeyCode::Char(c),
                Key::F(n) => KeyCode::F(n),
                Key::Enter => KeyCode::Enter,
                Key::Tab => KeyCode::Tab,
                Key::BackTab => KeyCode::BackTab,
                Key::Esc => KeyCode::Esc,
                Key::Backspace => KeyCode::Backspace,
                Key::Up => KeyCode::Up,
                Key::Down => KeyCode::Down,
                Key::Left => KeyCode::Left,
                Key::Right => KeyCode::Right,
                Key::Home => KeyCode::Home,
                Key::End => KeyCode::End,
                Key::PageUp => KeyCode::PageUp,
                Key::PageDown => KeyCode::PageDown,
                Key::Delete => KeyCode::Delete,
                Key::Insert => KeyCode::Insert,
            };
            let mut modifiers = KeyModifiers::NONE;
            for (held, modifier) in [
                (stroke.ctrl, KeyModifiers::CONTROL),
                (stroke.alt, KeyModifiers::ALT),
                (stroke.shift, KeyModifiers::SHIFT),
            ] {
                if held {
                    modifiers |= modifier;
                }
            }
            self.event(KeyEvent::new(code, modifiers));
        }
    }

    fn type_words(&mut self, words: &str) {
        for c in words.chars() {
            self.event(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        self.event(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    }

    fn keys_of(&self, action: ActionId) -> Vec<String> {
        self.keys
            .iter()
            .find(|entry| entry.action == action)
            .map(|entry| entry.keys.clone())
            .unwrap_or_default()
    }

    fn words_of(&self, alias: CommandAlias) -> Vec<String> {
        self.commands
            .iter()
            .find(|entry| entry.alias == alias)
            .map(|entry| entry.words.clone())
            .unwrap_or_default()
    }

    fn modes(&self) -> Vec<String> {
        crate::interaction::input_context::mode_stack_for_focus(
            self.handler.tui.focus.current_target().as_ref(),
            &self.router,
            &self.state,
        )
        .iter()
        .map(|mode| mode.as_str().to_string())
        .collect()
    }

    fn page(&self) -> PageKind {
        crate::ui_guide::page_kind(&self.router.current)
    }

    /// Walks focus with every key the guide lists for it, until this button is held.
    fn focus_button(&mut self, wanted: &str) {
        for key in self.keys_of(ActionId::NavDown) {
            let mut fresh = self.clone_position();
            let reached = (0..40).any(|_| {
                let held = fresh.held_button();
                if held.as_deref() == Some(wanted) {
                    return true;
                }
                fresh.press(&key);
                false
            });
            assert!(reached, "{key} never reaches {wanted} on {:?}", self.page());
        }
        let key = self.keys_of(ActionId::NavDown)[0].clone();
        while self.held_button().as_deref() != Some(wanted) {
            self.press(&key);
        }
    }

    fn clone_position(&self) -> Self {
        Self::at(self.start.clone(), self.state.auth_state.role.clone().unwrap())
    }

    fn held_button(&self) -> Option<String> {
        match self.handler.tui.focus.current_target() {
            Some(FocusTarget::Button(button)) => Some(format!("{button:?}")),
            _ => None,
        }
    }

    fn dialog_open(&self) -> bool {
        self.handler.tui.focus.is_dialog_visible()
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap()
}

/// A page the graph can start from, with a harmless payload where it needs one.
fn view_of(id: D) -> AppView {
    let profile_name = || "books".to_string();
    match id {
        D::Intro => AppView::Intro,
        D::Auth => AppView::Auth,
        D::Admin => AppView::Admin,
        D::NonAdmin => AppView::NonAdmin,
        D::Security => AppView::Security,
        D::SshAuth => AppView::SshKeys,
        D::ChangePassword => AppView::ChangePassword,
        D::Import => AppView::Import { profile_name: profile_name(), table_name: "orders".into() },
        D::Export => AppView::Export { profile_name: profile_name(), table_name: "orders".into() },
        D::AddTable => AppView::AddTable { profile_name: profile_name() },
        D::AddLogic => AppView::AddLogic {
            profile_name: profile_name(),
            table_id: 1,
            table_name: "orders".into(),
            target_column: "total".into(),
        },
        D::AddValidation => AppView::AddValidation {
            profile_name: profile_name(),
            table_id: 1,
            table_name: "orders".into(),
            target_column: "total".into(),
        },
        D::AddValidationSet => AppView::AddValidationSet { profile_name: profile_name() },
        D::AddValidationRule => AppView::AddValidationRule {
            profile_name: profile_name(),
            set_local: false,
            return_to_set: false,
        },
        D::Accounting => AppView::Accounting { profile_name: profile_name() },
        D::Print => AppView::Print { context: None },
        D::PrintPreview => AppView::PrintPreview {
            data: crate::buffer::state::PrintPreviewData::document_archive(Vec::new()),
        },
        D::Preview => AppView::Preview {
            target: crate::pages::preview::PreviewTarget::new("ledger", profile_name(), "1"),
        },
        other => panic!("add a start view for {other}"),
    }
}

fn role_for(edge: &Edge) -> UserRole {
    if edge.to.id == D::NonAdmin || edge.from.id == D::NonAdmin {
        UserRole::Data("accountant".into())
    } else {
        UserRole::Admin
    }
}

/// Where the guide says a button sits. Written out by hand: this table is the claim, and
/// the test fails if the real page disagrees.
fn button_of(from: D, instruction: I) -> &'static str {
    match (from, instruction) {
        (D::Intro, I::OpenAdmin) => "Button(Intro(Admin))",
        (D::Intro, I::OpenAuth) => "Button(Intro(Auth))",
        (D::Intro, I::OpenDocuments) => "Button(Intro(DocumentArchive))",
        (D::Auth, I::OpenCancel) => "Button(Auth(Return))",
        (D::Auth, I::OpenChangePassword) => "Button(Auth(ChangePassword))",
        (D::Auth, I::OpenSshKeys) => "Button(Auth(SshKeys))",
        (D::Auth, I::OpenSecurity) => "Button(Auth(Security))",
        (D::Admin, I::OpenCancel) => "Button(Admin(Logout))",
        (D::Admin, I::OpenAddLogic) => "Button(Admin(AddLogic))",
        (D::Admin, I::OpenAddValidation) => "Button(Admin(AddValidation))",
        (D::Admin, I::OpenAddRules) => "Button(Admin(AddRule))",
        (D::Admin, I::OpenAddTable) => "Button(Admin(AddTable))",
        (D::Admin, I::OpenImport) => "Button(Admin(Import))",
        (D::Admin, I::OpenExport) => "Button(Admin(Export))",
        (D::NonAdmin, I::OpenCancel) => "Button(NonAdmin(Return))",
        (D::SshAuth, I::OpenReturn) => "Button(Ssh(Return))",
        (D::ChangePassword, I::OpenReturn) => "Button(ChangePassword(Return))",
        (D::Import, I::OpenCancel) => "Button(Import(Cancel))",
        (D::Export, I::OpenCancel) => "Button(Export(Cancel))",
        (D::AddValidationSet, I::OpenValidationRule) => "Button(AddValidationSet(GlobalRule))",
        other => panic!("no button written down for {other:?}"),
    }
}

/// Every button edge, by the keys the guide lists. `Admin` buttons that need a selection
/// the instruction tells the user to make, and `Documents` which needs the server, must
/// at least refuse visibly and stay put instead of doing nothing.
#[test]
fn ui_guide_following_a_button_route_lands_on_the_destination() {
    let rt = runtime();
    let _guard = rt.enter();
    let mut failures = Vec::new();
    let mut refused = Vec::new();
    for edge in seed().edges.iter().filter(|e| e.client == ClientKind::Tui) {
        let StepKind::Action(ActionId::Select) = edge.step else { continue };
        let mut drive = Drive::at(view_of(edge.from.id), role_for(edge));
        drive.focus_button(button_of(edge.from.id, edge.instruction.unwrap()));
        let before = drive.page();
        let select = drive.keys_of(ActionId::Select);
        assert_eq!(select, ["Enter"], "a button needs the key that works on buttons");
        drive.press(&select[0]);
        let landed = drive.page();
        let wanted = crate::ui_guide::destination_page(edge.to.id);
        if landed != wanted && landed == before && drive.dialog_open() {
            refused.push(edge.to.id);
        } else if landed != wanted {
            failures.push(format!(
                "{} -> {}: on {landed:?}, dialog {}",
                edge.from.id,
                edge.to.id,
                drive.dialog_open()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // Only these may stop at a dialog here: their step says what to select first, and
    // Documents asks the server, which this test does not have.
    assert_eq!(refused, [D::PrintPreview, D::AddLogic, D::AddValidation, D::Export]);
}

/// A table's page offers the same moves as the rest, and has no button to leave by.
#[test]
fn ui_guide_a_table_form_can_be_left() {
    let rt = runtime();
    let _guard = rt.enter();
    let form = || AppView::Form("books/orders".into());
    let mut drive = Drive::at(form(), UserRole::Admin);
    let key = drive.keys_of(ActionId::Accounting)[0].clone();
    drive.load_form("books/orders");
    drive.press(&key);
    assert_eq!(drive.page(), PageKind::Accounting);
    let mut drive = Drive::at(form(), UserRole::Admin);
    let key = drive.keys_of(ActionId::CloseBuffer)[0].clone();
    drive.press(&key);
    assert_eq!(drive.page(), PageKind::Intro);
    let mut drive = Drive::at(form(), UserRole::Admin);
    let keys = drive.keys_of(ActionId::EnterCommandMode);
    drive.press(&keys[0]);
    let words = drive.words_of(CommandAlias::Print);
    drive.type_words(&words[0]);
    assert_eq!(drive.page(), PageKind::Print);
}

/// The moves the guide offers from anywhere, from every page that has them.
#[test]
fn ui_guide_anywhere_moves_work_from_every_page() {
    let rt = runtime();
    let _guard = rt.enter();
    let mut failures = Vec::new();
    for edge in seed().edges.iter().filter(|e| e.client == ClientKind::Tui) {
        let mut drive = Drive::at(view_of(edge.from.id), role_for(edge));
        let name = format!("{} -> {}", edge.from.id, edge.to.id);
        match &edge.step {
            StepKind::Action(ActionId::Select) => continue,
            StepKind::Action(ActionId::Accounting) if edge.to.id == D::Accounting => {
                let key = drive.keys_of(ActionId::Accounting)[0].clone();
                drive.press(&key);
                if drive.page() != PageKind::Accounting {
                    failures.push(format!("{name}: on {:?}", drive.page()));
                }
            }
            // On the page itself the key opens its menu, where reports are chosen.
            StepKind::Action(ActionId::Accounting) => {
                let key = drive.keys_of(ActionId::Accounting)[0].clone();
                drive.press(&key);
                if drive.handler.tui.focus.with_picker(|_| ()).is_none() {
                    failures.push(format!("{name}: no menu opened"));
                }
            }
            StepKind::Action(ActionId::CloseBuffer) => {
                let key = drive.keys_of(ActionId::CloseBuffer)[0].clone();
                for _ in 0..8 {
                    if drive.page() == PageKind::Intro {
                        break;
                    }
                    drive.press(&key);
                }
                if drive.page() != PageKind::Intro {
                    failures.push(format!("{name}: on {:?}", drive.page()));
                }
            }
            StepKind::Command(alias) => {
                assert_eq!(*alias, CommandAlias::Print);
                let keys = drive.keys_of(ActionId::EnterCommandMode);
                drive.press(&keys[0]);
                let words = drive.words_of(*alias);
                drive.type_words(&words[0]);
                if drive.page() != PageKind::Print {
                    failures.push(format!("{name}: on {:?}", drive.page()));
                }
            }
            other => failures.push(format!("{name}: nobody checks {other:?}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The table route's first half: the listed keys and word open the list of tables.
#[test]
fn ui_guide_open_table_command_opens_the_table_list() {
    let rt = runtime();
    let _guard = rt.enter();
    for view in [AppView::Intro, AppView::Admin, AppView::Form("books/orders".into())] {
        let mut drive = Drive::at(view.clone(), UserRole::Admin);
        let keys = drive.keys_of(ActionId::EnterCommandMode);
        drive.press(&keys[0]);
        let words = drive.words_of(CommandAlias::FindFile);
        drive.type_words(&words[0]);
        assert!(
            matches!(
                drive.handler.tui.focus.current_target(),
                Some(FocusTarget::Overlay(Control::FindFilePalette))
            ),
            "{view:?}: {:?}",
            drive.handler.tui.focus.current_target()
        );
    }
}

/// While typing, a space is text, so the guide's keys only work after leaving. The step
/// the guide puts first has to be what makes them work.
#[test]
fn ui_guide_leaving_insert_mode_first_makes_the_keys_work() {
    let rt = runtime();
    let _guard = rt.enter();
    let mut drive = Drive::at(AppView::ChangePassword, UserRole::Admin);
    let accounting = drive.keys_of(ActionId::Accounting)[0].clone();
    drive.press("i");
    let modes = drive.modes();
    assert_eq!(modes[0], "ins", "{modes:?}");
    drive.press(&accounting);
    assert_eq!(drive.page(), PageKind::ChangePassword, "typed as text, as the guide warns");

    let mut drive = Drive::at(AppView::ChangePassword, UserRole::Admin);
    drive.press("i");
    let rows = crate::ui_guide::key_rows(&drive.config).unwrap();
    let modes = drive.modes();
    let exit = crate::ui_guide::active_keys(&rows, &modes)
        .into_iter()
        .find(|key| matches!(key.action, ActiveAction::Action(ActionId::Exit)))
        .expect("the guide lists how to leave");
    drive.press(&exit.keys[0]);
    drive.press(&accounting);
    assert_eq!(drive.page(), PageKind::Accounting);
}

/// The point of the guide: ask for a route between two pages, do exactly what it says
/// with the keys it lists, and check where that ends. Every pair of pages.
#[test]
fn ui_guide_every_route_ends_where_it_says() {
    let rt = runtime();
    let _guard = rt.enter();
    let catalog = seed();
    let pages: Vec<D> = catalog
        .destinations
        .iter()
        .filter(|d| d.clients.contains(&ClientKind::Tui))
        .map(|d| d.destination.id)
        // Which of these two a user lands on depends on their role, see the button test.
        .filter(|id| *id != D::NonAdmin)
        .filter(|id| {
            !matches!(
                id,
                D::Welcome | D::Connections | D::Login | D::Register | D::AddValidationRulePicker
            )
        })
        .collect();
    let mut failures = Vec::new();
    let mut walked = 0;
    for from in &pages {
        for to in &pages {
            if from == to {
                continue;
            }
            let route = catalog
                .route(&reference(*from), &reference(*to), ClientKind::Tui, |_| true)
                .unwrap_or_else(|| panic!("no route {from} -> {to}"));
            let mut drive = Drive::at(view_of(*from), UserRole::Admin);
            walked += 1;
            if let Err(problem) = follow(&mut drive, &catalog, &route, *to) {
                failures.push(format!("{from} -> {to}: {problem}"));
            }
        }
    }
    assert!(walked > 200, "{walked}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Does what the steps say. A step that needs a selection or the server ends the walk at
/// its dialog, which only the steps that say so may do.
fn follow(drive: &mut Drive, catalog: &Catalog, steps: &[StepKind], to: D) -> Result<(), String> {
    for step in steps {
        let here = catalog
            .destinations
            .iter()
            .find(|d| d.page == drive.page() && d.clients.contains(&ClientKind::Tui))
            .ok_or("on a page the guide does not know")?
            .destination
            .id;
        match step {
            StepKind::Instruction { id, .. } if id.moves_focus() => {
                let wanted = button_of(here, *id);
                let key = drive.keys_of(ActionId::NavDown)[0].clone();
                let held = (0..40).any(|_| {
                    let held = drive.held_button().as_deref() == Some(wanted);
                    if !held {
                        drive.press(&key);
                    }
                    held
                });
                if !held {
                    return Err(format!("never reached {wanted} on {here}"));
                }
            }
            StepKind::Instruction { id, .. } => match id {
                I::CloseBuffersToIntro => {
                    let key = drive.keys_of(ActionId::CloseBuffer)[0].clone();
                    for _ in 0..8 {
                        if drive.page() == PageKind::Intro {
                            break;
                        }
                        drive.press(&key);
                    }
                }
                I::TuiProfileFirst | I::OpenAccountingReport => {}
                other => return Err(format!("nobody walks {other}")),
            },
            StepKind::Action(action) => {
                let key = drive
                    .keys_of(*action)
                    .first()
                    .cloned()
                    .ok_or(format!("{action} has no key"))?;
                drive.press(&key);
                if drive.dialog_open() {
                    return if [D::PrintPreview, D::AddLogic, D::AddValidation, D::Export].contains(&to) {
                        Ok(())
                    } else {
                        Err(format!("stopped at a dialog on {here}"))
                    };
                }
            }
            StepKind::Command(alias) => {
                let key = drive.keys_of(ActionId::EnterCommandMode)[0].clone();
                drive.press(&key);
                let word = drive.words_of(*alias)[0].clone();
                drive.type_words(&word);
            }
            StepKind::Nav(_) => return Err("GUI step in a TUI route".into()),
        }
    }
    // A report is chosen in the menu the last step opened, and needs a period to exist.
    if to == D::Preview && drive.handler.tui.focus.with_picker(|_| ()).is_some() {
        return Ok(());
    }
    let wanted = crate::ui_guide::destination_page(to);
    if drive.page() == wanted {
        Ok(())
    } else {
        Err(format!("ended on {:?}", drive.page()))
    }
}
