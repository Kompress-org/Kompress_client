use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::ResolvedAction;
use crate::pages::import_export::data::{ImportExportMode, ImportExportState};
use crate::state::app::state::AppState;
use tui_pages::canvas::{AppMode, FormEditor};

define_buttons!(ImportExportButton {
    Preview,
    Import,
    Export,
    Cancel
});

#[derive(Debug)]
pub struct ImportExportPageState {
    pub state: ImportExportState,
    pub editor: FormEditor<ImportExportState>,
    pub mode: ImportExportMode,
}

impl ImportExportPageState {
    pub fn new(target_profile: String, target_table: String, mode: ImportExportMode) -> Self {
        let state = ImportExportState::new(target_profile, target_table);
        let mut editor = FormEditor::new(state.clone());
        editor.enter_edit_mode();
        Self {
            state,
            editor,
            mode,
        }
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

impl Default for ImportExportPageState {
    fn default() -> Self {
        let state = ImportExportState::default();
        let mut editor = FormEditor::new(state.clone());
        editor.enter_edit_mode();
        Self {
            state,
            editor,
            mode: ImportExportMode::default(),
        }
    }
}

impl Focusable for ImportExportPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        let mut builder =
            PageFocusBuilder::new().canvas_fields(ImportExportState::FIELD_COUNT);
        match self.mode {
            ImportExportMode::Import => {
                builder = builder
                    .button(ImportExportButton::Preview.index())
                    .button(ImportExportButton::Import.index());
            }
            ImportExportMode::Export => {
                builder = builder.button(ImportExportButton::Export.index());
            }
        }
        builder.button(ImportExportButton::Cancel.index()).build()
    }
}

impl ActionHandler for ImportExportPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        let _ = action;
        Ok(PageActionResult::none())
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        self.sync_from_editor();
        let button = match ImportExportButton::from_index(index) {
            Some(button) => button,
            None => return Ok(PageActionResult::none()),
        };

        match button {
            ImportExportButton::Preview => Ok(PageActionResult::app(AppAction::PreviewCsvImport)),
            ImportExportButton::Import => Ok(PageActionResult::app(AppAction::RunCsvImport)),
            ImportExportButton::Export => Ok(PageActionResult::app(AppAction::RunCsvExport)),
            ImportExportButton::Cancel => {
                Ok(PageActionResult::app(AppAction::Navigate(crate::buffer::AppView::Admin)))
            }
        }
    }
}
