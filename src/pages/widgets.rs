use crate::focus_manager::{FocusIntent, FocusTarget};
use crate::navigation::{Page, Router};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use tui_pages::canvas::{
    AppMode, CanvasAction, CanvasDispatchOutcome, CanvasFormEditorHost, CanvasTextAreaHost,
    CanvasTextInputHost, CanvasWidgetState,
};

#[derive(Debug)]
pub enum PageCanvasOutcome {
    Handled(Option<FocusIntent>),
    Unhandled,
}

pub fn focus_intent_from_canvas_dispatch(
    outcome: CanvasDispatchOutcome,
) -> Option<FocusIntent> {
    match outcome {
        CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasForward) => {
            Some(FocusIntent::ExitCanvasForward)
        }
        CanvasDispatchOutcome::Focus(tui_pages::FocusIntent::ExitCanvasBackward) => {
            Some(FocusIntent::ExitCanvasBackward)
        }
        CanvasDispatchOutcome::Applied(_) | CanvasDispatchOutcome::Focus(_) => None,
    }
}

/// Page-owned canvas integration. Implementations decide which widgets are
/// currently exposed and what a resolved canvas action means for that feature.
pub trait PageCanvasWidgets {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus: Option<&FocusTarget>,
        _id: usize,
    ) -> Option<&'a dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        _id: usize,
    ) -> Option<&'a mut dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_textarea_ref(
        &self,
        _focus: Option<&FocusTarget>,
        _focus_index: usize,
    ) -> Option<&dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea(
        &mut self,
        _focus: Option<&FocusTarget>,
        _focus_index: usize,
    ) -> Option<&mut dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea_entered_ref(
        &self,
        _focus: Option<&FocusTarget>,
        _focus_index: usize,
    ) -> Option<&bool> {
        None
    }

    fn canvas_textarea_entered(
        &mut self,
        _focus: Option<&FocusTarget>,
        _focus_index: usize,
    ) -> Option<&mut bool> {
        None
    }

    fn canvas_textinput_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus_index: usize,
    ) -> Option<&'a dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus_index: usize,
    ) -> Option<&'a mut dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput_entered_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus_index: usize,
    ) -> Option<&'a bool> {
        None
    }

    fn canvas_textinput_entered<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus_index: usize,
    ) -> Option<&'a mut bool> {
        None
    }

    fn handle_canvas_action(
        &mut self,
        app_state: &mut AppState,
        _grpc: &mut GrpcClient,
        focus: Option<&FocusTarget>,
        action: &CanvasAction,
    ) -> PageCanvasOutcome {
        let Some(editor) = self.canvas_form_editor(app_state, focus, 0) else {
            return PageCanvasOutcome::Unhandled;
        };
        let outcome = editor.dispatch_canvas_action(action.clone());
        PageCanvasOutcome::Handled(focus_intent_from_canvas_dispatch(outcome))
    }
}

