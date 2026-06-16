use crate::buffer::{AppView, BufferState};
use crate::config::binds::Config;
use crate::executor::logic::ActionExecutor;
use crate::focus_manager::{FocusTarget, Focusable, KeyMode, OverlayKind, OverlayPayload};
use crate::interaction::action::{
    KeybindAction, KeybindActionCommand, KeybindDefaults, ResolvedAction,
};
use crate::interaction::actions;
use crate::interaction::command_registry;
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::interaction::routing::handler::{ActionDecider, ActionResolution, PageIdentifier};
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::{Page, Router};
use crate::pages::forms::ReferenceSuggestionResult;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::TerminalCore;
use anyhow::Result;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;
use tui_pages::canvas::{
    CanvasFormEditorHost, CanvasKeyBindings, CanvasTextAreaHost, CanvasWidgetState, DataProvider,
    FormEditor,
};
use tui_pages::{
    ActionContext, ActionOutcome, CommandResolver, CommandResponse, KeyChord, KeybindingConfig,
    ModeId, PageProvider, PageSpec, TuiActionHandler, TuiPages,
};

pub type ClientTuiPages = TuiPages<
    AppView,
    ResolvedAction,
    (),
    ClientPageProvider,
    ClientTuiActionHandler,
    OverlayKind,
    OverlayPayload,
>;

pub struct EventHandler {
    pub tui: ClientTuiPages,
    /// The live canvas modal keybindings (from the `[canvas]` config section),
    /// installed lazily on each form editor — see [`ensure_form_editor_preset`].
    pub canvas_keybindings: CanvasKeyBindings,
    pub navigation_state: NavigationState,
    pub autocomplete_result_sender: mpsc::UnboundedSender<ReferenceSuggestionResult>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<ReferenceSuggestionResult>,
}

impl EventHandler {
    pub fn new(config: &Config) -> Result<Self> {
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();

        // The client's unified `[keybindings.*]` / `[editor]` config is translated
        // into the `[keymap.*]` + `[canvas]` schema tui-pages understands (see
        // `Config::library_keybinding_toml`). We feed that to tui-pages and also
        // derive the canvas modal keybindings from it to install on form editors
        // as they appear.
        let kb_toml = config.library_keybinding_toml()?;
        let canvas_keybindings = KeybindingConfig::from_toml(&kb_toml)
            .and_then(|kb| kb.canvas_profile())
            .map_err(|err| anyhow::anyhow!(err.to_string()))?
            .current()
            .clone();

        let mut tui: ClientTuiPages = TuiPages::builder(AppView::Intro)
            .pages(ClientPageProvider)
            .handler(ClientTuiActionHandler)
            .canvas_defaults()
            .canvas_form_editor(0)
            .canvas_textarea_widget(crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX)
            .input_timeout_ms(400)
            // Built-in fallback keymap; `[keymap.*]` config layers on top of it.
            .input_registry(actions::builtin_defaults())
            .action_registry(actions::action_registry())
            .inherit_keybinding(
                key_mode_id(KeyMode::Command),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandExecute,
                )),
                key_mode_id(KeyMode::General),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Select)),
            )
            .inherit_keybinding(
                key_mode_id(KeyMode::Command),
                ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::ExitCommandMode,
                )),
                key_mode_id(KeyMode::General),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape)),
            )
            .inherit_keybinding(
                key_mode_id(KeyMode::Common),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape)),
                key_mode_id(KeyMode::General),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape)),
            )
            .inherit_keybinding(
                key_mode_id(KeyMode::Picker),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape)),
                key_mode_id(KeyMode::General),
                ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape)),
            )
            .keybindings_toml(&kb_toml)
            .map_err(|err| anyhow::anyhow!(err.to_string()))?
            .build();
        tui.commands = command_registry::build_resolver(config, 400);

        // Surface keybinding conflicts / overrides as warnings (replaces the old
        // `log_binding_conflicts`).
        if let Some(report) = tui.take_keybinding_report() {
            for notice in &report.notices {
                tracing::warn!("keybinding: {}", notice);
            }
        }

        Ok(EventHandler {
            tui,
            canvas_keybindings,
            navigation_state: NavigationState::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }
}

