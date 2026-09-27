use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::PageFocusBuilder;
use crate::focus_manager::{FocusIntent, FocusTarget, Focusable};
use crate::interaction::action::{KeybindAction, ResolvedAction};
use crate::pages::add_logic::data::{AddLogicScriptProvider, AddLogicState};
use crate::picker::{
    AddLogicPickerState, ClientPickerExt, PickerData, PickerEntry, PickerField, PickerScope,
    client_field_weights,
    query::{
        PickerCommandArgument, PickerCommandQuery, PickerCommandSpec,
        parse_picker_command_query_with_specs,
    },
};
use crate::ui::handlers::context::DialogPurpose;
use std::fmt;
use tui_pages::canvas::{AppMode, BoundaryExit, DataProvider, FormEditor, TextAreaState};
use tui_pages::define_buttons;

define_buttons!(AddLogicButton { Save, Cancel });

pub(crate) const SCRIPT_PREVIEW_FIELD_INDEX: usize = AddLogicState::INPUT_FIELD_COUNT;
pub const ADD_LOGIC_PICKER_KIND: &str = "add_logic_reference";
pub const ADD_LOGIC_PICKER_TABLE_KIND: &str = "add_logic_table";
pub const ADD_LOGIC_PICKER_REFERENCE_FIELD: &str = "reference";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddLogicSection {
    ScriptPreview,
}

pub struct AddLogicPageState {
    pub state: AddLogicState,
    pub editor: FormEditor<AddLogicState>,
    pub script_editor: TextAreaState<AddLogicScriptProvider>,
    pub script_editor_fullscreen: bool,
}

impl crate::pages::widgets::PageCanvasWidgets for AddLogicPageState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a crate::state::app::state::AppState,
        focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0 && !self.is_script_editor_focus(focus))
            .then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0 && !self.is_script_editor_focus(focus))
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_textarea_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&dyn tui_pages::canvas::CanvasTextAreaHost> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&self.script_editor as &dyn tui_pages::canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&mut dyn tui_pages::canvas::CanvasTextAreaHost> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&mut self.script_editor as &mut dyn tui_pages::canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea_entered_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&bool> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&self.script_editor_fullscreen)
    }

    fn canvas_textarea_entered(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&mut bool> {
        (focus_index == SCRIPT_PREVIEW_FIELD_INDEX && self.is_script_editor_focus(focus))
            .then_some(&mut self.script_editor_fullscreen)
    }

    fn handle_canvas_action(
        &mut self,
        app_state: &mut crate::state::app::state::AppState,
        _grpc: &mut crate::services::grpc_client::GrpcClient,
        focus: Option<&FocusTarget>,
        action: &tui_pages::canvas::CanvasAction,
    ) -> crate::pages::widgets::PageCanvasOutcome {
        let Some(editor) = self.canvas_form_editor(app_state, focus, 0) else {
            return crate::pages::widgets::PageCanvasOutcome::Unhandled;
        };
        let outcome = editor.dispatch_canvas_action(action.clone());
        crate::pages::widgets::PageCanvasOutcome::Handled(
            crate::pages::add_logic::logic::focus_intent_from_canvas_dispatch(
                self, focus, outcome,
            ),
        )
    }
}

fn parse_add_logic_picker_command_query(query: &str) -> PickerCommandQuery {
    parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("table", PickerCommandArgument::Required),
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("via", PickerCommandArgument::Required),
            PickerCommandSpec::new("kind", PickerCommandArgument::Required),
        ],
    )
}

impl Default for AddLogicPageState {
    fn default() -> Self {
        let state = AddLogicState::default();
        let editor = FormEditor::new(state.clone());
        let script_editor = Self::build_script_editor(&state);
        Self {
            state,
            editor,
            script_editor,
            script_editor_fullscreen: false,
        }
    }
}

include!("state/editor.rs");
include!("state/dependency_picker.rs");
include!("state/focus.rs");
include!("state/save.rs");

impl fmt::Debug for AddLogicPageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddLogicPageState")
            .field("state", &self.state)
            .field("editor", &self.editor)
            .field("script_editor_fullscreen", &self.script_editor_fullscreen)
            .field("script_editor_mode", &self.script_editor.mode())
            .finish()
    }
}

impl ActionHandler for AddLogicPageState {
    fn handle_action(
        &mut self,
        _app_state: &crate::state::app::state::AppState,
        focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Save)
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => {
                self.validate_for_save().map(crate::executor::handler::from_action)
            }
            ResolvedAction::Keybind(KeybindAction::Revert) => {
                Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
            }
            ResolvedAction::Intent(tui_pages::InteractionIntent::Select) => {
                if self.editor.is_suggestions_open() {
                    let _ = self.editor.apply_suggestion();
                    return Ok(PageOutcome::none());
                }

                if self.is_script_editor_focus(Some(focus))
                    && self.script_editor.is_suggestions_open()
                {
                    let _ = self.script_editor.apply_suggestion();
                    self.script_editor.check_suggestion_trigger();
                    return Ok(PageOutcome::none());
                }

                if self.is_script_preview_section_focus(Some(focus)) {
                    self.enter_script_editor();
                    return Ok(crate::executor::handler::focus(crate::focus_manager::focus_set(
                        self.script_editor_focus_target(),
                    )));
                }

                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddLogic(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddLogicButton::Save => self.validate_for_save().map(crate::executor::handler::from_action),
            AddLogicButton::Cancel => Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer)),
        }
    }
}

impl Focusable<crate::focus_manager::Control> for AddLogicPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(AddLogicState::INPUT_FIELD_COUNT)
            .internal_canvas_field(SCRIPT_PREVIEW_FIELD_INDEX)
            .section(AddLogicSection::ScriptPreview as usize)
            .button(AddLogicButton::Save.into())
            .button(AddLogicButton::Cancel.into())
            .build()
    }
}

impl crate::focus_manager::PageFocus for AddLogicPageState {}

#[cfg(test)]
include!("state_tests.rs");
