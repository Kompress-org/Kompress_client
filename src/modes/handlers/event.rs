use crate::buffer::{AppView, BufferState};
use crate::bottom_panel::commands::{
    CommandExecutionContext, CommandExecutionResult, execute as execute_contextual_command,
};
use crate::config::binds::Config;
use crate::executor::canvas_widgets::{
    ActiveCanvasWidgets, canvas_form_editor_ref, canvas_textarea_ref, canvas_textinput_entered_ref,
    canvas_textinput_ref,
};
use crate::executor::logic::{ActionExecutor, ClientActionLayer};
use crate::focus_manager::{FocusTarget, Focusable, KeyMode, OverlayKind, OverlayPayload};
use crate::interaction::action::{
    KeybindAction, KeybindActionCommand, ResolvedAction,
};
use crate::interaction::actions;
use crate::interaction::command_registry;
use crate::interaction::input_context;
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
    CanvasFormEditorHost, CanvasTextAreaHost, CanvasTextInputHost, CanvasWidgetState,
};
use tui_pages::{
    ActionContext, ActionOutcome, ActionRouting, CanvasHooks, CommandResolver, CommandResponse,
    KeyChord, ModeId, PageProvider, PageSpec, RuntimeContext, TuiActionHandler, TuiPages,
};

pub type ClientTuiPages = TuiPages<
    AppView,
    ResolvedAction,
    ClientPageProvider,
    ClientTuiActionHandler,
    OverlayKind,
    OverlayPayload,
    CanvasHooks,
>;

pub struct EventHandler {
    pub tui: ClientTuiPages,
    pub navigation_state: NavigationState,
    pub autocomplete_result_sender: mpsc::UnboundedSender<ReferenceSuggestionResult>,
    pub autocomplete_result_receiver: mpsc::UnboundedReceiver<ReferenceSuggestionResult>,
}

impl EventHandler {
    pub fn new(config: &Config, action_macros_toml: &str) -> Result<Self> {
        let (autocomplete_tx, autocomplete_rx) = unbounded_channel();

        // komp-app parses the application's keybindings; the client supplies
        // the TUI-only canvas preset before handing structured data to tui-pages.
        let keybinding_config = config.keybinding_config()?;

        let mut tui: ClientTuiPages = TuiPages::builder(AppView::Intro)
            .pages(ClientPageProvider)
            .handler(ClientTuiActionHandler::default())
            .canvas_defaults()
            .canvas_form_editor(0)
            .canvas_textinput_widget(0)
            .canvas_textarea_widget(crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX)
            // Built-in fallback keymap; `[keymap.*]` config layers on top of it.
            .input_registry(actions::builtin_defaults())
            .action_registry(actions::action_registry())
            .action_macros_toml(action_macros_toml)
            .map_err(anyhow::Error::new)?
            .inherit_keybinding(
                key_mode_id(KeyMode::Common),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
                key_mode_id(KeyMode::General),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
            )
            .inherit_keybinding(
                key_mode_id(KeyMode::Picker),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
                key_mode_id(KeyMode::General),
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit),
            )
            .keybindings_config(keybinding_config)
            .map_err(anyhow::Error::new)?
            .build();
        tui.commands = command_registry::build_resolver(config, 400);

        // Surface keybinding conflicts / overrides as warnings (replaces the old
        // `log_binding_conflicts`).
        if let Some(report) = tui.take_keybinding_report() {
            for notice in report.notices() {
                tracing::warn!("keybinding: {notice}");
            }
        }

        Ok(EventHandler {
            tui,
            navigation_state: NavigationState::new(),
            autocomplete_result_sender: autocomplete_tx,
            autocomplete_result_receiver: autocomplete_rx,
        })
    }
}

fn key_mode_id(mode: KeyMode) -> ModeId {
    ModeId::borrowed(mode.as_str())
}

