use crate::components::{Pane, render_button};
use crate::focus_manager::FORM_EDITOR;
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use anyhow::{Context, Result};
use komp_app::connection_management::{Connection, Registry, Store, runtime::VerifiedConnection};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::Line,
    widgets::{List, ListItem, ListState, Paragraph, Wrap},
};
use tui_pages::canvas::{self, CanvasFormEditorHost, DataProvider, FormEditor};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Servers,
    Editor,
}
tui_pages::define_buttons!(Control {
    Add,
    Detect,
    Open,
    Save,
    SaveOpen,
    Back,
    Quit,
});
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Detect,
    Open,
    Save(bool),
    Back,
    Quit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Open(Uuid),
    Detect,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Fields {
    endpoint: String,
    name: String,
}
impl DataProvider for Fields {
    fn field_count(&self) -> usize {
        2
    }
    fn field_name(&self, index: usize) -> &str {
        if index == 0 {
            "Server address"
        } else {
            "Name (optional)"
        }
    }
    fn field_value(&self, index: usize) -> &str {
        if index == 0 {
            &self.endpoint
        } else {
            &self.name
        }
    }
    fn set_field_value(&mut self, index: usize, value: String) {
        if index == 0 {
            self.endpoint = value;
        } else {
            self.name = value;
        }
    }
}

pub(crate) struct State {
    store: Store,
    registry: Registry,
    selected: Option<Uuid>,
    editor: FormEditor<Fields>,
    pending: Option<Operation>,
    busy: bool,
    message: String,
}
impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionPage")
            .field("selected", &self.selected)
            .field("busy", &self.busy)
            .finish_non_exhaustive()
    }
}
impl State {
    pub(crate) fn for_management(store: Store) -> Result<Self> {
        let registry = store.load()?;
        let selected = registry.connections.first().map(|connection| connection.id);
        Ok(Self {
            store,
            registry,
            selected,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: String::new(),
        })
    }
    fn reload(&mut self) -> Result<()> {
        self.registry = self.store.load()?;
        if !self
            .registry
            .connections
            .iter()
            .any(|connection| Some(connection.id) == self.selected)
        {
            self.selected = self
                .registry
                .connections
                .first()
                .map(|connection| connection.id);
        }
        Ok(())
    }
    fn selected(&self) -> Result<&Connection> {
        self.registry
            .get(self.selected.context("Choose a server first")?)
    }
    fn add(&mut self) {
        self.editor = FormEditor::new(Fields::default());
        self.message.clear();
    }
    fn dirty(&self) -> bool {
        self.editor.data_provider() != &Fields::default()
    }
    fn save(&mut self) -> Result<()> {
        let fields = self.editor.data_provider();
        let name = if fields.name.trim().is_empty() {
            fields.endpoint.trim()
        } else {
            fields.name.trim()
        };
        let connection = Connection::new(name.into(), &fields.endpoint)?;
        let id = connection.id;
        self.store.update(|registry| {
            registry.connections.push(connection);
            Ok(())
        })?;
        self.selected = Some(id);
        self.reload()?;
        self.message = "Server saved.".into();
        Ok(())
    }
}

fn buttons(view: View, state: &State) -> Vec<(Control, Action, &'static str)> {
    match view {
        View::Servers => {
            let mut buttons = Vec::new();
            if state.selected().is_ok() {
                buttons.push((Control::Open, Action::Open, "Open"));
            }
            buttons.extend([
                (Control::Add, Action::Add, "Add server"),
                (Control::Detect, Action::Detect, "Detect local server"),
                (Control::Quit, Action::Quit, "Quit"),
            ]);
            buttons
        }
        View::Editor => vec![
            (Control::SaveOpen, Action::Save(true), "Save and open"),
            (Control::Save, Action::Save(false), "Save for later"),
            (Control::Back, Action::Back, "Cancel"),
        ],
    }
}
enum OperationResult {
    Opened(VerifiedConnection),
    Detected(Connection),
}
struct RunningTask(Option<tokio::task::JoinHandle<Result<OperationResult>>>);
impl Drop for RunningTask {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}

