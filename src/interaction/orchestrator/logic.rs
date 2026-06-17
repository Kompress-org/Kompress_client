// src/interaction/orchestrator/logic.rs

use crate::focus_manager::FocusIntent;
use crate::focus_manager::{FocusManagerExt, FocusTarget, OverlayKind, OverlayPayload};
use crate::interaction::input_context;
use crate::interaction::orchestrator::context::CurrentContext;
use crate::interaction::routing::handler::PageIdentifier;
use crate::navigation::{Page, Router};
use crate::state::app::state::AppState;

pub struct InputOrchestrator<'a> {
    pub focus_manager: &'a mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
}

impl<'a> InputOrchestrator<'a> {
    pub fn new(
        focus_manager: &'a mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
    ) -> Self {
        Self { focus_manager }
    }

    pub fn assemble(&self, app_state: &AppState, router: &Router) -> CurrentContext {
        let focus = match self.focus_manager.current_target() {
            Some(FocusTarget::CommandBar) => PageIdentifier::Admin,
            Some(FocusTarget::SearchPalette) => PageIdentifier::Admin,
            Some(FocusTarget::DialogButton(_)) => self.page_identifier_from_router(router),
            _ => self.page_identifier_from_router(router),
        };

        let mode_stack = self.resolve_mode_stack(app_state, router);
        let accepts_text_input = self.accepts_text_input(app_state, router);
        CurrentContext {
            focus,
            mode_stack,
            accepts_text_input,
        }
    }

    fn resolve_mode_stack(&self, app_state: &AppState, router: &Router) -> Vec<String> {
        input_context::mode_stack_for_focus(
            self.focus_manager.current_target().as_ref(),
            router,
            app_state,
        )
        .into_iter()
        .map(|mode| mode.as_str().to_string())
        .collect()
    }

    fn accepts_text_input(&self, app_state: &AppState, router: &Router) -> bool {
        input_context::accepts_text_input(
            self.focus_manager.current_target().as_ref(),
            router,
            app_state,
        )
    }

    fn page_identifier_from_router(&self, router: &Router) -> PageIdentifier {
        match &router.current {
            Page::Intro(_) => PageIdentifier::Intro,
            Page::Login(_) => PageIdentifier::Login,
            Page::Register(_) => PageIdentifier::Register,
            Page::Admin(_) => PageIdentifier::Admin,
            Page::NonAdmin(_) => PageIdentifier::NonAdmin,
            Page::AddValidation(_) => PageIdentifier::AddValidation,
            Page::AddValidationSet(_) => PageIdentifier::AddValidationSet,
            Page::AddValidationRule(_) => PageIdentifier::AddValidationRule,
            Page::AddValidationRulePicker(_) => PageIdentifier::AddValidationRulePicker,
            Page::AddLogic(_) => PageIdentifier::AddLogic,
            Page::AddTable(_) => PageIdentifier::AddTable,
            Page::Import(_) => PageIdentifier::Admin,
            Page::Export(_) => PageIdentifier::Admin,
            Page::Form(path) => PageIdentifier::Form(path.clone()),
        }
    }

    pub fn apply_focus_intent(&mut self, intent: FocusIntent) {
        self.focus_manager.apply_client_focus_intent(intent);
    }

    pub fn focus(&self) -> &tui_pages::FocusManager<OverlayKind, OverlayPayload> {
        &self.focus_manager
    }
}