fn key_mode_id(mode: KeyMode) -> ModeId {
    ModeId::borrowed(mode.as_str())
}

pub trait ClientTuiRuntimeState: CanvasWidgetState {
    fn app_state(&self) -> &AppState;
    fn router(&self) -> &Router;
    fn current_focus(&self) -> Option<FocusTarget>;
    fn execute(
        &mut self,
        resolution: ActionResolution,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
    );
    fn resolve_command_action(
        &mut self,
        action: ResolvedAction,
        ctx: &ActionContext<AppView, OverlayKind>,
        commands: &CommandResolver<ResolvedAction>,
    ) -> ResolvedAction;

    fn current_page_id(&self) -> PageIdentifier {
        PageIdentifier::from(&self.router().current_as_view())
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ClientPageProvider;

impl<'a> PageProvider<AppView, ClientTuiState<'a>, OverlayKind> for ClientPageProvider {
    fn page_spec(
        &self,
        view: &AppView,
        state: &ClientTuiState<'a>,
        focus: Option<&tui_pages::FocusTarget<OverlayKind>>,
    ) -> PageSpec<OverlayKind> {
        client_page_spec(view, state, focus)
    }
}

pub struct ClientTuiState<'a> {
    app_state: &'a mut AppState,
    router: &'a mut Router,
    buffer: &'a mut BufferState,
    terminal: &'a mut TerminalCore,
    grpc: &'a mut GrpcClient,
    navigation_state: &'a mut NavigationState,
    config: &'a Config,
    current_focus: Option<FocusTarget>,
    canvas_keybindings: CanvasKeyBindings,
}

impl<'a> ClientTuiState<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app_state: &'a mut AppState,
        router: &'a mut Router,
        buffer: &'a mut BufferState,
        terminal: &'a mut TerminalCore,
        grpc: &'a mut GrpcClient,
        navigation_state: &'a mut NavigationState,
        config: &'a Config,
        current_focus: Option<FocusTarget>,
        canvas_keybindings: CanvasKeyBindings,
    ) -> Self {
        Self {
            app_state,
            router,
            buffer,
            terminal,
            grpc,
            navigation_state,
            config,
            current_focus,
            canvas_keybindings,
        }
    }
}

impl ClientTuiRuntimeState for ClientTuiState<'_> {
    fn app_state(&self) -> &AppState {
        self.app_state
    }

    fn router(&self) -> &Router {
        self.router
    }

    fn current_focus(&self) -> Option<FocusTarget> {
        self.current_focus.clone()
    }

    fn execute(
        &mut self,
        resolution: ActionResolution,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
    ) {
        let mut orchestrator = InputOrchestrator::new(focus);
        ActionExecutor::execute(
            resolution,
            self.app_state,
            &mut orchestrator,
            self.grpc,
            self.router,
            self.buffer,
            self.terminal,
            commands,
            self.navigation_state,
            self.config,
        );
    }

    fn resolve_command_action(
        &mut self,
        action: ResolvedAction,
        ctx: &ActionContext<AppView, OverlayKind>,
        commands: &CommandResolver<ResolvedAction>,
    ) -> ResolvedAction {
        let is_command_execute = matches!(
            action,
            ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CommandExecute
            ))
        );
        let is_command_bar = matches!(
            ctx.focus,
            Some(tui_pages::FocusTarget::Overlay(OverlayKind::CommandBar))
        );
        if !is_command_execute || !is_command_bar {
            return action;
        }

        let cmd = self.app_state().interaction.command_input.text().trim();
        match commands.process(cmd) {
            CommandResponse::Execute(action) => action,
            CommandResponse::Incomplete(_) => ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CommandIncomplete,
            )),
            CommandResponse::Unknown => ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::CommandUnknown,
            )),
            CommandResponse::Empty => ResolvedAction::Keybind(KeybindAction::CommandLine(
                KeybindActionCommand::ExitCommandMode,
            )),
        }
    }
}

