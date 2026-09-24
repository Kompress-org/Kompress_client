use std::time::Duration;

use anyhow::{Context, Result, ensure};
use crossterm::event::Event;
use komp_app::connection_management::{
    Connection, Registry, Startup, Store, runtime::VerifiedConnection,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};
use tui_pages::{
    canvas::{self, CanvasFormEditorHost, CanvasWidgetState, DataProvider, FormEditor},
    prelude::*,
};
use uuid::Uuid;

use crate::tui::terminal::TerminalCore;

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
    Select,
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
enum Purpose {
    Remove(Uuid),
    Discard,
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

struct State {
    store: Store,
    registry: Registry,
    selected: Option<Uuid>,
    editing: Option<Connection>,
    editor: FormEditor<Fields>,
    pending: Option<Operation>,
    busy: bool,
    message: String,
}
impl CanvasWidgetState for State {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn CanvasFormEditorHost)
    }
    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        (id == 0).then_some(&mut self.editor as &mut dyn CanvasFormEditorHost)
    }
}
impl State {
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
    fn save(&mut self, open: bool) -> Result<()> {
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
        if open {
            self.pending = Some(Operation::Open(id));
        }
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

struct Application;
impl TuiApplication for Application {
    type View = View;
    type Action = Action;
    type Control = Control;
    type Modal = DialogData<Purpose>;
    type Pages = PageFn<Self, State>;
    type Handler = Handler;
    type Hooks = CanvasHooks;
}
type App = TuiPages<Application>;
struct Handler;
impl TuiActionHandler<Application, State> for Handler {
    type Error = anyhow::Error;
    type Layer = ();
    fn handle_action(
        &mut self,
        action: Action,
        ctx: ActionContext<Application>,
        state: &mut State,
        _runtime: RuntimeContext<'_, Application>,
    ) -> Result<ActionOutcome<Application>> {
        if action == Action::Quit {
            return Ok(ActionOutcome::effect(TuiEffect::Quit));
        }
        if state.busy {
            return Ok(ActionOutcome::none());
        }
        let effect = match action {
            Action::Select => {
                if let Some(FocusTarget::SectionItem { section: 0, item }) = ctx.focus {
                    state.selected = Some(
                        state
                            .registry
                            .connections
                            .get(item)
                            .context("Server list changed; retry")?
                            .id,
                    );
                    TuiEffect::Navigate(View::Details)
                } else {
                    TuiEffect::None
                }
            }
            Action::Add => {
                state.edit(None);
                TuiEffect::Navigate(View::Editor)
            }
            Action::Edit => {
                let connection = state.selected()?.clone();
                ensure!(
                    !connection.managed,
                    "This server is managed by your administrator"
                );
                state.edit(Some(connection));
                TuiEffect::Navigate(View::Editor)
            }
            Action::Open => {
                state.pending = Some(Operation::Open(state.selected()?.id));
                TuiEffect::RefreshPage
            }
            Action::Retry => {
                state.reload()?;
                state.pending = match state.selected {
                    Some(id) => Some(Operation::Open(id)),
                    None if state.registry.connections.is_empty() => Some(Operation::Discover),
                    None => state
                        .registry
                        .select_startup()?
                        .map(|c| Operation::Open(c.id)),
                };
                TuiEffect::RefreshPage
            }
            Action::Save(open) => {
                state.save(open)?;
                TuiEffect::Navigate(View::Details)
            }
            Action::Back if ctx.current_view == View::Editor && state.dirty() => {
                let dialog = DialogData::new(
                    "Discard server edits?",
                    "The saved server has not been changed.",
                    ["Discard", "Keep editing"],
                    Purpose::Discard,
                );
                TuiEffect::Focus(dialog.show_intent())
            }
            Action::Back => TuiEffect::Navigate(View::Servers),
            Action::Remove => {
                let connection = state.selected()?;
                ensure!(
                    !connection.managed,
                    "This server is managed by your administrator"
                );
                let dialog = DialogData::new(
                    "Remove server?",
                    format!(
                        "Remove {} and its saved sign-in from this device?",
                        connection.name
                    ),
                    ["Remove", "Cancel"],
                    Purpose::Remove(connection.id),
                );
                TuiEffect::Focus(dialog.show_intent())
            }
            Action::Default | Action::Automatic | Action::Ask => {
                let selected = if action == Action::Default {
                    Some(state.selected()?.id)
                } else {
                    None
                };
                state.store.update(|registry| {
                    registry.default_connection = selected;
                    registry.startup = if action == Action::Ask {
                        Startup::Ask
                    } else {
                        Startup::DefaultConnection
                    };
                    Ok(())
                })?;
                state.reload()?;
                state.message = "Startup preference saved.".into();
                TuiEffect::RefreshPage
            }
            Action::Quit => unreachable!(),
        };
        Ok(ActionOutcome::effect(effect))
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
fn page(
    view: &View,
    state: &State,
    _focus: Option<&FocusTarget<Control>>,
) -> PageSpec<Application> {
    let mut page = PageSpec::new();
    if !state.busy {
        if *view == View::Servers && !state.registry.connections.is_empty() {
            page = page.focus(
                PageFocusBuilder::new().section_with_items(0, state.registry.connections.len()),
            );
        }
        if *view == View::Editor {
            page = page
                .focus(PageFocusBuilder::new().canvas_fields(2))
                .canvas_editor(&state.editor);
        }
    }
    for (control, action, _) in buttons(*view, state) {
        page = page.button(control, action);
    }
    page
}
fn render(frame: &mut Frame, app: &App, state: &State) {
    let area = frame.area();
    let rows = Layout::vertical([
        Constraint::Min(6),
        Constraint::Length(6),
        Constraint::Length(1),
    ])
    .split(area);
    let columns =
        Layout::horizontal([Constraint::Percentage(65), Constraint::Percentage(35)]).split(rows[0]);
    match app.current_view() {
        View::Servers => {
            let items: Vec<_> = state
                .registry
                .connections
                .iter()
                .map(|c| {
                    ListItem::new(format!(
                        "{}{}\n  {}",
                        c.name,
                        if state.registry.default_connection == Some(c.id) {
                            " [startup default]"
                        } else {
                            ""
                        },
                        c.endpoint
                    ))
                })
                .collect();
            let mut selected = ListState::default();
            if let Some(FocusTarget::SectionItem { section: 0, item }) = app.focus.current() {
                selected.select(Some(item));
            }
            if items.is_empty() {
                frame.render_widget(
                    Paragraph::new(
                        "No saved servers. Start a local server and retry, or add its address.",
                    )
                    .wrap(Wrap { trim: true })
                    .block(Block::default().title("Connections").borders(Borders::ALL)),
                    columns[0],
                );
            } else {
                frame.render_stateful_widget(
                    List::new(items)
                        .block(Block::default().title("Connections").borders(Borders::ALL))
                        .highlight_symbol("> ")
                        .highlight_style(Style::default().add_modifier(Modifier::REVERSED)),
                    columns[0],
                    &mut selected,
                );
            }
        }
        View::Details => {
            let text = state
                .selected()
                .map(|c| {
                    format!(
                        "{}\n{}\n\n{}\n\nOpen verifies the server before continuing to sign-in.",
                        c.name,
                        c.endpoint,
                        if c.managed { "Managed" } else { "" }
                    )
                })
                .unwrap_or_else(|e| e.to_string());
            frame.render_widget(
                Paragraph::new(text)
                    .wrap(Wrap { trim: true })
                    .block(Block::default().title("Server").borders(Borders::ALL)),
                columns[0],
            );
        }
        View::Editor => {
            let fields =
                Layout::vertical([Constraint::Min(6), Constraint::Length(3)]).split(columns[0]);
            canvas::render_canvas_with_suggestions_default(frame, area, fields[0], &state.editor);
            frame.render_widget(Paragraph::new("Remote servers require HTTPS; local servers can use http://localhost:50051.").wrap(Wrap { trim: true }), fields[1]);
        }
    }
    let actions = buttons(*app.current_view(), state);
    let height = if usize::from(columns[1].height) >= actions.len() * 3 {
        3
    } else {
        1
    };
    let visible = (usize::from(columns[1].height) / height).max(1);
    let focused = actions
        .iter()
        .position(|(control, _, _)| app.is_focused(*control))
        .unwrap_or(0);
    let offset = focused.saturating_sub(visible - 1);
    let visible_actions: Vec<_> = actions.iter().skip(offset).take(visible).collect();
    let button_rows = Layout::vertical(vec![
        Constraint::Length(height as u16);
        visible_actions.len()
    ])
    .split(columns[1]);
    for ((control, _, label), area) in visible_actions.into_iter().zip(button_rows.iter()) {
        render_button(frame, *area, label, app.is_focused(*control));
    }
    frame.render_widget(
        Paragraph::new(if state.busy {
            "Checking server… You can quit while the check is running."
        } else {
            &state.message
        })
        .wrap(Wrap { trim: true })
        .block(Block::default().title("Status").borders(Borders::ALL)),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new("Tab/arrows: focus · Enter: select · Esc: leave field/list · Ctrl+C: quit"),
        rows[2],
    );
    if let Some(data) = dialog::current_dialog(&app.focus) {
        render_dialog(
            frame,
            area,
            data,
            dialog::active_button(&app.focus).unwrap_or(0),
            &DialogTheme::default(),
        );
    }
}
fn render_button(frame: &mut Frame, area: Rect, label: &str, focused: bool) {
    let style = if focused {
        Style::default().add_modifier(Modifier::REVERSED)
    } else {
        Style::default()
    };
    let button = Paragraph::new(label).style(style);
    frame.render_widget(
        if area.height >= 3 {
            button.block(Block::default().borders(Borders::ALL))
        } else {
            button
        },
        area,
    );
}

fn build(view: View, state: &State) -> App {
    let mut app = App::builder(view, page, Handler)
        .canvas_form_editor(0)
        .on_navigation(NavigationAction::Activate, Action::Select)
        .vim_defaults()
        .build();
    app.refresh_page(state);
    app
}

struct RunningTask(Option<tokio::task::JoinHandle<Result<VerifiedConnection>>>);
impl Drop for RunningTask {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}

pub(super) async fn choose(
    store: Store,
    explicit: Option<Uuid>,
    endpoint: String,
    choose_manually: bool,
) -> Result<Option<VerifiedConnection>> {
    let registry = store.load()?;
    let selected = match explicit {
        Some(id) => Some(registry.get(id)?.id),
        None => registry.select_startup()?.map(|c| c.id),
    };
    let pending = if choose_manually {
        None
    } else {
        selected.map(Operation::Open).or_else(|| {
            registry
                .connections
                .is_empty()
                .then_some(Operation::Discover)
        })
    };
    let mut state = State {
        store,
        registry,
        selected,
        editing: None,
        editor: FormEditor::new(Fields::default()),
        pending,
        busy: false,
        message:
            "Choose a server and open it. Your account and company are selected after connecting."
                .into(),
    };
    let mut app = build(
        if selected.is_some() && !choose_manually {
            View::Details
        } else {
            View::Servers
        },
        &state,
    );
    let mut terminal = TerminalCore::new()?;
    let mut task = RunningTask(None);
    let mut redraw = true;
    loop {
        if let Some(operation) = state.pending.take() {
            let store = state.store.clone();
            let endpoint = endpoint.clone();
            state.busy = true;
            state.message.clear();
            task.0 = Some(tokio::spawn(async move {
                match operation {
                    Operation::Open(id) => VerifiedConnection::open_detected(store, id).await,
                    Operation::Discover => VerifiedConnection::discover(store, &endpoint).await,
                }
            }));
            redraw = true;
        }
        if task.0.as_ref().is_some_and(|task| task.is_finished()) {
            let result = task
                .0
                .take()
                .expect("completed connection task")
                .await
                .context("Connection worker stopped")
                .and_then(|result| result);
            match result {
                Ok(verified) => return Ok(Some(verified)),
                Err(error) => {
                    state.busy = false;
                    state.message = format!("{error:#}");
                    if let Err(error) = state.reload() {
                        state.message.push_str(&format!("\n{error:#}"));
                    }
                    redraw = true;
                }
            }
        }
        if redraw {
            app.refresh_page(&state);
            terminal.draw(|frame| render(frame, &app, &state))?;
            redraw = false;
        }
        if !terminal.poll_event(Duration::from_millis(25))? {
            continue;
        }
        let event = terminal.read_event()?;
        if let Event::Key(key) = &event {
            match dialog::handle_key(&mut app.focus, *key) {
                DialogKey::Consumed => {
                    redraw = true;
                    continue;
                }
                DialogKey::Resolved(DialogResult::Selected {
                    purpose: Some(purpose),
                    index: 0,
                }) => {
                    let result = match purpose {
                        Purpose::Remove(id) => state.remove(id),
                        Purpose::Discard => Ok(()),
                    };
                    match result {
                        Ok(()) => {
                            app.apply_effect(TuiEffect::Navigate(View::Servers), &state);
                        }
                        Err(error) => state.message = format!("{error:#}"),
                    }
                    redraw = true;
                    continue;
                }
                DialogKey::Resolved(_) => {
                    redraw = true;
                    continue;
                }
                DialogKey::Ignored => {}
            }
        }
        match app.handle_event(event, &mut state) {
            Ok(output) if output.quit_requested => {
                if let Some(task) = task.0.take() {
                    task.abort();
                    let _ = task.await;
                }
                return Ok(None);
            }
            Ok(_) => {}
            Err(tui_pages::TuiPagesError::Handler(error)) => state.message = format!("{error:#}"),
        }
        redraw = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use std::path::PathBuf;

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> (Fixture, State) {
        let path = std::env::temp_dir().join(format!("komp-connection-picker-{}", Uuid::new_v4()));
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
    fn press(app: &mut App, state: &mut State, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE), state)
            .unwrap();
    }
    #[test]
    fn picker_selection_uses_framework_section_navigation() {
        let (_fixture, mut state) = fixture();
        let connection =
            Connection::new("Office".into(), "https://office").unwrap();
        let id = connection.id;
        state.registry.connections.push(connection);
        let mut app = build(View::Servers, &state);
        press(&mut app, &mut state, KeyCode::Enter);
        if *app.current_view() == View::Servers {
            press(&mut app, &mut state, KeyCode::Enter);
        }
        assert_eq!(*app.current_view(), View::Details);
        assert_eq!(state.selected, Some(id));
        assert!(state.pending.is_none());
        press(&mut app, &mut state, KeyCode::Enter);
        assert_eq!(state.pending, Some(Operation::Open(id)));
    }
    #[test]
    fn offline_save_uses_canvas_values_and_does_not_start_a_connection() {
        let (_fixture, mut state) = fixture();
        state.editor.set_mode(canvas::AppMode::Ins);
        let mut app = build(View::Editor, &state);
        app.handle_event(
            Event::Paste("https://offline.example:50051".into()),
            &mut state,
        )
        .unwrap();
        assert_eq!(
            state.editor.data_provider().endpoint,
            "https://offline.example:50051"
        );
        state.save(false).unwrap();
        assert!(state.pending.is_none());
        assert_eq!(state.store.load().unwrap().connections.len(), 1);
        assert_eq!(
            state.selected().unwrap().endpoint,
            "https://offline.example:50051"
        );
    }
    #[test]
    fn editing_preserves_trust_and_concurrent_edits_are_rejected() {
        let (_fixture, mut state) = fixture();
        let mut connection =
            Connection::new("Office".into(), "https://office").unwrap();
        let identity = Uuid::new_v4();
        connection.server_id = Some(identity);
        let id = connection.id;
        state
            .store
            .update(|registry| {
                registry.connections.push(connection.clone());
                Ok(())
            })
            .unwrap();
        state.edit(Some(connection));
        state.editor.data_provider_mut().name = "Renamed".into();
        state.save(false).unwrap();
        assert_eq!(state.selected().unwrap().server_id, Some(identity));
        state.edit(Some(state.selected().unwrap().clone()));
        state
            .store
            .update(|registry| {
                registry.connections[0].endpoint = "https://new-office".into();
                Ok(())
            })
            .unwrap();
        assert!(state.save(false).is_err());
        assert_eq!(
            state.store.load().unwrap().get(id).unwrap().endpoint,
            "https://new-office"
        );
    }
    #[test]
    fn busy_picker_does_not_route_text_into_the_editor() {
        let (_fixture, mut state) = fixture();
        state.busy = true;
        state.editor.set_mode(canvas::AppMode::Ins);
        let mut app = build(View::Editor, &state);
        app.handle_event(
            Event::Paste("https://unexpected.example".into()),
            &mut state,
        )
        .unwrap();
        assert!(state.editor.data_provider().endpoint.is_empty());
        assert!(state.pending.is_none());
    }
    #[test]
    fn managed_connections_have_no_edit_or_remove_controls() {
        let (_fixture, mut state) = fixture();
        let mut connection =
            Connection::new("Managed".into(), "https://office").unwrap();
        connection.managed = true;
        state.selected = Some(connection.id);
        state.registry.connections.push(connection);
        let controls = buttons(View::Details, &state);
        assert!(
            !controls
                .iter()
                .any(|(control, _, _)| matches!(control, Control::Edit | Control::Remove))
        );
    }
}
