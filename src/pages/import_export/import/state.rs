use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::ResolvedAction;
use crate::pages::import_export::import::data::ImportData;
use crate::state::app::state::AppState;
use tui_pages::canvas::{AppMode, FormEditor};
use tui_pages::define_buttons;

define_buttons!(ImportButton {
    Preview,
    ExportHead,
    Import,
    Cancel
});

#[derive(Debug)]
pub struct ImportPageState {
    pub state: ImportData,
    pub editor: FormEditor<ImportData>,
}

impl crate::pages::widgets::PageCanvasWidgets for ImportPageState {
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

impl ImportPageState {
    pub fn new(target_profile: String, target_table: String) -> Self {
        let state = ImportData::new(target_profile, target_table);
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

    pub fn can_export_head(&self) -> bool {
        self.state.can_export_head
    }
}

impl Default for ImportPageState {
    fn default() -> Self {
        let state = ImportData::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl Focusable for ImportPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder = PageFocusBuilder::new()
            .canvas_fields(ImportData::FIELD_COUNT)
            .button(ImportButton::Preview.index());
        if self.can_export_head() {
            builder = builder.button(ImportButton::ExportHead.index());
        }
        builder
            .button(ImportButton::Import.index())
            .button(ImportButton::Cancel.index())
            .build()
    }
}

impl ActionHandler for ImportPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        let _ = action;
        Ok(PageActionResult::unhandled())
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        self.sync_from_editor();
        let button = match ImportButton::from_index(index) {
            Some(button) => button,
            None => return Ok(PageActionResult::unhandled()),
        };

        match button {
            ImportButton::Preview => Ok(PageActionResult::app(AppAction::PreviewCsvImport)),
            ImportButton::ExportHead if self.can_export_head() => {
                Ok(PageActionResult::app(AppAction::ExportCsvImportHead))
            }
            ImportButton::ExportHead => Ok(PageActionResult::none()),
            ImportButton::Import => Ok(PageActionResult::app(AppAction::RunCsvImport)),
            ImportButton::Cancel => Ok(PageActionResult::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::Admin),
            )),
        }
    }
}
