// src/interaction/orchestrator/logic.rs

use crate::focus_manager::FocusIntent;
use crate::focus_manager::{FocusManagerExt, OverlayKind, OverlayPayload};

pub struct InputOrchestrator<'a> {
    pub focus_manager: &'a mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
}

impl<'a> InputOrchestrator<'a> {
    pub fn new(
        focus_manager: &'a mut tui_pages::FocusManager<OverlayKind, OverlayPayload>,
    ) -> Self {
        Self { focus_manager }
    }

    pub fn apply_focus_intent(&mut self, intent: FocusIntent) {
        self.focus_manager.apply_client_focus_intent(intent);
    }

    pub fn focus(&self) -> &tui_pages::FocusManager<OverlayKind, OverlayPayload> {
        &self.focus_manager
    }
}
