use crate::focus_manager::FocusTarget;
use crate::navigation::{Page, Router};
use crate::state::app::state::AppState;
use tui_pages::canvas::{CanvasFormEditorHost, CanvasTextAreaHost, CanvasWidgetState};

pub struct ActiveCanvasWidgets<'a> {
    pub state: &'a mut AppState,
    pub router: &'a mut Router,
    pub focus: Option<FocusTarget>,
}

impl<'a> ActiveCanvasWidgets<'a> {
    pub fn new(
        state: &'a mut AppState,
        router: &'a mut Router,
        focus: Option<FocusTarget>,
    ) -> Self {
        Self {
            state,
            router,
            focus,
        }
    }
}

impl CanvasWidgetState for ActiveCanvasWidgets<'_> {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        if id != 0 {
            return None;
        }

        if !matches!(
            self.focus,
            Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
        ) {
            return None;
        }

        match &self.router.current {
            Page::Login(page) => Some(&page.editor),
            Page::Register(page) => Some(&page.editor),
            Page::AddTable(page) => Some(&page.editor),
            Page::AddValidation(page) => Some(&page.editor),
            Page::AddValidationSet(page) => Some(&page.editor),
            Page::AddValidationRule(page) => Some(&page.editor),
            Page::AddLogic(page) if !page.is_script_editor_focus(self.focus.as_ref()) => {
                Some(&page.editor)
            }
            Page::Import(page) => Some(&page.editor),
            Page::Export(page) => Some(&page.editor),
            Page::Form(path) => self
                .state
                .editor_for_path_ref(path)
                .map(|editor| editor as &dyn CanvasFormEditorHost),
            _ => None,
        }
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        if id != 0 {
            return None;
        }

        if !matches!(
            self.focus,
            Some(FocusTarget::CanvasField(_) | FocusTarget::InternalCanvasField(_))
        ) {
            return None;
        }

        match &mut self.router.current {
            Page::Login(page) => Some(&mut page.editor),
            Page::Register(page) => Some(&mut page.editor),
            Page::AddTable(page) => Some(&mut page.editor),
            Page::AddValidation(page) => Some(&mut page.editor),
            Page::AddValidationSet(page) => Some(&mut page.editor),
            Page::AddValidationRule(page) => Some(&mut page.editor),
            Page::AddLogic(page) if !page.is_script_editor_focus(self.focus.as_ref()) => {
                Some(&mut page.editor)
            }
            Page::Import(page) => Some(&mut page.editor),
            Page::Export(page) => Some(&mut page.editor),
            Page::Form(path) => self
                .state
                .editor_for_path(path)
                .map(|editor| editor as &mut dyn CanvasFormEditorHost),
            _ => None,
        }
    }

    fn canvas_textarea_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        match &self.router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(self.focus.as_ref()) =>
            {
                Some(&page.script_editor)
            }
            _ => None,
        }
    }

    fn canvas_textarea(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextAreaHost> {
        match &mut self.router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(self.focus.as_ref()) =>
            {
                Some(&mut page.script_editor)
            }
            _ => None,
        }
    }

    fn canvas_textarea_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        match &self.router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(self.focus.as_ref()) =>
            {
                Some(&page.script_editor_fullscreen)
            }
            _ => None,
        }
    }

    fn canvas_textarea_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        match &mut self.router.current {
            Page::AddLogic(page)
                if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                    && page.is_script_editor_focus(self.focus.as_ref()) =>
            {
                Some(&mut page.script_editor_fullscreen)
            }
            _ => None,
        }
    }
}