pub(crate) trait ClientTuiRuntimeState: CanvasWidgetState {
    fn app_state(&self) -> &AppState;
    fn router(&self) -> &Router;
    fn current_focus(&self) -> Option<FocusTarget>;
    fn execute_layer(
        &mut self,
        layer: ClientActionLayer,
        resolution: &ActionResolution,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
        action_ticket: tui_pages::ActionTicket,
    ) -> (ActionRouting, tui_pages::ActionExecution);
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

impl<'a> PageProvider<AppView, ActiveCanvasWidgets<'a>, OverlayKind> for ClientPageProvider {
    fn page_spec(
        &self,
        view: &AppView,
        state: &ActiveCanvasWidgets<'a>,
        focus: Option<&tui_pages::FocusTarget<OverlayKind>>,
    ) -> PageSpec<OverlayKind> {
        let _ = view;
        let _ = focus;
        let targets = page_focus_targets(state.router, state.state);
        PageSpec::new()
            .focus(tui_focus_builder(targets, state.router, state.state))
            .modes(mode_stack_for_focus(
                state.focus.as_ref(),
                state.router,
                state.state,
            ))
            .accepts_text_input(accepts_text_input(
                state.focus.as_ref(),
                state.router,
                state.state,
            ))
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
    prepared_resolution: Option<ActionResolution>,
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
            prepared_resolution: None,
        }
    }

    fn prepare_resolution(
        &mut self,
        action: &ResolvedAction,
        ctx: &ActionContext<AppView, OverlayKind>,
        focus_manager: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
    ) -> ActionResolution {
        let action = self.resolve_command_action(action.clone(), ctx, commands);
        let focus = self
            .current_focus()
            .or_else(|| ctx.focus.clone().map(FocusTarget::from_tui))
            .unwrap_or(FocusTarget::Button(0));
        let resolution = ActionDecider::resolve(&action, &focus, &self.current_page_id());

        if matches!(focus, FocusTarget::CommandBar) {
            let should_close = match &resolution {
                ActionResolution::GlobalLogic(ResolvedAction::Keybind(kb))
                | ActionResolution::PageLogic {
                    action: ResolvedAction::Keybind(kb),
                    ..
                } => !matches!(kb, KeybindAction::CommandLine(_)),
                _ => false,
            };
            if should_close {
                crate::bottom_panel::handler::CommandHandler::close(
                    Some(&focus),
                    self.app_state,
                    focus_manager,
                    commands,
                    self.navigation_state,
                );
            }
        }

        self.prepared_resolution = Some(resolution.clone());
        resolution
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

    fn execute_layer(
        &mut self,
        layer: ClientActionLayer,
        resolution: &ActionResolution,
        focus: &mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
        commands: &mut CommandResolver<ResolvedAction>,
        action_ticket: tui_pages::ActionTicket,
    ) -> (ActionRouting, tui_pages::ActionExecution) {
        ActionExecutor::execute_layer(
            layer,
            resolution,
            self.app_state,
            focus,
            self.grpc,
            self.router,
            self.buffer,
            self.terminal,
            commands,
            self.navigation_state,
            self.config,
            action_ticket,
        )
    }

    fn resolve_command_action(
        &mut self,
        action: ResolvedAction,
        ctx: &ActionContext<AppView, OverlayKind>,
        commands: &CommandResolver<ResolvedAction>,
    ) -> ResolvedAction {
        let is_command_execute =
            matches!(action, ResolvedAction::Intent(tui_pages::InteractionIntent::Select));
        let is_command_bar = matches!(
            ctx.focus,
            Some(tui_pages::FocusTarget::Overlay(OverlayKind::CommandBar))
        );
        if !is_command_execute || !is_command_bar {
            return action;
        }

        let cmd = self.app_state.interaction.command_input.submit();
        let mut context = CommandExecutionContext {
            state: self.app_state,
            grpc: self.grpc,
            current_page: &self.router.current,
        };
        match execute_contextual_command(&cmd, &mut context) {
            CommandExecutionResult::Incomplete => ResolvedAction::Keybind(
                KeybindAction::CommandLine(KeybindActionCommand::CommandIncomplete),
            ),
            CommandExecutionResult::Handled => {
                ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
            }
            CommandExecutionResult::Action(action) => action,
            CommandExecutionResult::NotHandled => match commands.process(&cmd) {
                CommandResponse::Execute(action) => action,
                CommandResponse::Incomplete(_) => ResolvedAction::Keybind(
                    KeybindAction::CommandLine(KeybindActionCommand::CommandIncomplete),
                ),
                CommandResponse::Unknown => ResolvedAction::Keybind(KeybindAction::CommandLine(
                    KeybindActionCommand::CommandUnknown,
                )),
                CommandResponse::Empty => {
                    ResolvedAction::Intent(tui_pages::InteractionIntent::Exit)
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientTuiActionHandler, EventHandler};
    use crate::executor::logic::ClientActionLayer;

    #[test]
    fn client_action_layers_keep_specific_owners_before_general_fallbacks() {
        assert_eq!(
            ClientTuiActionHandler::layers(),
            &[
                ClientActionLayer::Canvas,
                ClientActionLayer::CommandBar,
                ClientActionLayer::FindFile,
                ClientActionLayer::Picker,
                ClientActionLayer::Page,
                ClientActionLayer::Intro,
                ClientActionLayer::Focus,
                ClientActionLayer::Application,
            ]
        );
    }

    #[test]
    fn action_macro_names_bind_from_client_config() {
        let config = toml::from_str(
            "[keybindings]\nsaveandexit = [\"ctrl+x\"]\n",
        )
        .unwrap();
        let handler = EventHandler::new(
            &config,
            "[macros]\nsaveandexit = [\"save\", \"exit\"]\n",
        )
        .unwrap();
        // How the macro expands is tui-pages' business; what matters here is
        // that the client's action registry, macro file, and keybinding config
        // line up well enough for the name to reach the live keymap.
        assert_eq!(handler.tui.keys_for_macro("saveandexit"), vec!["Ctrl+x"]);
    }

    #[test]
    fn parse_form_row_command_accepts_bare_number() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("5000", true),
            Some(5000)
        );
    }

    #[test]
    fn parse_form_row_command_accepts_optional_colon_prefix() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command(":5000", true),
            Some(5000)
        );
    }

