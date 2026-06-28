use tui_pages::define_buttons;
use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageActionResult};
use crate::focus_manager::{FocusTarget, Focusable, PageFocusBuilder};
use crate::interaction::action::{KeybindAction, KeybindActionBuffer, ResolvedAction};
use crate::pages::import_export::export::data::ExportData;
use crate::state::app::state::AppState;
use tui_pages::canvas::{AppMode, FormEditor};

define_buttons!(ExportButton { Export, Cancel });

#[derive(Debug)]
pub struct ExportPageState {
    pub state: ExportData,
    pub editor: FormEditor<ExportData>,
}

impl ExportPageState {
    pub fn new(target_profile: String, target_table: String) -> Self {
        let state = ExportData::new(target_profile, target_table);
        let mut editor = FormEditor::new(state.clone());
        editor.enter_edit_mode();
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
        let mut editor = FormEditor::new(state.clone());
        editor.enter_edit_mode();
        Self { state, editor }
    }
}

impl Focusable for ExportPageState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        PageFocusBuilder::new()
            .canvas_fields(ExportData::FIELD_COUNT)
            .button(ExportButton::Export.index())
            .button(ExportButton::Cancel.index())
            .build()
    }
}

impl ActionHandler for ExportPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageActionResult> {
        match action {
            ResolvedAction::Keybind(KeybindAction::Buffer(KeybindActionBuffer::CloseBuffer)) => {
                Ok(PageActionResult::app(
                    crate::pages::unsaved_close::close_buffer_or_confirm(
                        self.state.has_unsaved_changes,
                    ),
                ))
            }
            _ => Ok(PageActionResult::none()),
        }
    }

    fn handle_button(&mut self, index: usize) -> anyhow::Result<PageActionResult> {
        self.sync_from_editor();
        let button = match ExportButton::from_index(index) {
            Some(button) => button,
            None => return Ok(PageActionResult::none()),
        };

        match button {
            ExportButton::Export => Ok(PageActionResult::app(AppAction::RunCsvExport)),
            ExportButton::Cancel => Ok(PageActionResult::app(AppAction::Navigate(
                crate::buffer::AppView::Admin,
            ))),
        }
    }
}
