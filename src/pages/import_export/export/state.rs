use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::ResolvedAction;
use crate::pages::import_export::export::data::ExportData;
use crate::state::app::state::AppState;
use tui_pages::canvas::{AppMode, FormEditor};
use tui_pages::define_buttons;

define_buttons!(ExportButton { Export, Cancel });

#[derive(Debug)]
pub struct ExportPageState {
    pub state: ExportData,
    pub editor: FormEditor<ExportData>,
}

impl crate::pages::widgets::PageCanvasWidgets for ExportPageState {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
    }
}

impl ExportPageState {
    pub fn new(target_profile: String, target_table: String) -> Self {
        let state = ExportData::new(target_profile, target_table);
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
    }

    pub fn mode(&self) -> AppMode {
        self.editor.mode()
    }
}

impl Default for ExportPageState {
    fn default() -> Self {
        let state = ExportData::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl Focusable<crate::focus_manager::Control> for ExportPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(ExportData::FIELD_COUNT)
            .button(ExportButton::Export.into())
            .button(ExportButton::Cancel.into())
            .build()
    }
}

impl crate::focus_manager::PageFocus for ExportPageState {}

impl ActionHandler for ExportPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        let _ = action;
        Ok(PageOutcome::continue_routing())
    }

    fn handle_button(&mut self, button: crate::focus_manager::PageButton) -> anyhow::Result<PageOutcome> {
        self.sync_from_editor();
        let crate::focus_manager::PageButton::Export(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            ExportButton::Export => Ok(crate::executor::handler::app(AppAction::RunCsvExport)),
            ExportButton::Cancel => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::Admin),
            )),
        }
    }
}
