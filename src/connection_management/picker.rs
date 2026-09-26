use anyhow::{Context, Result, ensure};
use crate::components::{Pane, render_button};
use komp_app::connection_management::{
    Connection, Registry, Startup, Store, runtime::VerifiedConnection,
};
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
    Options,
    Editor,
}
tui_pages::define_buttons!(Control {
    Add, Retry, Open, Options, Edit, Remove, Default, Automatic, Ask, Save, SaveOpen, Back, Quit,
});
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Retry,
    Open,
    Options,
    Edit,
    Remove,
    Default,
    Automatic,
    Ask,
    Save(bool),
    Back,
    Quit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Open(Uuid),
    Discover,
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
    editing: Option<Connection>,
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
            editing: None,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: String::new(),
        })
    }
    fn reload(&mut self) -> Result<()> {
        self.registry = self.store.load()?;
        if !self.registry.connections.iter().any(|connection| Some(connection.id) == self.selected) {
            self.selected = self.registry.connections.first().map(|connection| connection.id);
        }
        Ok(())
    }
    fn selected(&self) -> Result<&Connection> {
        self.registry
            .get(self.selected.context("Choose a server first")?)
    }
    fn edit(&mut self, connection: Option<Connection>) {
        self.editor =
            FormEditor::new(
                connection
                    .as_ref()
                    .map_or_else(Fields::default, |c| Fields {
                        endpoint: c.endpoint.clone(),
                        name: c.name.clone(),
                    }),
            );
        self.editing = connection;
        self.message.clear();
    }
    fn dirty(&self) -> bool {
        let original = self
            .editing
            .as_ref()
            .map_or_else(Fields::default, |c| Fields {
                endpoint: c.endpoint.clone(),
                name: c.name.clone(),
            });
        self.editor.data_provider() != &original
    }
    fn save(&mut self) -> Result<()> {
        let fields = self.editor.data_provider();
        let name = if fields.name.trim().is_empty() {
            fields.endpoint.trim()
        } else {
            fields.name.trim()
        };
        let mut connection = Connection::new(name.into(), &fields.endpoint)?;
        if let Some(original) = &self.editing {
            connection.id = original.id;
            connection.server_id = original.server_id;
            connection.last_connected_at = original.last_connected_at;
            connection.remembered_username = original.remembered_username.clone();
        }
        let id = connection.id;
        self.store.update(|registry| {
            if let Some(original) = &self.editing {
                let saved = registry
                    .connections
                    .iter_mut()
                    .find(|c| c.id == id)
                    .context("Server was removed; reopen the list")?;
                ensure!(
                    !saved.managed,
                    "This server is managed by your administrator"
                );
                ensure!(
                    saved.endpoint == original.endpoint && saved.server_id == original.server_id,
                    "Server settings changed; reopen the editor"
                );
                saved.name = connection.name;
                saved.endpoint = connection.endpoint;
            } else {
                registry.connections.push(connection);
            }
            Ok(())
        })?;
        self.selected = Some(id);
        self.editing = None;
        self.reload()?;
        self.message = "Server saved.".into();
        Ok(())
    }
    fn remove(&mut self, id: Uuid) -> Result<()> {
        let connection = self.store.load()?.get(id)?.clone();
        ensure!(
            !connection.managed,
            "This server is managed by your administrator"
        );
        let _lease = self.store.lease(id)?;
        if let Some(server) = connection.server_id {
            komp_app::connection_management::credentials::forget(&self.store, id, server)?;
        }
        self.store.update(|registry| registry.remove(id))?;
        self.selected = None;
        self.reload()?;
        self.message = "Server removed.".into();
        Ok(())
    }
}

