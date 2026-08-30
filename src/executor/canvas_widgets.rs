use crate::focus_manager::FocusTarget;
use crate::navigation::{Page, Router};
use crate::state::app::state::AppState;
use tui_pages::canvas::{
    AppMode, CanvasFormEditorHost, CanvasTextAreaHost, CanvasTextInputHost, CanvasWidgetState,
};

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

pub(crate) fn canvas_form_editor_ref<'a>(
    router: &'a Router,
    app_state: &'a AppState,
    focus: Option<&FocusTarget>,
    id: usize,
) -> Option<&'a dyn CanvasFormEditorHost> {
    if id != 0 {
        return None;
    }

    match &router.current {
        Page::Login(page) => Some(&page.editor),
        Page::Register(page) => Some(&page.editor),
        Page::ChangePassword(page) => Some(&page.editor),
        Page::AddTable(page) => Some(&page.editor),
        Page::AddValidation(page) => Some(&page.editor),
        Page::AddValidationSet(page) => Some(&page.editor),
        Page::AddValidationRule(page) => Some(&page.editor),
        Page::AddLogic(page) if !page.is_script_editor_focus(focus) => Some(&page.editor),
        Page::Import(page) => Some(&page.editor),
        Page::Export(page) => Some(&page.editor),
        Page::PrintPreview(page) if page.editing => Some(&page.editor),
        Page::Form(path) if app_state.form_grid_for_path_ref(path).is_none() => app_state
            .editor_for_path_ref(path)
            .map(|editor| editor as &dyn CanvasFormEditorHost),
        _ => None,
    }
}

pub(crate) fn canvas_textinput_ref<'a>(
    router: &'a Router,
    app_state: &'a AppState,
    focus_index: usize,
) -> Option<&'a dyn CanvasTextInputHost> {
    if focus_index != 0 {
        return None;
    }
    match &router.current {
        Page::Form(path) => app_state
            .form_grid_for_path_ref(path)
            .map(|grid| &grid.cell_input as &dyn CanvasTextInputHost),
        _ => None,
    }
}

pub(crate) fn canvas_textinput_entered_ref<'a>(
    router: &'a Router,
    app_state: &'a AppState,
    focus_index: usize,
) -> Option<&'a bool> {
    if focus_index != 0 {
        return None;
    }
    match &router.current {
        Page::Form(path) => app_state
            .form_grid_for_path_ref(path)
            .map(|grid| &grid.editing),
        _ => None,
    }
}

pub(crate) fn canvas_textarea_ref<'a>(
    router: &'a Router,
    focus: Option<&FocusTarget>,
    focus_index: usize,
) -> Option<&'a dyn CanvasTextAreaHost> {
    match &router.current {
        Page::AddLogic(page)
            if focus_index == crate::pages::add_logic::state::SCRIPT_PREVIEW_FIELD_INDEX
                && page.is_script_editor_focus(focus) =>
        {
            Some(&page.script_editor)
        }
        _ => None,
    }
}

pub(crate) fn active_canvas_editor_mode(
    router: &Router,
    app_state: &AppState,
    focus: Option<&FocusTarget>,
) -> AppMode {
    match focus {
        Some(FocusTarget::CanvasField(id)) => canvas_textinput_ref(router, app_state, *id)
            .map(CanvasTextInputHost::mode)
            .or_else(|| {
                canvas_form_editor_ref(router, app_state, focus, *id)
                    .map(CanvasFormEditorHost::mode)
            })
            .unwrap_or(AppMode::Nor),
        Some(FocusTarget::InternalCanvasField(id)) => canvas_textarea_ref(router, focus, *id)
            .map(CanvasTextAreaHost::mode)
            .unwrap_or(AppMode::Nor),
        _ => AppMode::Nor,
    }
}

impl CanvasWidgetState for ActiveCanvasWidgets<'_> {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        canvas_form_editor_ref(self.router, self.state, self.focus.as_ref(), id)
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        if id != 0 {
            return None;
        }

        match &mut self.router.current {
            Page::Login(page) => Some(&mut page.editor),
            Page::Register(page) => Some(&mut page.editor),
            Page::ChangePassword(page) => Some(&mut page.editor),
            Page::AddTable(page) => Some(&mut page.editor),
            Page::AddValidation(page) => Some(&mut page.editor),
            Page::AddValidationSet(page) => Some(&mut page.editor),
            Page::AddValidationRule(page) => Some(&mut page.editor),
            Page::AddLogic(page) if !page.is_script_editor_focus(self.focus.as_ref()) => {
                Some(&mut page.editor)
            }
            Page::Import(page) => Some(&mut page.editor),
            Page::Export(page) => Some(&mut page.editor),
            Page::PrintPreview(page) if page.editing => Some(&mut page.editor),
            Page::Form(path) if self.state.form_grid_for_path_ref(path).is_none() => self
                .state
                .editor_for_path(path)
                .map(|editor| editor as &mut dyn CanvasFormEditorHost),
            _ => None,
        }
    }

    fn canvas_textarea_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        canvas_textarea_ref(self.router, self.focus.as_ref(), focus_index)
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

    fn canvas_textinput_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextInputHost> {
        canvas_textinput_ref(self.router, self.state, focus_index)
    }

    fn canvas_textinput(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextInputHost> {
        if focus_index != 0 {
            return None;
        }
        match &self.router.current {
            Page::Form(path) => self
                .state
                .form_grid_for_path(path)
                .map(|grid| &mut grid.cell_input as &mut dyn CanvasTextInputHost),
            _ => None,
        }
    }

    fn canvas_textinput_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        canvas_textinput_entered_ref(self.router, self.state, focus_index)
    }

    fn canvas_textinput_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        if focus_index != 0 {
            return None;
        }
        match &self.router.current {
            Page::Form(path) => self
                .state
                .form_grid_for_path(path)
                .map(|grid| &mut grid.editing),
            _ => None,
        }
    }
}
