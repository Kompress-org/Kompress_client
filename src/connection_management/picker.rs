use anyhow::{Context, Result, ensure};
use komp_app::connection_management::{
    Connection, Registry, Startup, Store, runtime::VerifiedConnection,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};
use tui_pages::canvas::{self, CanvasFormEditorHost, DataProvider, FormEditor};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Servers,
    Details,
    Editor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Add,
    Retry,
    Open,
    Edit,
    Remove,
    Default,
    Automatic,
    Ask,
    Save,
    SaveOpen,
    Back,
    Quit,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Retry,
    Open,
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
        Ok(Self {
            store,
            registry,
            selected: None,
            editing: None,
            editor: FormEditor::new(Fields::default()),
            pending: None,
            busy: false,
            message: "Choose a server to manage.".into(),
        })
    }
    fn reload(&mut self) -> Result<()> {
        self.registry = self.store.load()?;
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
    let mut buttons = match view {
        View::Servers => vec![
            (Control::Add, Action::Add, "Add server"),
            (Control::Retry, Action::Retry, "Retry / detect local server"),
            (Control::Automatic, Action::Automatic, "Reopen last server"),
            (Control::Ask, Action::Ask, "Ask at startup"),
        ],
        View::Details => {
            let mut buttons = vec![
                (Control::Open, Action::Open, "Open"),
                (Control::Default, Action::Default, "Always open at startup"),
            ];
            if state.selected().is_ok_and(|c| !c.managed) {
                buttons.extend([
                    (Control::Edit, Action::Edit, "Edit"),
                    (Control::Remove, Action::Remove, "Remove"),
                ]);
            }
            buttons.push((Control::Back, Action::Back, "Back"));
            buttons
        }
        View::Editor => vec![
            (Control::SaveOpen, Action::Save(true), "Save and open"),
            (Control::Save, Action::Save(false), "Save for later"),
            (Control::Back, Action::Back, "Cancel"),
        ],
    };
    buttons.push((Control::Quit, Action::Quit, "Quit"));
    buttons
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
        let mut view = View::Servers;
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
                        if selected.is_some() { view = View::Details; }
                    }
                }
                Err(error) => state.message = format!("{error:#}"),
            }
        }
        Self {
            state,
            view,
            task: RunningTask(None),
            startup: startup_request.is_some(),
            remember: startup_request.as_ref().is_some_and(|request| request.remember),
            device_label: startup_request.map(|request| request.device_label).unwrap_or_else(|| "Terminal".into()),
            pending_remove: None,
            pending_open: None,
        }
    }

    pub(crate) fn login_options(&self) -> (bool, String) {
        (self.remember, self.device_label.clone())
    }

    pub(crate) fn focus_targets(&self) -> Vec<crate::focus_manager::FocusTarget> {
        use crate::focus_manager::{FocusTarget as ClientFocusTarget, PageFocusBuilder};
        let mut builder = PageFocusBuilder::new();
        if !self.state.busy {
            if self.view == View::Servers && !self.state.registry.connections.is_empty() {
                builder = builder.section(0);
            }
            if self.view == View::Editor {
                builder = builder.canvas_fields(2);
            }
        }
        for (control, _, _) in buttons(self.view, &self.state) {
            builder = builder.target(ClientFocusTarget::Button(control as usize));
        }
        builder.build()
    }

    pub(crate) fn section_len(&self) -> usize {
        if self.view == View::Servers { self.state.registry.connections.len() } else { 0 }
    }

    pub(crate) fn editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        (self.view == View::Editor && id == 0).then_some(&self.state.editor as &dyn CanvasFormEditorHost)
    }

    pub(crate) fn editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        (self.view == View::Editor && id == 0).then_some(&mut self.state.editor as &mut dyn CanvasFormEditorHost)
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
        Ok(())
    }

    pub(crate) fn confirm_open(&mut self) {
        self.state.pending = self.pending_open.take().map(Operation::Open);
    }

    pub(crate) fn discard_edits(&mut self) {
        self.view = View::Servers;
        self.state.editing = None;
    }

    fn handle_client_action(&mut self, action: Action) -> Result<crate::executor::handler::PageActionResult> {
        use crate::buffer::AppView;
        use crate::executor::action::AppAction;
        use crate::executor::handler::PageActionResult;
        use crate::ui::DialogPurpose;
        if self.state.busy && action != Action::Quit { return Ok(PageActionResult::none()); }
        match action {
            Action::Add => { self.state.edit(None); self.view = View::Editor; }
            Action::Edit => {
                let connection = self.state.selected()?.clone();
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
                self.state.pending = match self.state.selected {
                    Some(id) => Some(Operation::Open(id)),
                    None if self.state.registry.connections.is_empty() => Some(Operation::Discover),
                    None => self.state.registry.select_startup()?.map(|c| Operation::Open(c.id)),
                };
            }
            Action::Save(open) => {
                self.state.save()?;
                self.view = View::Details;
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
            Action::Back => self.view = View::Servers,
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
        if matches!(action, crate::interaction::action::ResolvedAction::Intent(tui_pages::InteractionIntent::Select)) {
            if let crate::focus_manager::FocusTarget::SectionItem { section: 0, item } = focus {
                self.state.selected = Some(self.state.registry.connections.get(*item)
                    .context("Server list changed; retry")?.id);
                self.view = View::Details;
                return Ok(crate::executor::handler::PageActionResult::focus(
                    crate::focus_manager::register_page(self.focus_targets())));
            }
        }
        Ok(crate::executor::handler::PageActionResult::unhandled())
    }

    fn handle_button(&mut self, index: usize) -> Result<crate::executor::handler::PageActionResult> {
        let Some((_, action, _)) = buttons(self.view, &self.state).into_iter()
            .find(|(control, _, _)| *control as usize == index) else {
            return Ok(crate::executor::handler::PageActionResult::unhandled());
        };
        self.handle_client_action(action)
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
        &self,
        frame: &mut Frame,
        area: Rect,
        theme: &crate::config::colors::themes::Theme,
        focus: &crate::focus_manager::FocusQuery,
    ) {
        use crate::focus_manager::FocusTarget as ClientFocusTarget;
        let block = Block::default().title(" Connections ").borders(Borders::ALL)
            .border_style(theme.border).style(theme.app_bg);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = Layout::vertical([Constraint::Min(5), Constraint::Length(4), Constraint::Length(1)]).split(inner);
        let columns = Layout::horizontal([Constraint::Percentage(65), Constraint::Percentage(35)]).split(rows[0]);
        match self.view {
            View::Servers => {
                let items: Vec<_> = self.state.registry.connections.iter().map(|connection| {
                    ListItem::new(format!("{}{}\n  {}", connection.name,
                        if self.state.registry.default_connection == Some(connection.id) { " [startup default]" } else { "" },
                        connection.endpoint))
                }).collect();
                let mut selected = ListState::default();
                if let Some(crate::focus_manager::FocusTarget::SectionItem { section: 0, item }) = focus.current.as_ref() {
                    selected.select(Some(*item));
                }
                if items.is_empty() {
                    frame.render_widget(Paragraph::new("No saved servers. Start a local server and retry, or add its address.")
                        .wrap(Wrap { trim: true }).block(Block::default().title("Saved servers").borders(Borders::ALL))
                        .style(theme.text), columns[0]);
                } else {
                    frame.render_stateful_widget(List::new(items).block(Block::default().title("Saved servers").borders(Borders::ALL))
                        .highlight_symbol("> ").highlight_style(theme.active_item), columns[0], &mut selected);
                }
            }
            View::Details => {
                let details = self.state.selected().map(|connection|
                    format!("{}\n{}\n\nOpen starts a fresh client session.", connection.name, connection.endpoint))
                    .unwrap_or_else(|error| error.to_string());
                frame.render_widget(Paragraph::new(details).wrap(Wrap { trim: true })
                    .block(Block::default().title("Server").borders(Borders::ALL)).style(theme.text), columns[0]);
            }
            View::Editor => {
                if focus.is_on_canvas() {
                    canvas::render_canvas(frame, columns[0], &self.state.editor, &theme.styles);
                } else {
                    canvas::render_canvas_without_cursor(frame, columns[0], &self.state.editor, &theme.styles);
                }
            }
        }
        let actions = buttons(self.view, &self.state);
        let height = if usize::from(columns[1].height) >= actions.len() * 3 { 3 } else { 1 };
        let visible = actions.len().min((usize::from(columns[1].height) / height).max(1));
        let focused = actions.iter().position(|(control, _, _)|
            focus.is_focused(&ClientFocusTarget::Button(*control as usize))).unwrap_or(0);
        let offset = focused.saturating_sub(visible - 1);
        let areas = Layout::vertical(vec![Constraint::Length(height as u16); visible]).split(columns[1]);
        for ((control, _, label), area) in actions.iter().skip(offset).take(visible).zip(areas.iter()) {
            let label = if *control == Control::Quit && !self.startup { "Return" } else { label };
            crate::components::render_button(frame, *area, label,
                focus.is_focused(&ClientFocusTarget::Button(*control as usize)), theme);
        }
        frame.render_widget(Paragraph::new(if self.state.busy { "Checking server…" } else { &self.state.message })
            .wrap(Wrap { trim: true }).block(Block::default().title("Status").borders(Borders::ALL))
            .style(theme.text), rows[1]);
        frame.render_widget(Paragraph::new("Tab/arrows: focus · Enter: select · Esc: back").style(theme.muted), rows[2]);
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
        let controls = buttons(View::Details, &state);
        assert!(!controls.iter().any(|(control, _, _)| matches!(control, Control::Edit | Control::Remove)));
    }
}