fn buttons(view: View, state: &State) -> Vec<(Control, Action, &'static str)> {
    if state.busy {
        return vec![(Control::Quit, Action::Quit, "Cancel and quit")];
    }
    match view {
        View::Servers => {
            let mut buttons = Vec::new();
            if state.selected().is_ok() {
                buttons.push((Control::Open, Action::Open, "Open"));
            }
            buttons.extend([
                (Control::Add, Action::Add, "Add server"),
                (Control::Options, Action::Options, "Options"),
                (Control::Quit, Action::Quit, "Quit"),
            ]);
            buttons
        }
        View::Options => {
            let mut buttons = Vec::new();
            if state.selected().is_ok_and(|c| !c.managed) {
                buttons.extend([
                    (Control::Edit, Action::Edit, "Edit"),
                    (Control::Remove, Action::Remove, "Remove"),
                ]);
            }
            if state.selected().is_ok() {
                buttons.push((Control::Default, Action::Default, "Open this server at startup"));
            }
            buttons.extend([
                (Control::Automatic, Action::Automatic, "Reopen the last used server"),
                (Control::Ask, Action::Ask, "Ask me each time"),
                (Control::Retry, Action::Retry, "Retry / detect local server"),
            ]);
            buttons.push((Control::Back, Action::Back, "Back"));
            buttons
        }
        View::Editor => vec![
            (Control::SaveOpen, Action::Save(true), "Save and open"),
            (Control::Save, Action::Save(false), "Save for later"),
            (Control::Back, Action::Back, "Cancel"),
        ],
    }
}
struct RunningTask(Option<tokio::task::JoinHandle<Result<VerifiedConnection>>>);
impl Drop for RunningTask {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}