/// Ensure a form editor uses the configured editing paradigm (vim/helix/…).
///
/// The key→action pipeline already honours the canvas preset, but each
/// `FormEditor` carries its own modal keybinding engine. We install the
/// `[canvas]` preset plus the user's `[canvas.bindings]` overrides — resolved
/// once by tui-pages and handed to us as [`CanvasKeyBindings`] — the first time
/// an editor is touched (`has_keybindings` guards against re-applying it, which
/// would reset selection state).
fn ensure_form_editor_preset<'a, D>(
    editor: &'a mut FormEditor<D>,
    canvas_keybindings: &CanvasKeyBindings,
) -> &'a mut FormEditor<D>
where
    D: DataProvider,
{
    if !editor.has_keybindings() {
        editor.set_keybindings(canvas_keybindings.clone());
    }
    editor
}

impl CanvasWidgetState for ClientTuiState<'_> {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        if id != 0 {
            return None;
        }

        let focus = self.current_focus();
        if !matches!(
            focus,
            Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
        ) {
            return None;
        }

        let router = &*self.router;
        let app_state = &*self.app_state;
        match &router.current {
            Page::Login(page) => Some(&page.editor),
            Page::Register(page) => Some(&page.editor),
            Page::AddTable(page) => Some(&page.editor),
            Page::AddValidation(page) => Some(&page.editor),
            Page::AddValidationSet(page) => Some(&page.editor),
            Page::AddValidationRule(page) => Some(&page.editor),
            Page::AddLogic(page) if !page.is_script_editor_focus(focus.as_ref()) => {
                Some(&page.editor)
            }
            Page::Import(page) => Some(&page.editor),
            Page::Export(page) => Some(&page.editor),
            Page::Form(path) => app_state
                .editor_for_path_ref(path)
                .map(|editor| editor as &dyn CanvasFormEditorHost),
            _ => None,
        }
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        if id != 0 {
            return None;
        }

        let focus = self.current_focus();
        if !matches!(
            focus,
            Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
        ) {
            return None;
        }

        let canvas_keybindings = &self.canvas_keybindings;
        let router = &mut *self.router;
        let app_state = &mut *self.app_state;
        match &mut router.current {
            Page::Login(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::Register(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::AddTable(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::AddValidation(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::AddValidationSet(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::AddValidationRule(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::AddLogic(page) => {
                // The script editor is a separate TextAreaState reached via a
                // different dispatch path; install its keybindings here too.
                if !page.script_editor.editor().has_keybindings() {
                    page.script_editor
                        .set_keybindings(canvas_keybindings.clone());
                }
                if page.is_script_editor_focus(focus.as_ref()) {
                    None
                } else {
                    Some(ensure_form_editor_preset(
                        &mut page.editor,
                        canvas_keybindings,
                    ))
                }
            }
            Page::Import(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::Export(page) => Some(ensure_form_editor_preset(
                &mut page.editor,
                canvas_keybindings,
            )),
            Page::Form(path) => app_state.editor_for_path(path).map(|editor| {
                ensure_form_editor_preset(editor, canvas_keybindings)
                    as &mut dyn CanvasFormEditorHost
            }),
            _ => None,
        }
    }

    fn canvas_textarea_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        let router = &*self.router;
        match &router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(focus.as_ref()) =>
            {
                Some(&page.script_editor)
            }
            _ => None,
        }
    }

    fn canvas_textarea(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        let canvas_keybindings = &self.canvas_keybindings;
        let router = &mut *self.router;
        match &mut router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(focus.as_ref()) =>
            {
                if !page.script_editor.editor().has_keybindings() {
                    page.script_editor
                        .set_keybindings(canvas_keybindings.clone());
                }
                Some(&mut page.script_editor)
            }
            _ => None,
        }
    }

    fn canvas_textarea_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        let focus = self.current_focus();
        let router = &*self.router;
        match &router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(focus.as_ref()) =>
            {
                Some(&page.script_editor_fullscreen)
            }
            _ => None,
        }
    }

    fn canvas_textarea_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        let focus = self.current_focus();
        let router = &mut *self.router;
        match &mut router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(focus.as_ref()) =>
            {
                Some(&mut page.script_editor_fullscreen)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct ClientTuiActionHandler;

impl<'a> TuiActionHandler<AppView, ResolvedAction, ClientTuiState<'a>, OverlayKind, OverlayPayload>
    for ClientTuiActionHandler
{
    type Error = anyhow::Error;

    fn handle_action(
        &mut self,
        action: ResolvedAction,
        ctx: ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState<'a>,
        focus_manager: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        let action = state.resolve_command_action(action, &ctx, commands);
        let focus = ctx
            .focus
            .map(FocusTarget::from_tui)
            .or_else(|| state.current_focus())
            .unwrap_or(FocusTarget::Button(0));
        let resolution = ActionDecider::resolve(&action, &focus, &state.current_page_id());
        state.execute(resolution, focus_manager, commands);
        Ok(ActionOutcome::none())
    }

    fn handle_text(
        &mut self,
        chord: KeyChord,
        _ctx: ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState<'a>,
        focus_manager: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        state.execute(ActionResolution::Type(chord), focus_manager, commands);
        Ok(ActionOutcome::none())
    }
}

fn client_page_spec(
    _view: &AppView,
    state: &dyn ClientTuiRuntimeState,
    _focus: Option<&tui_pages::FocusTarget<OverlayKind>>,
) -> PageSpec<OverlayKind> {
    let targets = page_focus_targets(state.router(), state.app_state());
    let focus = state.current_focus();
    PageSpec::new()
        .focus(tui_focus_builder(
            targets,
            state.router(),
            state.app_state(),
        ))
        .modes(mode_stack_for_focus(
            focus.as_ref(),
            state.router(),
            state.app_state(),
        ))
        .accepts_text_input(accepts_text_input(
            focus.as_ref(),
            state.router(),
            state.app_state(),
        ))
}

fn tui_focus_builder(
    targets: Vec<FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> tui_pages::PageFocusBuilder<OverlayKind> {
    let mut builder = tui_pages::PageFocusBuilder::new();
    for target in targets {
        match target {
            FocusTarget::Section(section) => {
                let count = section_item_count(router, app_state, section);
                builder = if count > 0 {
                    builder.section_with_items(section, count)
                } else {
                    builder.section(section)
                };
            }
            other => builder = builder.target(other.to_tui()),
        }
    }
    builder
}

fn page_focus_targets(router: &Router, app_state: &AppState) -> Vec<FocusTarget> {
    match &router.current {
        Page::Intro(state) => state.focus_targets(),
        Page::Login(state) => state.focus_targets(),
        Page::Register(state) => state.focus_targets(),
        Page::Admin(state) => state.focus_targets(),
        Page::NonAdmin(state) => state.focus_targets(),
        Page::AddValidation(state) => state.focus_targets(),
        Page::AddValidationSet(state) => state.focus_targets(),
        Page::AddValidationRule(state) => state.focus_targets(),
        Page::AddValidationRulePicker(state) => state.focus_targets(),
        Page::AddLogic(state) => state.focus_targets(),
        Page::AddTable(state) => state.focus_targets(),
        Page::Import(state) => state.focus_targets(),
        Page::Export(state) => state.focus_targets(),
        Page::Form(path) => app_state
            .editor_for_path_ref(path)
            .map(|editor| editor.data_provider().focus_targets())
            .unwrap_or_default(),
    }
}

fn section_item_count(router: &Router, app_state: &AppState, section: usize) -> usize {
    match &router.current {
        Page::Admin(state) => match section {
            0 => state.profiles.len(),
            1 => state.get_table_count(app_state),
            2 => state.get_column_count(),
            _ => 0,
        },
        Page::NonAdmin(state) => match section {
            0 => state.profiles.len(),
            _ => 0,
        },
        Page::AddTable(state) => match section {
            0 => state.column_count(),
            1 => state.link_count(),
            _ => 0,
        },
        Page::AddValidation(state) => match section {
            crate::pages::add_validation::state::ADD_VALIDATION_COLUMNS_SECTION => {
                state.state.table_columns.len()
            }
            crate::pages::add_validation::state::ADD_VALIDATION_LIBRARY_SECTION => {
                state.library_item_count()
            }
            crate::pages::add_validation::state::ADD_VALIDATION_PREVIEW_SECTION => {
                state.selected_preview_rule_item_count()
            }
            _ => 0,
        },
        Page::AddValidationSet(state) => match section {
            crate::pages::add_validation_set::state::ADD_VALIDATION_SET_SETS_SECTION => {
                if state.new_set_draft_active {
                    state.draft_rule_item_count()
                } else {
                    state.library_item_count()
                }
            }
            crate::pages::add_validation_set::state::ADD_VALIDATION_SET_PREVIEW_SECTION => {
                if state.new_set_draft_active {
                    0
                } else {
                    state.selected_preview_rule_item_count()
                }
            }
            _ => 0,
        },
        Page::AddValidationRule(state) => match section {
            crate::pages::add_validation_rule::state::ADD_RULE_GUIDE_SECTION => {
                state.guide.rule_count()
            }
            _ => 0,
        },
        Page::AddValidationRulePicker(state) => match section {
            crate::pages::add_validation_rule_picker::state::RULE_MENU_SECTION => {
                state.state.rule_count()
            }
            _ => 0,
        },
        _ => 0,
    }
}

fn mode_stack_for_focus(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> Vec<ModeId> {
    use crate::focus_manager::target::{KeyMode, ModeHint};

    let hint = focus
        .map(|target| target.mode_hint())
        .unwrap_or(ModeHint::Stack(&[KeyMode::General, KeyMode::Global]));

    match hint {
        ModeHint::Canvas(suffix) => std::iter::once(editor_key_mode(focus, router, app_state))
            .chain(suffix.iter().copied())
            .map(|mode| ModeId::owned(mode.as_str()))
            .collect(),
        ModeHint::Stack(modes) => modes
            .iter()
            .map(|mode| ModeId::owned(mode.as_str()))
            .collect(),
    }
}

fn editor_key_mode(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> crate::focus_manager::KeyMode {
    use crate::focus_manager::KeyMode;
    use tui_pages::canvas::AppMode;

    let mode = match &router.current {
        Page::Login(page) => page.editor.mode(),
        Page::Register(page) => page.editor.mode(),
        Page::AddTable(page) => page.editor.mode(),
        Page::AddValidation(page) => page.editor.mode(),
        Page::AddValidationSet(page) => page.editor.mode(),
        Page::AddValidationRule(page) => page.editor.mode(),
        Page::AddLogic(page) => page.input_mode(focus),
        Page::Import(page) => page.editor.mode(),
        Page::Export(page) => page.editor.mode(),
        Page::Form(path) => app_state
            .editor_for_path_ref(path)
            .map(|editor| editor.mode())
            .unwrap_or(AppMode::Nor),
        _ => AppMode::Nor,
    };

    match mode {
        AppMode::Ins => KeyMode::Ins,
        AppMode::Sel => KeyMode::Sel,
        _ => KeyMode::Nor,
    }
}

fn accepts_text_input(focus: Option<&FocusTarget>, router: &Router, app_state: &AppState) -> bool {
    match focus {
        Some(FocusTarget::CommandBar)
        | Some(FocusTarget::FindFilePalette)
        | Some(FocusTarget::Picker)
        | Some(FocusTarget::SearchPalette) => true,
        Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_)) => {
            matches!(
                editor_key_mode(focus, router, app_state),
                crate::focus_manager::KeyMode::Ins
            )
        }
        _ => false,
    }
}