pub struct ConnectionPage {
    state: State,
    view: View,
    task: RunningTask,
    startup: bool,
    remember: bool,
    device_label: String,
    pending_open: Option<Uuid>,
    server_list: ListState,
}

impl std::fmt::Debug for ConnectionPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionPage")
            .field("state", &self.state)
            .field("view", &self.view)
            .finish()
    }
}

impl ConnectionPage {
    pub(crate) fn new() -> Self {
        let startup_request = super::startup_request();
        let store = super::store().expect("client paths were initialized before navigation");
        let mut state = State::for_management(store.clone()).unwrap_or_else(|error| State {
            store,
            registry: Registry::default(),
            selected: None,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: format!("Could not load saved servers: {error:#}"),
        });
        let selected = super::selected_id().ok().or_else(|| {
            startup_request
                .as_ref()
                .and_then(|request| request.selected_id)
        });
        if let Some(id) = selected {
            if state.registry.get(id).is_ok() {
                state.selected = Some(id);
            }
        }
        let (remember, device_label) = super::login_options();
        if state.selected.is_none() {
            state.selected = state
                .registry
                .connections
                .first()
                .map(|connection| connection.id);
        }
        Self {
            state,
            view: View::Servers,
            task: RunningTask(None),
            startup: startup_request.is_some_and(|request| request.manual),
            remember,
            device_label,
            pending_open: None,
            server_list: ListState::default(),
        }
    }

    pub(crate) fn login_options(&self) -> (bool, String) {
        (self.remember, self.device_label.clone())
    }

    pub(crate) fn remember_selection(&mut self, focus: Option<&crate::focus_manager::FocusTarget>) {
        if self.view == View::Servers && !self.state.busy {
            if let Some(crate::focus_manager::FocusTarget::SectionItem {
                section: tui_pages::SectionId(0),
                item,
            }) = focus
            {
                if let Some(connection) = self.state.registry.connections.get(*item) {
                    self.state.selected = Some(connection.id);
                }
            }
        }
    }

