use crate::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, KeybindDefaults, ResolvedAction};
use crate::pages::import_export::data::ImportExportState;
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
}

impl ImportExportPageState {
    pub fn new(target_profile: String, target_table: String) -> Self {
        let state = ImportExportState::new(target_profile, target_table);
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

impl Default for ImportExportPageState {
    fn default() -> Self {
        let state = ImportExportState::default();
        let editor = FormEditor::new(state.clone());
        Self { state, editor }
    }
}

impl Focusable for ImportExportPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(ImportExportState::FIELD_COUNT)
            .button(ImportExportButton::Preview.index())
            .button(ImportExportButton::Import.index())
            .button(ImportExportButton::Export.index())
            .button(ImportExportButton::Cancel.index())
            .build()
    }
}

impl ActionHandler for ImportExportPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Navigation(KeybindDefaults::Escape)) => {
                Ok(PageActionResult::app(AppAction::Navigate(crate::buffer::AppView::Admin)))
            }
            _ => Ok(PageActionResult::none()),
        }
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
