// src/interaction/orchestrator/logic.rs

use crate::focus_manager::FocusIntent;
use crate::focus_manager::KeyMode;
use crate::focus_manager::{FocusManagerExt, FocusTarget, OverlayKind, OverlayPayload};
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
        use crate::focus_manager::target::{KeyMode, ModeHint};

        let hint = self
            .focus_manager
            .current_target()
            .map(|t| t.mode_hint())
            .unwrap_or(ModeHint::Stack(&[KeyMode::General, KeyMode::Global]));

        match hint {
            ModeHint::Canvas(suffix) => {
                // Check actual editor mode based on current page
                let primary = self.get_editor_mode(app_state, router);
                std::iter::once(primary)
                    .chain(suffix.iter().copied())
                    .map(|m| m.as_str().to_string())
                    .collect()
            }
            ModeHint::Stack(modes) => modes.iter().map(|m| m.as_str().to_string()).collect(),
        }
    }

    fn get_editor_mode(&self, app_state: &AppState, router: &Router) -> KeyMode {
        use crate::focus_manager::target::KeyMode;
        use tui_pages::canvas::AppMode;

        let mode = match &router.current {
            Page::Login(p) => p.editor.mode(),
            Page::Register(p) => p.editor.mode(),
            Page::AddTable(p) => p.editor.mode(),
            Page::AddValidation(p) => p.editor.mode(),
            Page::AddValidationSet(p) => p.editor.mode(),
            Page::AddValidationRule(p) => p.editor.mode(),
            Page::AddLogic(p) => p.input_mode(self.focus_manager.current_target().as_ref()),
            Page::Import(p) => p.editor.mode(),
            Page::Export(p) => p.editor.mode(),
            Page::Form(path) => app_state
                .editor_for_path_ref(path)
                .map(|e| e.mode())
                .unwrap_or(AppMode::Nor),
            _ => AppMode::Nor,
        };

        match mode {
            AppMode::Ins => KeyMode::Ins,
            AppMode::Sel => KeyMode::Sel,
            _ => KeyMode::Nor,
        }
    }

    fn accepts_text_input(&self, app_state: &AppState, router: &Router) -> bool {
        match self.focus_manager.current_target() {
            Some(FocusTarget::CommandBar)
            | Some(FocusTarget::FindFilePalette)
            | Some(FocusTarget::Picker)
            | Some(FocusTarget::SearchPalette) => true,
            Some(FocusTarget::CanvasField(_)) | Some(FocusTarget::InternalCanvasField(_)) => {
                matches!(self.get_editor_mode(app_state, router), KeyMode::Ins)
            }
            _ => false,
        }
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
