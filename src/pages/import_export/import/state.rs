use crate::executor::action::AppAction;
use crate::executor::handler::{ActionHandler, PageOutcome};
use crate::focus_manager::FORM_EDITOR;
use crate::focus_manager::{ClientPageSpec, FocusTarget};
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
        id: tui_pages::ComponentId,
    ) -> Option<&'a dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR).then_some(&self.editor as &dyn tui_pages::canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn tui_pages::canvas::CanvasFormEditorHost> {
        (id == FORM_EDITOR)
            .then_some(&mut self.editor as &mut dyn tui_pages::canvas::CanvasFormEditorHost)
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

impl ImportPageState {
    pub fn page_spec(&self) -> crate::focus_manager::ClientPageSpec {
        let mut builder = ClientPageSpec::new()
            .target(FocusTarget::Component(FORM_EDITOR))
            .button(
                ImportButton::Preview.into(),
                ResolvedAction::Activate(ImportButton::Preview.into()),
            );
        if self.can_export_head() {
            builder = builder.button(
                ImportButton::ExportHead.into(),
                ResolvedAction::Activate(ImportButton::ExportHead.into()),
            );
        }
        builder
            .button(
                ImportButton::Import.into(),
                ResolvedAction::Activate(ImportButton::Import.into()),
            )
            .button(
                ImportButton::Cancel.into(),
                ResolvedAction::Activate(ImportButton::Cancel.into()),
            )
    }
}

impl ActionHandler for ImportPageState {
    fn handle_action(
        &mut self,
        _app_state: &AppState,
        _focus: &FocusTarget,
        action: &ResolvedAction,
    ) -> anyhow::Result<PageOutcome> {
        let _ = action;
        Ok(PageOutcome::continue_routing())
    }

    fn handle_button(
        &mut self,
        button: crate::focus_manager::PageButton,
    ) -> anyhow::Result<PageOutcome> {
        self.sync_from_editor();
        let crate::focus_manager::PageButton::Import(button) = button else {
            return Ok(PageOutcome::continue_routing());
        };

        match button {
            ImportButton::Preview => Ok(crate::executor::handler::app(AppAction::PreviewCsvImport)),
            ImportButton::ExportHead if self.can_export_head() => Ok(
                crate::executor::handler::app(AppAction::ExportCsvImportHead),
            ),
            ImportButton::ExportHead => Ok(PageOutcome::none()),
            ImportButton::Import => Ok(crate::executor::handler::app(AppAction::RunCsvImport)),
            ImportButton::Cancel => Ok(crate::executor::handler::app(
                AppAction::ReplaceCurrentBuffer(crate::buffer::AppView::Admin),
            )),
        }
    }
}