    pub(crate) fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        use crate::focus_manager::{ClientPageSpec, FocusTarget as ClientFocusTarget};
        let mut builder = ClientPageSpec::new();
        if !self.state.busy {
            if self.view == View::Servers && !self.state.registry.connections.is_empty() {
                for item in 0..self.state.registry.connections.len() {
                    builder = builder.target(ClientFocusTarget::SectionItem {
                        section: tui_pages::SectionId(0),
                        item,
                    });
                }
            }
            if self.view == View::Editor {
                builder = builder.target(ClientFocusTarget::Component(FORM_EDITOR));
            }
        }
        for (control, _, _) in buttons(self.view, &self.state) {
            builder = builder.button(control.into(), ResolvedAction::Activate(control.into()));
        }
        builder
    }

    pub(crate) fn editor_ref(
        &self,
        id: tui_pages::ComponentId,
    ) -> Option<&dyn CanvasFormEditorHost> {
        (self.view == View::Editor && !self.state.busy && id == FORM_EDITOR)
            .then_some(&self.state.editor as &dyn CanvasFormEditorHost)
    }

    pub(crate) fn editor(
        &mut self,
        id: tui_pages::ComponentId,
    ) -> Option<&mut dyn CanvasFormEditorHost> {
        (self.view == View::Editor && !self.state.busy && id == FORM_EDITOR)
            .then_some(&mut self.state.editor as &mut dyn CanvasFormEditorHost)
    }

    pub(crate) async fn poll(&mut self) -> Result<Option<VerifiedConnection>> {
        if let Some(operation) = self.state.pending.take() {
            let store = self.state.store.clone();
            self.state.busy = true;
            self.state.message.clear();
            self.task.0 = Some(tokio::spawn(async move {
                match operation {
                    Operation::Open(id) => VerifiedConnection::open_detected(store, id)
                        .await
                        .map(OperationResult::Opened),
                    Operation::Detect => {
                        komp_app::connection_management::runtime::detect_local(&store)
                            .await
                            .map(OperationResult::Detected)
                    }
                }
            }));
        }
        if self.task.0.as_ref().is_some_and(|task| task.is_finished()) {
            let result = self
                .task
                .0
                .take()
                .expect("completed connection task")
                .await
                .context("Connection worker stopped")
                .and_then(|result| result);
            match result {
                Ok(OperationResult::Opened(verified)) => return Ok(Some(verified)),
                Ok(OperationResult::Detected(connection)) => {
                    self.state.busy = false;
                    self.state.selected = Some(connection.id);
                    self.state.reload()?;
                    self.state.message =
                        format!("Found {}. Choose Open to connect.", connection.name);
                }
                Err(error) => {
                    self.state.busy = false;
                    self.state.message = format!("{error:#}");
                    if let Err(error) = self.state.reload() {
                        self.state.message.push_str(&format!("\n{error:#}"));
                    }
                }
            }
        }
        Ok(None)
    }

    pub(crate) fn confirm_open(&mut self) {
        self.state.pending = self.pending_open.take().map(Operation::Open);
    }

    pub(crate) fn discard_edits(&mut self) {
        self.view = View::Servers;
        self.state.add();
    }

    fn perform_action(&mut self, action: Action) -> crate::executor::handler::PageOutcome {
        match self.handle_client_action(action) {
            Ok(result) => result,
            Err(error) => {
                self.state.message = format!("{error:#}");
                crate::executor::handler::PageOutcome::none()
            }
        }
    }

    fn handle_client_action(
        &mut self,
        action: Action,
    ) -> Result<crate::executor::handler::PageOutcome> {
        use crate::executor::action::AppAction;
        use crate::executor::handler::PageOutcome;
        use crate::ui::DialogPurpose;
        if self.state.busy && action != Action::Quit {
            return Ok(PageOutcome::none());
        }
        match action {
            Action::Add => {
                self.state.add();
                self.view = View::Editor;
            }
            Action::Detect => {
                self.state.pending = Some(Operation::Detect);
            }
            Action::Open => {
                let id = self.state.selected()?.id;
                if super::selected_id().is_err() {
                    self.state.pending = Some(Operation::Open(id));
                    return Ok(PageOutcome::none());
                }
                if super::selected().ok() == Some(id)
                    && super::endpoint().ok().as_deref()
                        == Some(self.state.selected()?.endpoint.as_str())
                {
                    return Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer));
                }
                self.pending_open = Some(id);
                return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                    title: "Switch server?".into(),
                    message: "The current client session and open work will close before connecting to this server.".into(),
                    buttons: vec!["Switch server".into(), "Cancel".into()],
                    purpose: DialogPurpose::ConfirmSwitchConnection,
                }));
            }
            Action::Save(open) => {
                self.state.save()?;
                self.view = View::Servers;
                if open {
                    return self.handle_client_action(Action::Open);
                }
            }
            Action::Back if self.view == View::Editor && self.state.dirty() => {
                return Ok(crate::executor::handler::app(AppAction::ShowDialog {
                    title: "Discard server edits?".into(),
                    message: "The edited server has not been saved.".into(),
                    buttons: vec!["Discard".into(), "Keep editing".into()],
                    purpose: DialogPurpose::DiscardConnectionEdits,
                }));
            }
            Action::Back => {
                self.view = View::Servers;
                self.state.message.clear();
            }
            Action::Quit => {
                return Ok(crate::executor::handler::app(if self.startup {
                    AppAction::ForceQuit
                } else {
                    AppAction::CloseCurrentBuffer
                }));
            }
        }
        Ok(crate::executor::handler::focus(
            crate::focus_manager::register_page(self.page_spec()),
        ))
    }
}

impl crate::executor::handler::ActionHandler for ConnectionPage {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &crate::focus_manager::FocusTarget,
        action: &ResolvedAction,
    ) -> Result<crate::executor::handler::PageOutcome> {
        if matches!(
            action,
            ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
                | ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape))
        ) {
            return Ok(
                self.perform_action(if self.view == View::Servers || self.state.busy {
                    Action::Quit
                } else {
                    Action::Back
                }),
            );
        }
        if matches!(
            action,
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select)
        ) {
            if self.state.busy {
                return Ok(crate::executor::handler::PageOutcome::none());
            }
            if self.view == View::Servers
                && let crate::focus_manager::FocusTarget::SectionItem {
                    section: tui_pages::SectionId(0),
                    item,
                } = focus
            {
                self.state.selected = Some(
                    self.state
                        .registry
                        .connections
                        .get(*item)
                        .context("Server list changed; retry")?
                        .id,
                );
                return Ok(self.perform_action(Action::Open));
            }
        }
        Ok(crate::executor::handler::PageOutcome::continue_routing())
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> Result<crate::executor::handler::PageOutcome> {
        let Some((_, action, _)) =
            buttons(self.view, &self.state)
                .into_iter()
                .find(|(control, _, _)| {
                    crate::focus_manager::PageButton::Connections(*control) == button
                })
        else {
            return Ok(crate::executor::handler::PageOutcome::continue_routing());
        };
        Ok(self.perform_action(action))
    }
}