pub(crate) struct ConnectionPage {
    state: State,
    view: View,
    task: RunningTask,
    startup: bool,
    remember: bool,
    device_label: String,
    pending_remove: Option<Uuid>,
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
        let startup_request = super::take_startup_request();
        let store = super::store().expect("client paths were initialized before navigation");
        let mut state = State::for_management(store.clone()).unwrap_or_else(|error| State {
            store,
            registry: Registry::default(),
            selected: None,
            editing: None,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: format!("Could not load saved servers: {error:#}"),
        });
        if let Some(request) = &startup_request {
            let selection = match request.selected_id {
                Some(id) => state.registry.get(id).map(|connection| Some(connection.id)),
                None => state.registry.select_startup().map(|connection| connection.map(|connection| connection.id)),
            };
            match selection {
                Ok(selected) => {
                    state.selected = selected;
                    if !request.manual {
                        state.pending = selected.map(Operation::Open).or_else(||
                            state.registry.connections.is_empty().then_some(Operation::Discover));
                    }
                }
                Err(error) => state.message = format!("{error:#}"),
            }
        }
        if state.selected.is_none() {
            state.selected = state.registry.connections.first().map(|connection| connection.id);
        }
        Self {
            state,
            view: View::Servers,
            task: RunningTask(None),
            startup: startup_request.is_some(),
            remember: startup_request.as_ref().is_some_and(|request| request.remember),
            device_label: startup_request.map(|request| request.device_label).unwrap_or_else(|| "Terminal".into()),
            pending_remove: None,
            pending_open: None,
            server_list: ListState::default(),
        }
    }

    pub(crate) fn login_options(&self) -> (bool, String) {
        (self.remember, self.device_label.clone())
    }

    pub(crate) fn remember_selection(&mut self, focus: Option<&crate::focus_manager::FocusTarget>) {
        if self.view == View::Servers && !self.state.busy {
            if let Some(crate::focus_manager::FocusTarget::SectionItem { section: 0, item }) = focus {
                if let Some(connection) = self.state.registry.connections.get(*item) {
                    self.state.selected = Some(connection.id);
                }
            }
        }
    }

    pub(crate) fn focus_targets(&self) -> Vec<crate::focus_manager::FocusTarget> {
        use crate::focus_manager::{FocusTarget as ClientFocusTarget, PageFocusBuilder};
        let mut builder = PageFocusBuilder::new();
        if !self.state.busy {
            if self.view == View::Servers && !self.state.registry.connections.is_empty() {
                for item in 0..self.state.registry.connections.len() {
                    builder = builder.target(ClientFocusTarget::SectionItem { section: 0, item });
                }
            }
            if self.view == View::Editor {
                builder = builder.canvas_fields(1);
            }
        }
        for (control, _, _) in buttons(self.view, &self.state) {
            builder = builder.button(control.index());
        }
        builder.build()
    }

    pub(crate) fn section_len(&self) -> usize {
        if self.view == View::Servers { self.state.registry.connections.len() } else { 0 }
    }

    pub(crate) fn editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        (self.view == View::Editor && !self.state.busy && id == 0).then_some(&self.state.editor as &dyn CanvasFormEditorHost)
    }

    pub(crate) fn editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        (self.view == View::Editor && !self.state.busy && id == 0).then_some(&mut self.state.editor as &mut dyn CanvasFormEditorHost)
    }

    pub(crate) async fn poll(&mut self) -> Result<Option<VerifiedConnection>> {
        if let Some(operation) = self.state.pending.take() {
            let store = self.state.store.clone();
            let endpoint = match operation {
                Operation::Discover => match super::configured_endpoint() {
                    Ok(endpoint) => endpoint,
                    Err(error) => {
                        self.state.message = format!("{error:#}");
                        return Ok(None);
                    }
                },
                Operation::Open(_) => String::new(),
            };
            self.state.busy = true;
            self.state.message.clear();
            self.task.0 = Some(tokio::spawn(async move {
                match operation {
                    Operation::Open(id) => VerifiedConnection::open_detected(store, id).await,
                    Operation::Discover => VerifiedConnection::discover(store, &endpoint).await,
                }
            }));
        }
        if self.task.0.as_ref().is_some_and(|task| task.is_finished()) {
            let result = self.task.0.take().expect("completed connection task").await
                .context("Connection worker stopped").and_then(|result| result);
            match result {
                Ok(verified) => return Ok(Some(verified)),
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

    pub(crate) fn confirm_remove(&mut self) -> Result<()> {
        if let Some(id) = self.pending_remove.take() { self.state.remove(id)?; }
        self.view = View::Servers;
        Ok(())
    }

    pub(crate) fn confirm_open(&mut self) {
        self.state.pending = self.pending_open.take().map(Operation::Open);
    }

    pub(crate) fn discard_edits(&mut self) {
        self.view = View::Servers;
        self.state.editing = None;
    }

    fn perform_action(&mut self, action: Action) -> crate::executor::handler::PageActionResult {
        match self.handle_client_action(action) {
            Ok(result) => result,
            Err(error) => {
                self.state.message = format!("{error:#}");
                crate::executor::handler::PageActionResult::none()
            }
        }
    }

    fn handle_client_action(&mut self, action: Action) -> Result<crate::executor::handler::PageActionResult> {
        use crate::executor::action::AppAction;
        use crate::executor::handler::PageActionResult;
        use crate::ui::DialogPurpose;
        if self.state.busy && action != Action::Quit { return Ok(PageActionResult::none()); }
        match action {
            Action::Add => { self.state.edit(None); self.view = View::Editor; }
            Action::Options => { self.state.message.clear(); self.view = View::Options; }
            Action::Edit => {
                let connection = self.state.selected()?.clone();
                ensure!(!connection.managed, "This server is managed by your administrator");
                self.state.edit(Some(connection));
                self.view = View::Editor;
            }
            Action::Open => {
                let id = self.state.selected()?.id;
                if self.startup {
                    self.state.pending = Some(Operation::Open(id));
                    return Ok(PageActionResult::none());
                }
                if super::selected().ok() == Some(id)
                    && super::endpoint().ok().as_deref() == Some(self.state.selected()?.endpoint.as_str()) {
                    return Ok(PageActionResult::app(AppAction::CloseCurrentBuffer));
                }
                self.pending_open = Some(id);
                return Ok(PageActionResult::app(AppAction::ShowDialog {
                    title: "Switch server?".into(),
                    message: "The current client session and open work will close before connecting to this server.".into(),
                    buttons: vec!["Switch server".into(), "Cancel".into()],
                    purpose: DialogPurpose::ConfirmSwitchConnection,
                }));
            }
            Action::Retry => {
                self.state.reload()?;
                if self.state.selected.is_some() {
                    return self.handle_client_action(Action::Open);
                }
                self.state.pending = match self.state.selected {
                    None if self.state.registry.connections.is_empty() => Some(Operation::Discover),
                    _ => self.state.registry.select_startup()?.map(|c| Operation::Open(c.id)),
                };
            }
            Action::Save(open) => {
                self.state.save()?;
                self.view = View::Servers;
                if open { return self.handle_client_action(Action::Open); }
            }
            Action::Back if self.view == View::Editor && self.state.dirty() => {
                return Ok(PageActionResult::app(AppAction::ShowDialog {
                    title: "Discard server edits?".into(),
                    message: "The edited server has not been saved.".into(),
                    buttons: vec!["Discard".into(), "Keep editing".into()],
                    purpose: DialogPurpose::DiscardConnectionEdits,
                }));
            }
            Action::Back => { self.view = View::Servers; self.state.message.clear(); }
            Action::Remove => {
                let connection = self.state.selected()?;
                let id = connection.id;
                let name = connection.name.clone();
                ensure!(self.startup || super::selected().ok() != Some(id),
                    "Switch to another server before removing the current connection");
                self.pending_remove = Some(id);
                return Ok(PageActionResult::app(AppAction::ShowDialog {
                    title: "Remove server?".into(),
                    message: format!("Remove {name} and its saved sign-in from this device?"),
                    buttons: vec!["Remove".into(), "Cancel".into()],
                    purpose: DialogPurpose::ConfirmRemoveConnection,
                }));
            }
            Action::Default | Action::Automatic | Action::Ask => {
                let selected = if action == Action::Default { Some(self.state.selected()?.id) } else { None };
                self.state.store.update(|registry| {
                    registry.default_connection = selected;
                    registry.startup = if action == Action::Ask { Startup::Ask } else { Startup::DefaultConnection };
                    Ok(())
                })?;
                self.state.reload()?;
                self.state.message = "Startup preference saved.".into();
            }
            Action::Quit => return Ok(PageActionResult::app(if self.startup {
                AppAction::ForceQuit
            } else {
                AppAction::CloseCurrentBuffer
            })),
        }
        Ok(PageActionResult::focus(crate::focus_manager::register_page(self.focus_targets())))
    }
}

impl crate::focus_manager::Focusable for ConnectionPage {
    fn focus_targets(&self) -> Vec<crate::focus_manager::FocusTarget> { self.focus_targets() }
}

impl crate::executor::handler::ActionHandler for ConnectionPage {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &crate::focus_manager::FocusTarget,
        action: &crate::interaction::action::ResolvedAction,
    ) -> Result<crate::executor::handler::PageActionResult> {
        use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
        if matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
            | ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape))) {
            return Ok(self.perform_action(if self.view == View::Servers || self.state.busy {
                Action::Quit
            } else {
                Action::Back
            }));
        }
        if self.state.busy { return Ok(crate::executor::handler::PageActionResult::none()); }
        if matches!(action, crate::interaction::action::ResolvedAction::Intent(tui_pages::InteractionIntent::Select)) {
            if self.view == View::Servers
                && let crate::focus_manager::FocusTarget::SectionItem { section: 0, item } = focus {
                self.state.selected = Some(self.state.registry.connections.get(*item)
                    .context("Server list changed; retry")?.id);
                return Ok(self.perform_action(Action::Open));
            }
        }
        Ok(crate::executor::handler::PageActionResult::unhandled())
    }

    fn handle_button(&mut self, index: usize) -> Result<crate::executor::handler::PageActionResult> {
        let Some((_, action, _)) = buttons(self.view, &self.state).into_iter()
            .find(|(control, _, _)| control.index() == index) else {
            return Ok(crate::executor::handler::PageActionResult::unhandled());
        };
        Ok(self.perform_action(action))
    }
}