    #[test]
    fn parse_form_row_command_rejects_non_numeric_commands() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("w", true),
            None
        );
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("5000 extra", true),
            None
        );
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("", true),
            None
        );
    }

    #[test]
    fn parse_form_row_command_requires_colon_when_bare_numbers_are_disabled() {
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command("5000", false),
            None
        );
        assert_eq!(
            crate::pages::forms::picker::parse_form_row_command(":5000", false),
            Some(5000)
        );
    }

}

impl CanvasWidgetState for ClientTuiState<'_> {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        let focus = self.current_focus();
        canvas_form_editor_ref(self.router, self.app_state, focus.as_ref(), id)
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        if id != 0 {
            return None;
        }

        let focus = self.current_focus();
        let router = &mut *self.router;
        let app_state = &mut *self.app_state;
        match &mut router.current {
            Page::Login(page) => Some(&mut page.editor),
            Page::Register(page) => Some(&mut page.editor),
            Page::AddTable(page) => Some(&mut page.editor),
            Page::AddValidation(page) => Some(&mut page.editor),
            Page::AddValidationSet(page) => Some(&mut page.editor),
            Page::AddValidationRule(page) => Some(&mut page.editor),
            Page::AddLogic(page) => {
                if page.is_script_editor_focus(focus.as_ref()) {
                    None
                } else {
                    Some(&mut page.editor)
                }
            }
            Page::Import(page) => Some(&mut page.editor),
            Page::Export(page) => Some(&mut page.editor),
            Page::PrintPreview(page) if page.editing => Some(&mut page.editor),
            Page::Form(path) if app_state.form_grid_for_path_ref(path).is_none() => app_state
                .editor_for_path(path)
                .map(|editor| editor as &mut dyn CanvasFormEditorHost),
            _ => None,
        }
    }

    fn canvas_textarea_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        canvas_textarea_ref(self.router, focus.as_ref(), focus_index)
    }

    fn canvas_textarea(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextAreaHost> {
        let focus = self.current_focus();
        let router = &mut *self.router;
        match &mut router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(focus.as_ref()) =>
            {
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

    fn canvas_textinput_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextInputHost> {
        canvas_textinput_ref(self.router, self.app_state, focus_index)
    }

    fn canvas_textinput(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextInputHost> {
        if focus_index != 0 {
            return None;
        }
        match &self.router.current {
            Page::Form(path) => self
                .app_state
                .form_grid_for_path(path)
                .map(|grid| &mut grid.cell_input as &mut dyn CanvasTextInputHost),
            _ => None,
        }
    }

    fn canvas_textinput_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        canvas_textinput_entered_ref(self.router, self.app_state, focus_index)
    }

    fn canvas_textinput_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        if focus_index != 0 {
            return None;
        }
        match &self.router.current {
            Page::Form(path) => self
                .app_state
                .form_grid_for_path(path)
                .map(|grid| &mut grid.editing),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct ClientTuiActionHandler;

impl ClientTuiActionHandler {
    fn layers() -> &'static [ClientActionLayer] {
        &[
            ClientActionLayer::Canvas,
            ClientActionLayer::CommandBar,
            ClientActionLayer::FindFile,
            ClientActionLayer::Picker,
            ClientActionLayer::Page,
            ClientActionLayer::Intro,
            ClientActionLayer::Focus,
            ClientActionLayer::Application,
        ]
    }
}

impl<'a> TuiActionHandler<AppView, ResolvedAction, ClientTuiState<'a>, OverlayKind, OverlayPayload>
    for ClientTuiActionHandler
{
    type Error = anyhow::Error;
    type Layer = ClientActionLayer;

    fn action_layers() -> &'static [Self::Layer] {
        Self::layers()
    }

    fn begin_action(
        &mut self,
        action: &ResolvedAction,
        ctx: &ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ResolvedAction, OverlayKind, OverlayPayload>,
    ) -> Result<(), Self::Error> {
        state.prepare_resolution(action, ctx, runtime.focus, runtime.commands);
        Ok(())
    }

    fn handle_action_layer(
        &mut self,
        layer: Self::Layer,
        _action: &ResolvedAction,
        _ctx: &ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ResolvedAction, OverlayKind, OverlayPayload>,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        let resolution = state
            .prepared_resolution
            .clone()
            .expect("tui-pages calls begin_action before registered action layers");
        let (routing, execution) = state.execute_layer(
            layer,
            &resolution,
            runtime.focus,
            runtime.commands,
            runtime.action_ticket,
        );
        Ok(ActionOutcome {
            routing,
            effects: Vec::new(),
            execution,
        })
    }

    fn handle_action(
        &mut self,
        _action: ResolvedAction,
        _ctx: ActionContext<AppView, OverlayKind>,
        _state: &mut ClientTuiState<'a>,
        _runtime: RuntimeContext<'_, ResolvedAction, OverlayKind, OverlayPayload>,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        Ok(ActionOutcome::continue_routing())
    }

    fn handle_text(
        &mut self,
        chord: KeyChord,
        _ctx: ActionContext<AppView, OverlayKind>,
        state: &mut ClientTuiState<'a>,
        runtime: RuntimeContext<'_, ResolvedAction, OverlayKind, OverlayPayload>,
    ) -> Result<ActionOutcome<AppView, OverlayKind, OverlayPayload>, Self::Error> {
        state.execute_layer(
            ClientActionLayer::Canvas,
            &ActionResolution::Type(chord),
            runtime.focus,
            runtime.commands,
            runtime.action_ticket,
        );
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
        Page::Auth(state) => state.focus_targets(),
        Page::Login(state) => state.focus_targets(),
        Page::Register(state) => state.focus_targets(),
        Page::ChangePassword(state) => state.focus_targets(),
        Page::Admin(state) => state.focus_targets(),
        Page::NonAdmin(state) => state.focus_targets(),
        Page::Print(state) => state.focus_targets(),
        Page::PrintPreview(state) => state.focus_targets(),
        Page::AddValidation(state) => state.focus_targets(),
        Page::AddValidationSet(state) => state.focus_targets(),
        Page::AddValidationRule(state) => state.focus_targets(),
        Page::AddValidationRulePicker(state) => state.focus_targets(),
        Page::AddLogic(state) => state.focus_targets(),
        Page::AddTable(state) => state.focus_targets(),
        Page::Import(state) => state.focus_targets(),
        Page::Export(state) => state.focus_targets(),
        Page::Form(path) if app_state.form_grid_for_path_ref(path).is_some() => {
            vec![FocusTarget::CanvasField(0)]
        }
        Page::Form(path) => app_state
            .editor_for_path_ref(path)
            .map(|editor| editor.data_provider().focus_targets())
            .unwrap_or_default(),
        Page::Preview(_) => Vec::new(),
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
            2 => state.row_display_candidate_count(),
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
        Page::Print(state) => match section {
            section if section == crate::pages::print::state::PrintSection::Templates as usize => {
                state.templates.len()
            }
            section if section == crate::pages::print::state::PrintSection::Targets as usize => {
                state.target_entries.len()
            }
            section if section == crate::pages::print::state::PrintSection::Sources as usize => {
                state.source_options.len()
            }
            _ => 0,
        },
        Page::PrintPreview(_) => 0,
        _ => 0,
    }
}

fn mode_stack_for_focus(
    focus: Option<&FocusTarget>,
    router: &Router,
    app_state: &AppState,
) -> Vec<ModeId> {
    input_context::mode_stack_for_focus(focus, router, app_state)
}

fn accepts_text_input(focus: Option<&FocusTarget>, router: &Router, app_state: &AppState) -> bool {
    input_context::accepts_text_input(focus, router, app_state)
}