impl PageCanvasWidgets for Page {
    fn canvas_form_editor_ref<'a>(
        &'a self,
        app_state: &'a AppState,
        focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a dyn CanvasFormEditorHost> {
        match self {
            Self::Connections(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::Login(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::SshAuth(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::Security(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::Register(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::ChangePassword(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::AddTable(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::AddValidation(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::AddValidationSet(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::AddValidationRule(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::AddLogic(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::Import(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::Export(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::PrintPreview(page) => page.canvas_form_editor_ref(app_state, focus, id),
            Self::Form(path) => {
                crate::pages::forms::widgets::canvas_form_editor_ref(app_state, path, id)
            }
            Self::Accounting(profile) => crate::pages::accounting::widgets::editor_ref(app_state, profile, id),
            _ => None,
        }
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        app_state: &'a mut AppState,
        focus: Option<&FocusTarget>,
        id: usize,
    ) -> Option<&'a mut dyn CanvasFormEditorHost> {
        match self {
            Self::Connections(page) => page.canvas_form_editor(app_state, focus, id),
            Self::Login(page) => page.canvas_form_editor(app_state, focus, id),
            Self::SshAuth(page) => page.canvas_form_editor(app_state, focus, id),
            Self::Security(page) => page.canvas_form_editor(app_state, focus, id),
            Self::Register(page) => page.canvas_form_editor(app_state, focus, id),
            Self::ChangePassword(page) => page.canvas_form_editor(app_state, focus, id),
            Self::AddTable(page) => page.canvas_form_editor(app_state, focus, id),
            Self::AddValidation(page) => page.canvas_form_editor(app_state, focus, id),
            Self::AddValidationSet(page) => page.canvas_form_editor(app_state, focus, id),
            Self::AddValidationRule(page) => page.canvas_form_editor(app_state, focus, id),
            Self::AddLogic(page) => page.canvas_form_editor(app_state, focus, id),
            Self::Import(page) => page.canvas_form_editor(app_state, focus, id),
            Self::Export(page) => page.canvas_form_editor(app_state, focus, id),
            Self::PrintPreview(page) => page.canvas_form_editor(app_state, focus, id),
            Self::Form(path) => {
                crate::pages::forms::widgets::canvas_form_editor(app_state, path, id)
            }
            Self::Accounting(profile) => crate::pages::accounting::widgets::editor(app_state, profile, id),
            _ => None,
        }
    }

    fn canvas_textarea_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&dyn CanvasTextAreaHost> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea_ref(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textarea(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&mut dyn CanvasTextAreaHost> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textarea_entered_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&bool> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea_entered_ref(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textarea_entered(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: usize,
    ) -> Option<&mut bool> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea_entered(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textinput_ref<'a>(
        &'a self,
        app_state: &'a AppState,
        focus_index: usize,
    ) -> Option<&'a dyn CanvasTextInputHost> {
        match self {
            Self::Form(path) => {
                crate::pages::forms::widgets::canvas_textinput_ref(app_state, path, focus_index)
            }
            _ => None,
        }
    }

    fn canvas_textinput<'a>(
        &'a mut self,
        app_state: &'a mut AppState,
        focus_index: usize,
    ) -> Option<&'a mut dyn CanvasTextInputHost> {
        match self {
            Self::Form(path) => {
                crate::pages::forms::widgets::canvas_textinput(app_state, path, focus_index)
            }
            _ => None,
        }
    }

    fn canvas_textinput_entered_ref<'a>(
        &'a self,
        app_state: &'a AppState,
        focus_index: usize,
    ) -> Option<&'a bool> {
        match self {
            Self::Form(path) => crate::pages::forms::widgets::canvas_textinput_entered_ref(
                app_state,
                path,
                focus_index,
            ),
            _ => None,
        }
    }

    fn canvas_textinput_entered<'a>(
        &'a mut self,
        app_state: &'a mut AppState,
        focus_index: usize,
    ) -> Option<&'a mut bool> {
        match self {
            Self::Form(path) => crate::pages::forms::widgets::canvas_textinput_entered(
                app_state,
                path,
                focus_index,
            ),
            _ => None,
        }
    }

    fn handle_canvas_action(
        &mut self,
        app_state: &mut AppState,
        grpc: &mut GrpcClient,
        focus: Option<&FocusTarget>,
        action: &CanvasAction,
    ) -> PageCanvasOutcome {
        match self {
            Self::Connections(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::Login(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::SshAuth(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::Security(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::Register(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::ChangePassword(page) => {
                page.handle_canvas_action(app_state, grpc, focus, action)
            }
            Self::AddTable(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::AddValidation(page) => {
                page.handle_canvas_action(app_state, grpc, focus, action)
            }
            Self::AddValidationSet(page) => {
                page.handle_canvas_action(app_state, grpc, focus, action)
            }
            Self::AddValidationRule(page) => {
                page.handle_canvas_action(app_state, grpc, focus, action)
            }
            Self::AddLogic(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::Import(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::Export(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::PrintPreview(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::Accounting(profile) => crate::pages::accounting::widgets::canvas_action(app_state, profile, action),
            Self::Form(path) => crate::pages::forms::widgets::handle_canvas_action(
                app_state, grpc, path, action,
            ),
            _ => PageCanvasOutcome::Unhandled,
        }
    }
}

/// The single adapter between the active application page and tui-pages.
pub struct ActivePageWidgets<'a> {
    pub app_state: &'a mut AppState,
    pub router: &'a mut Router,
    pub focus: Option<FocusTarget>,
}

impl<'a> ActivePageWidgets<'a> {
    pub fn new(
        app_state: &'a mut AppState,
        router: &'a mut Router,
        focus: Option<FocusTarget>,
    ) -> Self {
        Self {
            app_state,
            router,
            focus,
        }
    }
}

impl CanvasWidgetState for ActivePageWidgets<'_> {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn CanvasFormEditorHost> {
        self.router.current
            .canvas_form_editor_ref(self.app_state, self.focus.as_ref(), id)
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        self.router.current
            .canvas_form_editor(self.app_state, self.focus.as_ref(), id)
    }

    fn canvas_textarea_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        self.router.current
            .canvas_textarea_ref(self.focus.as_ref(), focus_index)
    }

    fn canvas_textarea(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextAreaHost> {
        self.router
            .current
            .canvas_textarea(self.focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        self.router.current
            .canvas_textarea_entered_ref(self.focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        self.router.current
            .canvas_textarea_entered(self.focus.as_ref(), focus_index)
    }

    fn canvas_textinput_ref(&self, focus_index: usize) -> Option<&dyn CanvasTextInputHost> {
        self.router.current
            .canvas_textinput_ref(self.app_state, focus_index)
    }

    fn canvas_textinput(&mut self, focus_index: usize) -> Option<&mut dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput(self.app_state, focus_index)
    }

    fn canvas_textinput_entered_ref(&self, focus_index: usize) -> Option<&bool> {
        self.router.current
            .canvas_textinput_entered_ref(self.app_state, focus_index)
    }

    fn canvas_textinput_entered(&mut self, focus_index: usize) -> Option<&mut bool> {
        self.router.current
            .canvas_textinput_entered(self.app_state, focus_index)
    }
}

pub fn active_canvas_editor_mode(
    page: &Page,
    app_state: &AppState,
    focus: Option<&FocusTarget>,
) -> AppMode {
    match focus {
        Some(FocusTarget::CanvasField(id)) => {
            if let Some(input) = page.canvas_textinput_ref(app_state, *id) {
                if page
                    .canvas_textinput_entered_ref(app_state, *id)
                    .is_some_and(|entered| *entered)
                {
                    input.mode()
                } else {
                    AppMode::Nor
                }
            } else {
                page.canvas_form_editor_ref(app_state, focus, *id)
                    .map(CanvasFormEditorHost::mode)
                    .unwrap_or(AppMode::Nor)
            }
        }
        Some(FocusTarget::InternalCanvasField(id)) => page
            .canvas_textarea_ref(focus, *id)
            .map(CanvasTextAreaHost::mode)
            .unwrap_or(AppMode::Nor),
        _ => AppMode::Nor,
    }
}

pub fn canvas_mode_stack(
    page: &Page,
    app_state: &AppState,
    focus: Option<&FocusTarget>,
) -> Vec<tui_pages::ModeId> {
    let mode = active_canvas_editor_mode(page, app_state, focus);
    let mut modes = tui_pages::canvas::modes_for_app_mode(mode);
    if matches!(page, Page::Form(path) if app_state.form_grid_for_path_ref(path).is_some())
        && mode == AppMode::Nor
    {
        modes.insert(1, tui_pages::ModeId::borrowed("general"));
    }
    modes
}


pub fn page_spec(
    targets: Vec<FocusTarget>,
    section_items: impl Fn(usize) -> usize,
) -> tui_pages::PageSpec<crate::modes::handlers::event::ClientTuiApplication> {
    use crate::focus_manager::Control;
    let mut focus = tui_pages::PageFocusBuilder::new();
    for target in &targets {
        match target {
            FocusTarget::Button(_) => {},
            FocusTarget::Section(section) => {
                focus = focus.section_with_items(*section, section_items(*section));
            }
            other => focus = focus.target(other.clone()),
        }
    }
    let mut spec = tui_pages::PageSpec::new().focus(focus);
    for target in &targets {
        if let FocusTarget::Button(Control::Button(button)) = target {
            spec = spec.button(Control::Button(*button), crate::interaction::action::ResolvedAction::Activate(*button));
        }
    }
    spec.focus_targets = targets;
    spec
}

impl Page {
    pub fn page_spec(&self, app: &AppState) -> tui_pages::PageSpec<crate::modes::handlers::event::ClientTuiApplication> {
        use crate::focus_manager::Focusable;
        match self {
            Page::Welcome(page) => page.page_spec(app),
            Page::Connections(page) => page.page_spec(app),
            Page::Intro(page) => page.page_spec(app),
            Page::Login(page) => page.page_spec(app),
            Page::Register(page) => page.page_spec(app),
            Page::ChangePassword(page) => page.page_spec(app),
            Page::SshAuth(page) => page.page_spec(app),
            Page::Security(page) => page.page_spec(app),
            Page::Admin(page) => page.page_spec(app),
            Page::NonAdmin(page) => page.page_spec(app),
            Page::Print(page) => page.page_spec(app),
            Page::PrintPreview(page) => page.page_spec(app),
            Page::AddValidation(page) => page.page_spec(app),
            Page::AddValidationSet(page) => page.page_spec(app),
            Page::AddValidationRule(page) => page.page_spec(app),
            Page::AddValidationRulePicker(page) => page.page_spec(app),
            Page::AddLogic(page) => page.page_spec(app),
            Page::AddTable(page) => page.page_spec(app),
            Page::Import(page) => page.page_spec(app),
            Page::Export(page) => page.page_spec(app),
            Page::Auth(page) => page.page_spec(app),
            Page::Form(path) => page_spec(crate::pages::forms::widgets::focus_targets(app, path), |_| 0),
            Page::Preview(_) => page_spec(vec![FocusTarget::Section(0)], |_| 0),
            Page::Accounting(profile) => page_spec(crate::pages::accounting::widgets::focus_targets(app, profile), |_| 0),
        }
    }
}