impl crate::pages::widgets::PageCanvasWidgets for ConnectionPage {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        _focus: Option<&crate::focus_manager::FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn CanvasFormEditorHost> {
        self.editor_ref(id)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        _focus: Option<&crate::focus_manager::FocusTarget>,
        id: usize,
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
            View::Options => "Server options",
            View::Editor if self.state.editing.is_some() => "Edit server",
            View::Editor => "Add server",
        };
        let block = Pane::new(title).block(theme);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let actions = buttons(self.view, &self.state);
        let columns = if self.view == View::Options { 2 } else { actions.len().max(1) };
        let button_rows = actions.len().div_ceil(columns);
        let message = if self.state.busy { "Checking server…" } else { &self.state.message };
        let rows = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(if message.is_empty() { 0 } else { 3 }),
            Constraint::Length(button_rows as u16 * 3),
        ]).split(inner);

        match self.view {
            View::Servers => {
                let focused_item = match focus.current.as_ref() {
                    Some(FocusTarget::SectionItem { section: 0, item }) => Some(*item),
                    _ => None,
                };
                let selected = focused_item.or_else(|| self.state.registry.connections.iter()
                    .position(|connection| Some(connection.id) == self.state.selected));
                self.server_list.select(selected);
                let text_style = theme.app_bg.patch(theme.text);
                if self.state.registry.connections.is_empty() {
                    frame.render_widget(Paragraph::new("No saved servers. Add a server to get started.")
                        .wrap(Wrap { trim: true }).style(text_style), rows[0]);
                } else {
                    let items = self.state.registry.connections.iter().map(|connection| {
                        ListItem::new(vec![Line::from(connection.name.as_str()),
                            Line::from(connection.endpoint.as_str())])
                    });
                    let list = List::new(items).style(text_style)
                        .highlight_style(if focused_item.is_some() {
                            text_style.patch(theme.focused_item)
                        } else {
                            text_style.add_modifier(Modifier::BOLD)
                        })
                        .highlight_symbol("> ");
                    frame.render_stateful_widget(list, rows[0], &mut self.server_list);
                }
            }
            View::Options => {
                let selected = self.state.selected().map(|connection| format!("{}  {}", connection.name, connection.endpoint))
                    .unwrap_or_else(|_| "No server selected".into());
                let startup = match self.state.registry.startup {
                    Startup::Ask => "Ask me each time".to_string(),
                    Startup::DefaultConnection => self.state.registry.default_connection
                        .and_then(|id| self.state.registry.get(id).ok())
                        .map(|connection| format!("Always open {}", connection.name))
                        .unwrap_or_else(|| "Reopen the last used server".into()),
                };
                frame.render_widget(Paragraph::new(format!("{selected}\nStartup: {startup}"))
                    .wrap(Wrap { trim: true }).style(theme.text), rows[0]);
            }
            View::Editor => {
                if focus.is_on_canvas() {
                    canvas::render_canvas(frame, rows[0], &self.state.editor, &theme.styles);
                } else {
                    canvas::render_canvas_without_cursor(frame, rows[0], &self.state.editor, &theme.styles);
                }
            }
        }
        frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }).style(theme.text), rows[1]);
        let action_rows = Layout::vertical(vec![Constraint::Length(3); button_rows]).split(rows[2]);
        for (actions, row) in actions.chunks(columns).zip(action_rows.iter()) {
            let areas = Layout::horizontal(vec![Constraint::Ratio(1, actions.len() as u32); actions.len()]).split(*row);
            for ((control, _, label), area) in actions.iter().zip(areas.iter()) {
                let label = if *control == Control::Quit && !self.startup { "Return" } else { label };
                render_button(frame, *area, label,
                    focus.is_focused(&FocusTarget::Button(control.index())), theme);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            editing: None,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: String::new(),
        };
        (Fixture(path), state)
    }
    #[test]
    fn framework_focus_can_leave_server_list_and_open_remembered_server() {
        use crate::executor::handler::ActionHandler;
        use crate::focus_manager::{FocusTarget, OverlayKind, OverlayPayload};
        let (_fixture, mut state) = fixture();
        let office = Connection::new("Office".into(), "https://office").unwrap();
        let local = Connection::new("Local".into(), "http://localhost:50051").unwrap();
        let selected = local.id;
        state.selected = Some(office.id);
        state.registry.connections = vec![office, local];
        let mut page = ConnectionPage {
            state, view: View::Servers, task: RunningTask(None), startup: true,
            remember: false, device_label: "Terminal".into(), pending_remove: None,
            pending_open: None, server_list: ListState::default(),
        };
        let mut focus = tui_pages::FocusManager::<OverlayKind, OverlayPayload>::new();
        focus.register_page(page.focus_targets().iter().map(FocusTarget::to_tui).collect());
        focus.next();
        let current = focus.current().map(FocusTarget::from_tui);
        assert_eq!(current, Some(FocusTarget::SectionItem { section: 0, item: 1 }));
        page.remember_selection(current.as_ref());
        focus.next();
        assert_eq!(focus.current(), Some(FocusTarget::Button(Control::Open.index()).to_tui()));
        page.handle_button(Control::Open.index()).unwrap();
        assert_eq!(page.state.pending, Some(Operation::Open(selected)));
        page.state.pending = None;
        page.handle_button(Control::Options.index()).unwrap();
        assert_eq!(page.view, View::Options);
        assert_eq!(page.state.selected, Some(selected));
        page.handle_button(Control::Back.index()).unwrap();
        assert_eq!(page.view, View::Servers);
        assert!(page.state.pending.is_none());
        assert!(page.focus_targets().contains(&FocusTarget::Button(Control::Quit.index())));
        assert!(matches!(page.handle_button(Control::Quit.index()).unwrap().app_action,
            Some(crate::executor::action::AppAction::ForceQuit)));
        page.startup = false;
        assert!(matches!(page.handle_button(Control::Quit.index()).unwrap().app_action,
            Some(crate::executor::action::AppAction::CloseCurrentBuffer)));
        page.state.store.update(|registry| {
            registry.connections = page.state.registry.connections.clone();
            Ok(())
        }).unwrap();
        page.handle_button(Control::Options.index()).unwrap();
        let retry = page.handle_button(Control::Retry.index()).unwrap();
        assert!(matches!(retry.app_action, Some(crate::executor::action::AppAction::ShowDialog {
            purpose: crate::ui::DialogPurpose::ConfirmSwitchConnection, ..
        })));
        assert!(page.state.pending.is_none());
        assert_eq!(page.pending_open, Some(selected));
    }

    #[test]
    fn offline_save_does_not_start_a_connection() {
        let (_fixture, mut state) = fixture();
        state.editor.data_provider_mut().endpoint = "https://offline.example:50051".into();
        state.save().unwrap();
        assert!(state.pending.is_none());
        assert_eq!(state.store.load().unwrap().connections.len(), 1);
        assert_eq!(state.selected().unwrap().endpoint, "https://offline.example:50051");
    }
    #[test]
    fn editing_preserves_trust_and_rejects_concurrent_changes() {
        let (_fixture, mut state) = fixture();
        let mut connection = Connection::new("Office".into(), "https://office").unwrap();
        let identity = Uuid::new_v4();
        connection.server_id = Some(identity);
        let id = connection.id;
        state.store.update(|registry| {
            registry.connections.push(connection.clone());
            Ok(())
        }).unwrap();
        state.edit(Some(connection));
        state.editor.data_provider_mut().name = "Renamed".into();
        state.save().unwrap();
        assert_eq!(state.selected().unwrap().server_id, Some(identity));
        state.edit(Some(state.selected().unwrap().clone()));
        state.store.update(|registry| {
            registry.connections[0].endpoint = "https://new-office".into();
            Ok(())
        }).unwrap();
        assert!(state.save().is_err());
        assert_eq!(state.store.load().unwrap().get(id).unwrap().endpoint, "https://new-office");
    }
    #[test]
    fn managed_connections_have_no_edit_or_remove_controls() {
        let (_fixture, mut state) = fixture();
        let mut connection = Connection::new("Managed".into(), "https://office").unwrap();
        connection.managed = true;
        state.selected = Some(connection.id);
        state.registry.connections.push(connection);
        let controls = buttons(View::Options, &state);
        assert!(!controls.iter().any(|(control, _, _)| matches!(control, Control::Edit | Control::Remove)));
    }
}
