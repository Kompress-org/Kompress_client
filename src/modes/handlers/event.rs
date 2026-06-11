use crate::buffer::{AppView, BufferState};
use crate::config::binds::Config;
use crate::executor::logic::ActionExecutor;
use crate::focus_manager::{FocusManagerExt, FocusTarget, Focusable, OverlayKind, OverlayPayload};
use crate::interaction::action::{KeybindAction, KeybindActionCommand, ResolvedAction};
use crate::interaction::command_registry;
use crate::interaction::input_registry;
use crate::interaction::orchestrator::logic::InputOrchestrator;
use crate::interaction::routing::handler::{ActionDecider, ActionResolution, PageIdentifier};
use crate::modes::general::command_navigation::NavigationState;
use crate::navigation::{Page, Router};
use crate::pages::forms::ReferenceSuggestionResult;
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::tui::terminal::TerminalCore;
use anyhow::Result;
use std::ptr::NonNull;
use tokio::sync::mpsc;
use tokio::sync::mpsc::unbounded_channel;
use tui_pages::canvas::{
    CanvasFormEditorHost, CanvasTextAreaHost, CanvasWidgetState,
    DataProvider, FormEditor,
};
use tui_pages::{
    ActionContext, ActionOutcome, CommandResolver, CommandResponse, KeyChord, ModeId, PageSpec,
    TuiActionHandler, TuiApp, TuiPages,
};

pub type ClientTuiPages =
    TuiApp<AppView, ResolvedAction, ClientTuiState, ClientTuiActionHandler, OverlayKind, OverlayPayload>;

pub struct EventHandler {
    pub tui: ClientTuiPages,
    pub navigation_state: NavigationState,
    pub autocomplete_result_sender: mpsc::UnboundedSender<ReferenceSuggestionResult>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<ReferenceSuggestionResult>,
}

impl EventHandler {
    pub fn new(config: &Config) -> Result<Self> {
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();
        let mut tui = TuiPages::builder(AppView::Intro)
            .page_fn(client_page_spec)
            .handler(ClientTuiActionHandler)
            .canvas_defaults()
            .canvas_form_editor_with_preset(0, config.editor.keybinding_mode.canvas_preset())
            .canvas_textarea_widget_with_preset(
                crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX,
                config.editor.keybinding_mode.canvas_preset(),
            )
            .build();
        tui.input = input_registry::build_pipeline(config, 400);
        tui.commands = command_registry::build_resolver(config, 400);
        input_registry::log_binding_conflicts(config);
        Ok(EventHandler {
            tui,
            navigation_state: NavigationState::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }

}

pub struct ClientTuiState {
    app_state: NonNull<AppState>,
    router: NonNull<Router>,
    buffer: NonNull<BufferState>,
    terminal: NonNull<TerminalCore>,
    grpc: NonNull<GrpcClient>,
    navigation_state: NonNull<NavigationState>,
    commands: NonNull<CommandResolver<ResolvedAction>>,
    focus: NonNull<tui_pages::FocusManager<OverlayKind, OverlayPayload>>,
    config: *const Config,
}

impl ClientTuiState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        app_state: &mut AppState,
        router: &mut Router,
        buffer: &mut BufferState,
        terminal: &mut TerminalCore,
        grpc: &mut GrpcClient,
        navigation_state: &mut NavigationState,
        commands: &mut CommandResolver<ResolvedAction>,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        config: &Config,
    ) -> Self {
        Self {
            app_state: NonNull::from(app_state),
            router: NonNull::from(router),
            buffer: NonNull::from(buffer),
            terminal: NonNull::from(terminal),
            grpc: NonNull::from(grpc),
            navigation_state: NonNull::from(navigation_state),
            commands: NonNull::from(commands),
            focus: NonNull::from(focus),
            config,
        }
    }

    fn app_state(&self) -> &AppState {
        unsafe { self.app_state.as_ref() }
    }

    fn router(&self) -> &Router {
        unsafe { self.router.as_ref() }
    }

    fn current_focus(&self) -> Option<FocusTarget> {
        unsafe { self.focus.as_ref().current_target() }
    }

    fn current_page_id(&self) -> PageIdentifier {
        PageIdentifier::from(&self.router().current_as_view())
    }

    fn execute(&mut self, resolution: ActionResolution) {
        let app_state = unsafe { self.app_state.as_mut() };
        let router = unsafe { self.router.as_mut() };
        let buffer = unsafe { self.buffer.as_mut() };
        let terminal = unsafe { self.terminal.as_mut() };
        let grpc = unsafe { self.grpc.as_mut() };
        let navigation_state = unsafe { self.navigation_state.as_mut() };
        let commands = unsafe { self.commands.as_mut() };
        let focus = unsafe { self.focus.as_mut() };
        let config = unsafe { &*self.config };

        let mut orchestrator = InputOrchestrator::new(focus);
        ActionExecutor::execute(
            resolution,
            app_state,
            &mut orchestrator,
            grpc,
            router,
            buffer,
            terminal,
            commands,
            navigation_state,
            config,
        );
    }

