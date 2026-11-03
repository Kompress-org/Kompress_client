use crate::focus_manager::FORM_EDITOR;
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

pub fn focus_intent_from_canvas_dispatch(outcome: CanvasDispatchOutcome) -> Option<FocusIntent> {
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
        _id: tui_pages::ComponentId,
    ) -> Option<&'a dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus: Option<&FocusTarget>,
        _id: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_textarea_ref(
        &self,
        _focus: Option<&FocusTarget>,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea(
        &mut self,
        _focus: Option<&FocusTarget>,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea_entered_ref(
        &self,
        _focus: Option<&FocusTarget>,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&bool> {
        None
    }

    fn canvas_textarea_entered(
        &mut self,
        _focus: Option<&FocusTarget>,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        None
    }

    fn canvas_textinput_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&'a dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&'a mut dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput_entered_ref<'a>(
        &'a self,
        _app_state: &'a AppState,
        _focus_index: tui_pages::ComponentId,
    ) -> Option<&'a bool> {
        None
    }

    fn canvas_textinput_entered<'a>(
        &'a mut self,
        _app_state: &'a mut AppState,
        _focus_index: tui_pages::ComponentId,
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
        let Some(editor) = self.canvas_form_editor(app_state, focus, FORM_EDITOR) else {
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
        id: tui_pages::ComponentId,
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
            Self::PostingTemplate(key) => crate::pages::posting_templates::widgets::editor_ref(app_state, key, id),
            Self::RateChoice(path) => crate::pages::rates::widgets::editor_ref(app_state, path, id),
            Self::Accounting(profile) => {
                crate::pages::accounting::widgets::editor_ref(app_state, profile, id)
            }
            _ => None,
        }
    }

    fn canvas_form_editor<'a>(
        &'a mut self,
        app_state: &'a mut AppState,
        focus: Option<&FocusTarget>,
        id: tui_pages::ComponentId,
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
            Self::PostingTemplate(key) => crate::pages::posting_templates::widgets::editor(app_state, key, id),
            Self::RateChoice(path) => crate::pages::rates::widgets::editor(app_state, path, id),
            Self::Accounting(profile) => {
                crate::pages::accounting::widgets::editor(app_state, profile, id)
            }
            _ => None,
        }
    }

    fn canvas_textarea_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn CanvasTextAreaHost> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea_ref(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textarea(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn CanvasTextAreaHost> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textarea_entered_ref(
        &self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&bool> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea_entered_ref(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textarea_entered(
        &mut self,
        focus: Option<&FocusTarget>,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        match self {
            Self::AddLogic(page) => page.canvas_textarea_entered(focus, focus_index),
            _ => None,
        }
    }

    fn canvas_textinput_ref<'a>(
        &'a self,
        app_state: &'a AppState,
        focus_index: tui_pages::ComponentId,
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
        focus_index: tui_pages::ComponentId,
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
        focus_index: tui_pages::ComponentId,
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
        focus_index: tui_pages::ComponentId,
    ) -> Option<&'a mut bool> {
        match self {
            Self::Form(path) => {
                crate::pages::forms::widgets::canvas_textinput_entered(app_state, path, focus_index)
            }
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
            Self::ChangePassword(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::AddTable(page) => page.handle_canvas_action(app_state, grpc, focus, action),
            Self::AddValidation(page) => page.handle_canvas_action(app_state, grpc, focus, action),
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
            Self::PostingTemplate(key) => crate::pages::posting_templates::widgets::canvas_action(app_state, key, focus, action),
            Self::RateChoice(path) => crate::pages::rates::widgets::canvas_action(app_state, path, action),
            Self::Accounting(profile) => {
                crate::pages::accounting::widgets::canvas_action(app_state, profile, action)
            }
            Self::Form(path) => {
                crate::pages::forms::widgets::handle_canvas_action(app_state, grpc, path, action)
            }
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
    fn canvas_form_editor_ref(
        &self,
        id: tui_pages::ComponentId,
    ) -> Option<&dyn CanvasFormEditorHost> {
        self.router
            .current
            .canvas_form_editor_ref(self.app_state, self.focus.as_ref(), id)
    }

    fn canvas_form_editor(
        &mut self,
        id: tui_pages::ComponentId,
    ) -> Option<&mut dyn CanvasFormEditorHost> {
        self.router
            .current
            .canvas_form_editor(self.app_state, self.focus.as_ref(), id)
    }

    fn canvas_textarea_ref(
        &self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn CanvasTextAreaHost> {
        self.router
            .current
            .canvas_textarea_ref(self.focus.as_ref(), focus_index)
    }

    fn canvas_textarea(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn CanvasTextAreaHost> {
        self.router
            .current
            .canvas_textarea(self.focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        self.router
            .current
            .canvas_textarea_entered_ref(self.focus.as_ref(), focus_index)
    }

    fn canvas_textarea_entered(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        self.router
            .current
            .canvas_textarea_entered(self.focus.as_ref(), focus_index)
    }

    fn canvas_textinput_ref(
        &self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput_ref(self.app_state, focus_index)
    }

    fn canvas_textinput(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn CanvasTextInputHost> {
        self.router
            .current
            .canvas_textinput(self.app_state, focus_index)
    }

    fn canvas_textinput_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        self.router
            .current
            .canvas_textinput_entered_ref(self.app_state, focus_index)
    }

    fn canvas_textinput_entered(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        self.router
            .current
            .canvas_textinput_entered(self.app_state, focus_index)
    }
}

pub fn active_canvas_editor_mode(
    page: &Page,
    app_state: &AppState,
    focus: Option<&FocusTarget>,
) -> AppMode {
    match focus {
        Some(FocusTarget::Component(id)) => {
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
        Some(FocusTarget::InternalComponent(id)) => page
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

impl Page {
    /// Focus for arriving on this page. A page that is nothing but one list
    /// starts inside it, so the first key already moves the selection.
    pub fn arrival_focus(&self, app: &AppState) -> crate::focus_manager::FocusIntent {
        let spec = self.page_spec(app);
        match self {
            Page::PostingTemplates(profile) => crate::focus_manager::register_page_and_enter_section(
                spec,
                crate::pages::posting_templates::state::LIST_SECTION,
                app.posting_templates.lists.get(profile).map_or(0, |list| list.item),
            ),
            Page::Keybindings(page) => crate::focus_manager::register_page_and_enter_section(
                spec,
                crate::pages::keybindings::KEYBINDINGS_SECTION,
                page.item,
            ),
            _ => crate::focus_manager::register_page(spec),
        }
    }

    pub fn page_spec(
        &self,
        app: &AppState,
    ) -> tui_pages::PageSpec<crate::modes::handlers::event::ClientTuiApplication> {
        match self {
            Page::Welcome(page) => page.page_spec(),
            Page::Connections(page) => page.page_spec(),
            Page::Intro(page) => page.page_spec(),
            Page::Login(page) => page.page_spec(),
            Page::Register(page) => page.page_spec(),
            Page::ChangePassword(page) => page.page_spec(),
            Page::SshAuth(page) => page.page_spec(),
            Page::Security(page) => page.page_spec(),
            Page::Admin(page) => page.page_spec(app),
            Page::NonAdmin(page) => page.page_spec(),
            Page::Keybindings(page) => page.page_spec(app),
            Page::Print(page) => page.page_spec(),
            Page::PrintPreview(page) => page.page_spec(),
            Page::AddValidation(page) => page.page_spec(),
            Page::AddValidationSet(page) => page.page_spec(),
            Page::AddValidationRule(page) => page.page_spec(),
            Page::AddValidationRulePicker(page) => page.page_spec(),
            Page::AddLogic(page) => page.page_spec(),
            Page::AddTable(page) => page.page_spec(),
            Page::Import(page) => page.page_spec(),
            Page::Export(page) => page.page_spec(),
            Page::Auth(page) => page.page_spec(app),
            Page::Form(path) => crate::pages::forms::widgets::page_spec(app, path),
            Page::Preview(_) => {
                crate::focus_manager::ClientPageSpec::new().section(tui_pages::SectionId(0), 0)
            }
            Page::PostingTemplates(profile) => app.posting_templates.lists.get(profile).map(|list| list.page_spec()).unwrap_or_default(),
            Page::PostingTemplate(key) => crate::pages::posting_templates::widgets::page_spec(app, key),
            Page::RateChoice(path) => crate::pages::rates::widgets::page_spec(app, path),
            Page::Accounting(profile) => crate::pages::accounting::widgets::page_spec(app, profile),
        }
    }
}

#[cfg(test)]
mod page_declaration_tests {
    use super::*;
    use crate::focus_manager::{ClientFocusManager, FocusManagerExt};
    use crate::interaction::action::ResolvedAction;

    fn app_state() -> AppState {
        AppState::new(
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
            tokio::sync::mpsc::channel(1).0,
        )
        .expect("test AppState should initialize")
    }

    #[test]
    fn auth_declaration_tracks_login_and_logout_for_both_focus_and_activation() {
        use crate::pages::auth::{AuthButton, AuthPageState};
        let page = Page::Auth(AuthPageState);
        let mut state = app_state();
        for authenticated in [false, true, false] {
            state.auth_state.auth_token = authenticated.then(|| "test-session".into());
            let spec = page.page_spec(&state);
            for button in [
                AuthButton::Security,
                AuthButton::SshKeys,
                AuthButton::Logout,
            ] {
                assert_eq!(
                    spec.focus_targets
                        .contains(&FocusTarget::Button(button.into())),
                    authenticated
                );
                assert_eq!(
                    spec.button_action(&button.into()),
                    authenticated
                        .then_some(ResolvedAction::Activate(button.into()))
                        .as_ref()
                );
            }
        }
    }

    #[test]
    fn table_declaration_keeps_interleaved_order_and_only_visible_sections() {
        use crate::pages::add_table::data::AddTableStep;
        use crate::pages::add_table::state::{AddTableButton, AddTablePageState, AddTableSection};
        let mut page = AddTablePageState::new("books".into());
        let spec = page.page_spec();
        let button = FocusTarget::Button(AddTableButton::AddColumn.into());
        let position = spec
            .focus_targets
            .iter()
            .position(|target| *target == button)
            .unwrap();
        assert!(position > 0);
        assert!(matches!(
            spec.focus_targets[position - 1],
            FocusTarget::Component(_)
        ));
        assert_eq!(
            spec.focus_targets[position + 1],
            FocusTarget::Section(AddTableSection::Columns.id())
        );
        assert_eq!(
            spec.focus_targets[position + 2],
            FocusTarget::Button(AddTableButton::Continue.into())
        );
        assert_eq!(
            spec.section_item_count(AddTableSection::Relations.id()),
            None
        );
        page.state.step = AddTableStep::Options;
        let spec = page.page_spec();
        assert_eq!(
            spec.section_item_count(AddTableSection::Relations.id()),
            Some(page.link_count())
        );
        assert!(!spec.focus_targets.iter().any(FocusTarget::is_canvas));
        assert!(
            spec.button_action(&AddTableButton::AddColumn.into())
                .is_none()
        );
    }

    #[test]
    fn explicit_registration_carries_counts_and_clamps_selection_from_the_declaration() {
        use crate::pages::admin::NonAdminState;
        let mut page = NonAdminState::default();
        let mut focus = ClientFocusManager::new();
        for count in [3, 1, 0] {
            page.profiles = (0..count).map(|index| format!("profile-{index}")).collect();
            focus.apply_client_focus_intent(crate::focus_manager::register_page_and_enter_section(
                page.page_spec(),
                tui_pages::SectionId(0),
                99,
            ));
            assert_eq!(
                focus.current(),
                Some(if count == 0 {
                    FocusTarget::Section(tui_pages::SectionId(0))
                } else {
                    FocusTarget::SectionItem {
                        section: tui_pages::SectionId(0),
                        item: count - 1,
                    }
                })
            );
            focus.leave_section();
            focus.activate();
            assert_eq!(
                focus.current(),
                Some(if count == 0 {
                    FocusTarget::Section(tui_pages::SectionId(0))
                } else {
                    FocusTarget::SectionItem {
                        section: tui_pages::SectionId(0),
                        item: 0,
                    }
                })
            );
        }
    }

    #[test]
    fn navigating_to_an_unloaded_form_clears_the_previous_page_targets() {
        use crate::buffer::{AppView, BufferState, PaneEditors};
        use crate::navigation::{NavigationCoordinator, NavigationEvent};
        let state = app_state();
        let mut router = Router::new();
        let mut buffer = BufferState::new(AppView::Intro);
        let mut editors = PaneEditors::default();
        let mut focus = ClientFocusManager::new();
        focus.apply_client_focus_intent(crate::focus_manager::register_page(
            router.current.page_spec(&state),
        ));
        assert!(focus.current().is_some());
        let (_, intent) = NavigationCoordinator::navigate(
            NavigationEvent::NavigateTo(AppView::Form("books/missing".into())),
            &mut router,
            &mut buffer,
            &mut editors,
            &state,
        );
        focus.apply_client_focus_intent(
            intent.expect("navigation must register even an empty declaration"),
        );
        assert!(focus.targets().is_empty());
        assert_eq!(focus.current(), None);
    }
}
