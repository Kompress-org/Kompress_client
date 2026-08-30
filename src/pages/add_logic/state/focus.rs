impl AddLogicPageState {
    pub fn input_mode(&self, focus: Option<&FocusTarget>) -> AppMode {
        match focus {
            Some(FocusTarget::InternalCanvasField(field))
                if *field == SCRIPT_PREVIEW_FIELD_INDEX && self.script_editor_fullscreen =>
            {
                self.script_editor.mode()
            }
            Some(FocusTarget::CanvasField(_)) => self.editor.mode(),
            _ => AppMode::Nor,
        }
    }

    pub fn is_script_preview_focus(&self, focus: Option<&FocusTarget>) -> bool {
        self.is_script_preview_section_focus(focus) || self.is_script_editor_focus(focus)
    }

    pub fn is_script_preview_section_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::Section(section))
                if *section == AddLogicSection::ScriptPreview as usize
        )
    }

    pub fn is_script_editor_focus(&self, focus: Option<&FocusTarget>) -> bool {
        matches!(
            focus,
            Some(FocusTarget::InternalCanvasField(field))
                if *field == SCRIPT_PREVIEW_FIELD_INDEX
        )
    }

    pub fn preview_focus_target(&self) -> FocusTarget {
        FocusTarget::Section(AddLogicSection::ScriptPreview as usize)
    }

    pub fn script_editor_focus_target(&self) -> FocusTarget {
        FocusTarget::InternalCanvasField(SCRIPT_PREVIEW_FIELD_INDEX)
    }

    pub fn previous_canvas_focus_before_preview(&self) -> FocusTarget {
        FocusTarget::CanvasField(SCRIPT_PREVIEW_FIELD_INDEX.saturating_sub(1))
    }

    pub fn handle_editor_boundary(&self, boundary: BoundaryExit) -> FocusIntent {
        match boundary {
            BoundaryExit::Top => FocusIntent::ExitCanvasBackward,
            BoundaryExit::Bottom => crate::focus_manager::focus_set(self.preview_focus_target()),
        }
    }

    pub fn profile_name(&self) -> &str {
        &self.state.profile_name
    }

    pub fn selected_table_name(&self) -> Option<&String> {
        self.state.selected_table_name.as_ref()
    }

    pub fn is_script_editor_active(&self) -> bool {
        self.script_editor_fullscreen
    }

    pub fn enter_script_editor(&mut self) {
        let _ = self.script_editor.exit_edit_mode();
        self.script_editor.dismiss_suggestions();
        self.script_editor_fullscreen = true;
    }

    pub fn enter_script_insert_mode(&mut self) {
        self.script_editor.enter_edit_mode();
    }

    pub fn enter_script_append_mode(&mut self) {
        self.script_editor.enter_append_mode();
    }

    pub fn exit_script_editor(&mut self) {
        let _ = self.script_editor.exit_edit_mode();
        self.script_editor.dismiss_suggestions();
        self.sync_script_content();
        self.script_editor_fullscreen = false;
    }

    pub fn handle_key_event(
        &mut self,
        key_event: crossterm::event::KeyEvent,
    ) -> tui_pages::canvas::KeyEventOutcome {
        self.editor.handle_key_event(key_event)
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.state.has_unsaved_changes = changed;
    }

}