    fn resolve_command_action(
        &mut self,
        action: ResolvedAction,
        ctx: &ActionContext<AppView, OverlayKind>,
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
        match unsafe { self.commands.as_ref() }.process(cmd) {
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
/// The key→action pipeline already honours `keybinding_mode`, but each
/// `FormEditor` carries its own modal keybinding engine. We install the
/// configured preset *plus the user's `[keybindings.nor/ins/sel]` overrides*
/// once per editor instance (`has_keybindings` guards against re-applying it,
/// which would reset selection state).
fn ensure_form_editor_preset<'a, D>(
    editor: &'a mut FormEditor<D>,
    config: &Config,
) -> &'a mut FormEditor<D>
where
    D: DataProvider,
{
    if !editor.has_keybindings() {
        editor.set_keybindings(input_registry::build_canvas_keybindings(config));
    }
    editor
}

impl CanvasWidgetState for ClientTuiState {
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

        let router = unsafe { self.router.as_ref() };
        let app_state = unsafe { self.app_state.as_ref() };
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
            Page::ImportExport(page) => Some(&page.editor),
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

        let config = unsafe { &*self.config };
        let router = unsafe { self.router.as_mut() };
        let app_state = unsafe { self.app_state.as_mut() };
        match &mut router.current {
            Page::Login(page) => Some(ensure_form_editor_preset(&mut page.editor, config)),
            Page::Register(page) => Some(ensure_form_editor_preset(&mut page.editor, config)),
            Page::AddTable(page) => Some(ensure_form_editor_preset(&mut page.editor, config)),
            Page::AddValidation(page) => Some(ensure_form_editor_preset(&mut page.editor, config)),
            Page::AddValidationSet(page) => {
                Some(ensure_form_editor_preset(&mut page.editor, config))
            }
            Page::AddValidationRule(page) => {
                Some(ensure_form_editor_preset(&mut page.editor, config))
            }
            Page::AddLogic(page) => {
                // The script editor is a separate TextAreaState reached via a
                // different dispatch path; install its keybindings here too.
                if !page.script_editor.editor().has_keybindings() {
                    page.script_editor
                        .set_keybindings(input_registry::build_canvas_keybindings(config));
                }
                if page.is_script_editor_focus(focus.as_ref()) {
                    None
                } else {
                    Some(ensure_form_editor_preset(&mut page.editor, config))
                }
            }
            Page::ImportExport(page) => Some(ensure_form_editor_preset(&mut page.editor, config)),
            Page::Form(path) => app_state.editor_for_path(path).map(|editor| {
                ensure_form_editor_preset(editor, config) as &mut dyn CanvasFormEditorHost
            }),
            _ => None,
        }
    }

    fn canvas_textarea_ref(
        &self,
        focus_index: usize,
    ) -> Option<&dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        let router = unsafe { self.router.as_ref() };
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

    fn canvas_textarea(
        &mut self,
        focus_index: usize,
    ) -> Option<&mut dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        let config = unsafe { &*self.config };
        let router = unsafe { self.router.as_mut() };
        match &mut router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(focus.as_ref()) =>
            {
                if !page.script_editor.editor().has_keybindings() {
                    page.script_editor
                        .set_keybindings(input_registry::build_canvas_keybindings(config));
                }
                Some(&mut page.script_editor)
            }
            _ => None,
        }
    }

    fn canvas_textarea_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        let focus = self.current_focus();
        let router = unsafe { self.router.as_ref() };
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
        let router = unsafe { self.router.as_mut() };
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

impl TuiActionHandler<AppView, ResolvedAction, ClientTuiState, OverlayKind, OverlayPayload>
    for ClientTuiActionHandler
{
    type Error = anyhow::Error;

    fn handle_action(
        &mut self,
        action: ResolvedAction,
        ctx: ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        let action = state.resolve_command_action(action, &ctx);
        let focus = ctx
            .focus
            .map(FocusTarget::from_tui)
            .or_else(|| state.current_focus())
            .unwrap_or(FocusTarget::Button(0));
        let resolution = ActionDecider::resolve(&action, &focus, &state.current_page_id());
        state.execute(resolution);
        Ok(ActionOutcome::none())
    }

    fn handle_text(
        &mut self,
        chord: KeyChord,
        _ctx: ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        state.execute(ActionResolution::Type(chord));
        Ok(ActionOutcome::none())
    }
}

fn client_page_spec(
    _view: &AppView,
    state: &ClientTuiState,
    _focus: Option<&tui_pages::FocusTarget<OverlayKind>>,
) -> PageSpec<OverlayKind> {
    let targets = page_focus_targets(state.router(), state.app_state());
    let focus = state.current_focus();
    PageSpec::new()
        .focus(tui_focus_builder(targets, state.router(), state.app_state()))
        .modes(mode_stack_for_focus(focus.as_ref(), state.router(), state.app_state()))
        .accepts_text_input(accepts_text_input(focus.as_ref(), state.router(), state.app_state()))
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
        Page::ImportExport(state) => state.focus_targets(),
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
        Page::ImportExport(page) => page.editor.mode(),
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
