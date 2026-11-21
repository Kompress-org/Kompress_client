use common::blueprint::ScriptEnforcement;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::ClientPageSpec;
use crate::focus_manager::FORM_EDITOR;
use crate::focus_manager::SCRIPT_EDITOR;
use crate::focus_manager::{FocusIntent, FocusTarget};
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

define_buttons!(AddLogicButton { Save, Cancel, Enforcement });

pub const ADD_LOGIC_PICKER_KIND: &str = "add_logic_reference";
pub const ADD_LOGIC_PICKER_TABLE_KIND: &str = "add_logic_table";
pub const ADD_LOGIC_PICKER_REFERENCE_FIELD: &str = "reference";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddLogicSection {
    ScriptPreview,
}

impl AddLogicSection {
    pub const fn id(self) -> tui_pages::SectionId {
        tui_pages::SectionId(self as usize)
    }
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
        id: tui_pages::ComponentId,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR && !self.is_script_editor_focus(focus))
            .then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut crate::state::app::state::AppState,
        focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR && !self.is_script_editor_focus(focus))
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_textarea_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn tui_pages::canvas::CanvasTextAreaHost> {
        (focus_index == SCRIPT_EDITOR && self.is_script_editor_focus(focus))
            .then_some(&self.script_editor as &dyn tui_pages::canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn tui_pages::canvas::CanvasTextAreaHost> {
        (focus_index == SCRIPT_EDITOR && self.is_script_editor_focus(focus))
            .then_some(&mut self.script_editor as &mut dyn tui_pages::canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea_entered_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&bool> {
        (focus_index == SCRIPT_EDITOR && self.is_script_editor_focus(focus))
            .then_some(&self.script_editor_fullscreen)
    }

    fn canvas_textarea_entered(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        (focus_index == SCRIPT_EDITOR && self.is_script_editor_focus(focus))
            .then_some(&mut self.script_editor_fullscreen)
    }

    fn handle_canvas_action(
        &mut self,
        app_state: &mut crate::state::app::state::AppState,
        _grpc: &mut crate::services::grpc_client::GrpcClient,
        focus: Option<&FocusTarget>,
        action: &tui_pages::canvas::CanvasAction,
    ) -> crate::pages::widgets::PageCanvasOutcome {
        let Some(editor) = self.canvas_form_editor(app_state, focus, FORM_EDITOR) else {
            return crate::pages::widgets::PageCanvasOutcome::Unhandled;
        };
        let outcome = editor.dispatch_canvas_action(action.clone());
        crate::pages::widgets::PageCanvasOutcome::Handled(
            crate::pages::add_logic::logic::focus_intent_from_canvas_dispatch(self, focus, outcome),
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
            | ResolvedAction::Keybind(KeybindAction::SaveAndQuit) => self
                .validate_for_save()
                .map(crate::executor::handler::from_action),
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
                    return Ok(crate::executor::handler::focus(
                        crate::focus_manager::focus_set(self.script_editor_focus_target()),
                    ));
                }

                Ok(PageOutcome::none())
            }
            _ => Ok(PageOutcome::continue_routing()),
        }
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        let crate::focus_manager::PageButton::AddLogic(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            AddLogicButton::Enforcement => {
                self.state.enforcement = match self.state.enforcement {
                    ScriptEnforcement::Strict => ScriptEnforcement::Overridable,
                    ScriptEnforcement::Overridable => ScriptEnforcement::Strict,
                };
                self.state.has_unsaved_changes = true;
                self.editor.data_provider_mut().enforcement = self.state.enforcement;
                self.editor.data_provider_mut().has_unsaved_changes = true;
                Ok(PageOutcome::none())
            }
            AddLogicButton::Save => self
                .validate_for_save()
                .map(crate::executor::handler::from_action),
            AddLogicButton::Cancel => {
                Ok(crate::executor::handler::app(AppAction::CloseCurrentBuffer))
            }
        }
    }
}

impl AddLogicPageState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        ClientPageSpec::new()
            .target(FocusTarget::Component(FORM_EDITOR))
            .target(FocusTarget::InternalComponent(SCRIPT_EDITOR))
            .section(AddLogicSection::ScriptPreview.id(), 0)
            .button(
                AddLogicButton::Save.into(),
                ResolvedAction::Activate(AddLogicButton::Save.into()),
            )
            .button(
                AddLogicButton::Cancel.into(),
                ResolvedAction::Activate(AddLogicButton::Cancel.into()),
            )
            .button(
                AddLogicButton::Enforcement.into(),
                ResolvedAction::Activate(AddLogicButton::Enforcement.into()),
            )
    }
}

#[cfg(test)]
include!("state_tests.rs");