impl crate::pages::widgets::PageCanvasWidgets for ConnectionPage {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        _focus: Option<&crate::focus_manager::FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a dyn CanvasFormEditorHost> {
        self.editor_ref(id)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        _focus: Option<&crate::focus_manager::FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn CanvasFormEditorHost> {
        self.editor(id)
    }
}

impl ConnectionPage {
    pub(crate) fn render_client(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        theme: &crate::config::colors::themes::Theme,
        focus: &crate::focus_manager::FocusQuery,
    ) {
        use crate::focus_manager::FocusTarget;
        let title = match self.view {
            View::Servers => "Choose a server",
            View::Editor => "Add server",
        };
        let block = Pane::new(title).block(theme);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let actions = buttons(self.view, &self.state);
        let columns = actions
            .len()
            .max(1)
            .min(if inner.width < 88 { 2 } else { 4 });
        let button_rows = actions.len().div_ceil(columns);
        let message = self.state.message.as_str();
        let rows = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(if message.is_empty() { 0 } else { 3 }),
            Constraint::Length(button_rows as u16 * 3),
        ])
        .split(inner);

        match self.view {
            View::Servers => {
                let focused_item = match focus.current.as_ref() {
                    Some(FocusTarget::SectionItem {
                        section: tui_pages::SectionId(0),
                        item,
                    }) => Some(*item),
                    _ => None,
                };
                let selected = focused_item.or_else(|| {
                    self.state
                        .registry
                        .connections
                        .iter()
                        .position(|connection| Some(connection.id) == self.state.selected)
                });
                self.server_list.select(selected);
                let text_style = theme.app_bg.patch(theme.text);
                if self.state.registry.connections.is_empty() {
                    frame.render_widget(
                        Paragraph::new(
                            "No saved servers. Add an address or detect a local server.",
                        )
                        .wrap(Wrap { trim: true })
                        .style(text_style),
                        rows[0],
                    );
                } else {
                    let items = self.state.registry.connections.iter().map(|connection| {
                        ListItem::new(vec![
                            Line::from(connection.name.as_str()),
                            Line::from(connection.endpoint.as_str()),
                        ])
                    });
                    let list = List::new(items)
                        .style(text_style)
                        .highlight_style(if focused_item.is_some() {
                            text_style.patch(theme.focused_item)
                        } else {
                            text_style.add_modifier(Modifier::BOLD)
                        })
                        .highlight_symbol("> ");
                    frame.render_stateful_widget(list, rows[0], &mut self.server_list);
                }
            }
            View::Editor => {
                if focus.is_on_canvas() {
                    canvas::render_canvas(frame, rows[0], &self.state.editor, &theme.styles);
                } else {
                    canvas::render_canvas_without_cursor(
                        frame,
                        rows[0],
                        &self.state.editor,
                        &theme.styles,
                    );
                }
            }
        }
        frame.render_widget(
            Paragraph::new(message)
                .wrap(Wrap { trim: true })
                .style(theme.text),
            rows[1],
        );
        let action_rows = Layout::vertical(vec![Constraint::Length(3); button_rows]).split(rows[2]);
        for (actions, row) in actions.chunks(columns).zip(action_rows.iter()) {
            let areas = Layout::horizontal(vec![
                Constraint::Ratio(1, actions.len() as u32);
                actions.len()
            ])
            .split(*row);
            for ((control, _, label), area) in actions.iter().zip(areas.iter()) {
                let label = if *control == Control::Quit && !self.startup {
                    "Return"
                } else {
                    label
                };
                render_button(
                    frame,
                    *area,
                    label,
                    focus.is_focused(&FocusTarget::Button((*control).into())),
                    theme,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::executor::handler::tests::PageOutcomeExt as _;
    use std::path::PathBuf;

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> (Fixture, State) {
        let path = std::env::temp_dir().join(format!("komp-connection-page-{}", Uuid::new_v4()));
        let state = State {
            store: Store::new(path.clone()),
            registry: Registry::default(),
            selected: None,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: String::new(),
        };
        (Fixture(path), state)
    }
    #[test]
    fn picker_offers_open_add_detect_and_exit() {
        let (_fixture, mut state) = fixture();
        let office = Connection::new("Office".into(), "https://office").unwrap();
        state.selected = Some(office.id);
        state.registry.connections.push(office);
        let controls: Vec<_> = buttons(View::Servers, &state)
            .into_iter()
            .map(|(control, _, _)| control)
            .collect();
        assert_eq!(
            controls,
            vec![Control::Open, Control::Add, Control::Detect, Control::Quit]
        );
    }

    #[test]
    fn detection_is_available_with_an_empty_registry() {
        let (_fixture, state) = fixture();
        let controls: Vec<_> = buttons(View::Servers, &state)
            .into_iter()
            .map(|(control, _, _)| control)
            .collect();
        assert_eq!(controls, vec![Control::Add, Control::Detect, Control::Quit]);
    }

    #[test]
    fn framework_focus_remembers_the_server_when_moving_to_open() {
        use crate::focus_manager::{
            Control as FocusControl, FocusManagerExt, FocusTarget, OverlayPayload,
        };
        let (_fixture, mut state) = fixture();
        let office = Connection::new("Office".into(), "https://office").unwrap();
        let local = Connection::new("Local".into(), "http://localhost:50051").unwrap();
        let selected = local.id;
        state.selected = Some(office.id);
        state.registry.connections = vec![office, local];
        let mut page = ConnectionPage {
            state,
            view: View::Servers,
            task: RunningTask(None),
            startup: false,
            remember: false,
            device_label: "Terminal".into(),
            pending_open: None,
            server_list: ListState::default(),
        };
        let mut focus = tui_pages::FocusManager::<FocusControl, OverlayPayload>::new();
        focus.apply_client_focus_intent(crate::focus_manager::register_page(page.page_spec()));
        focus.next();
        page.remember_selection(focus.current().as_ref());
        focus.next();
        assert_eq!(
            focus.current(),
            Some(FocusTarget::Button(crate::focus_manager::Control::Button(
                Control::Open.into()
            )))
        );
        assert_eq!(page.state.selected, Some(selected));
    }

    #[test]
    fn offline_save_does_not_start_a_connection() {
        let (_fixture, mut state) = fixture();
        state.editor.data_provider_mut().endpoint = "https://offline.example:50051".into();
        state.save().unwrap();
        assert!(state.pending.is_none());
        assert_eq!(state.store.load().unwrap().connections.len(), 1);
        assert_eq!(
            state.selected().unwrap().endpoint,
            "https://offline.example:50051"
        );
        assert_eq!(
            state.selected().unwrap().name,
            "https://offline.example:50051"
        );
    }

    #[test]
    fn leaving_the_picker_returns_to_login_unless_started_explicitly() {
        use crate::executor::handler::ActionHandler;
        let (_fixture, state) = fixture();
        let mut page = ConnectionPage {
            state,
            view: View::Servers,
            task: RunningTask(None),
            startup: false,
            remember: false,
            device_label: "Terminal".into(),
            pending_open: None,
            server_list: ListState::default(),
        };
        assert!(matches!(
            page.handle_button(Control::Quit.into())
                .unwrap()
                .app_action(),
            Some(crate::executor::action::AppAction::CloseCurrentBuffer)
        ));
        page.startup = true;
        assert!(matches!(
            page.handle_button(Control::Quit.into())
                .unwrap()
                .app_action(),
            Some(crate::executor::action::AppAction::ForceQuit)
        ));
        page.handle_button(Control::Detect.into()).unwrap();
        assert_eq!(page.state.pending, Some(Operation::Detect));
    }
}
