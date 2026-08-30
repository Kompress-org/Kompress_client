impl AddLogicPageState {
    pub fn new(
        profile_name: String,
        table_id: i64,
        table_name: String,
        target_column: String,
    ) -> Self {
        let state = AddLogicState {
            profile_name,
            selected_table_id: Some(table_id),
            selected_table_name: Some(table_name),
            target_column,
            ..AddLogicState::default()
        };
        let editor = FormEditor::new(state.clone());
        let script_editor = Self::build_script_editor(&state);
        Self {
            state,
            editor,
            script_editor,
            script_editor_fullscreen: false,
        }
    }

    fn build_script_editor(state: &AddLogicState) -> TextAreaState<AddLogicScriptProvider> {
        let mut provider = AddLogicScriptProvider::from_text(state.script_content.clone());
        provider.sync_context(
            state.selected_table_name.clone(),
            state.linked_table_names.clone(),
            state.available_table_names.clone(),
            state.table_relationships.clone(),
            state.table_columns_by_table.clone(),
            state.table_column_types_by_table.clone(),
        );

        let mut editor = TextAreaState::with_provider(provider);
        editor.set_placeholder(
            "Write Steel script with @column, @add(link.column amount), or @sub(link.column amount)",
        );
        editor.use_wrap();
        editor.set_wrap_indent_cols(4);
        editor
    }

    pub(crate) fn sync_script_editor_context_from_state(&mut self) {
        self.script_editor.data_provider_mut().sync_context(
            self.state.selected_table_name.clone(),
            self.state.linked_table_names.clone(),
            self.state.available_table_names.clone(),
            self.state.table_relationships.clone(),
            self.state.table_columns_by_table.clone(),
            self.state.table_column_types_by_table.clone(),
        );
    }

    pub fn sync_from_editor(&mut self) {
        self.state = self.editor.data_provider().clone();
        self.sync_script_content();
        self.sync_script_editor_context_from_state();
    }

    pub fn sync_editor_from_state(&mut self) {
        *self.editor.data_provider_mut() = self.state.clone();
        self.script_editor
            .set_text(self.state.script_content.clone());
        self.sync_script_editor_context_from_state();
    }

    fn sync_script_content(&mut self) {
        self.state.script_content = self.script_editor.text();
    }

    fn mark_script_changed(&mut self) {
        self.sync_script_content();
        self.state.has_unsaved_changes = true;
    }

    fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
        text.char_indices()
            .nth(char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(text.len())
    }

    fn reference_insert_text(line: &str, cursor: usize, reference: &str) -> String {
        let chars = line.chars().collect::<Vec<_>>();
        let cursor = cursor.min(chars.len());
        let previous = cursor.checked_sub(1).and_then(|index| chars.get(index));
        let next = chars.get(cursor);

        let mut insert_text = String::new();
        if previous.is_some_and(|ch| *ch != ' ') {
            insert_text.push(' ');
        }

        insert_text.push_str(reference);

        if !reference.ends_with('.') && next.is_some_and(|ch| *ch != ' ') {
            insert_text.push(' ');
        }

        insert_text
    }

    fn reference_insert_cursor(line: &str, cursor: usize) -> usize {
        let chars = line.chars().collect::<Vec<_>>();
        let cursor = cursor.min(chars.len());
        let Some(current) = chars.get(cursor).copied() else {
            return cursor;
        };

        if current == ' ' {
            return cursor;
        }

        let previous = cursor.checked_sub(1).and_then(|index| chars.get(index));
        if matches!(current, ')' | ']' | '}') && previous.is_some_and(|ch| *ch == ' ') {
            return cursor;
        }

        if matches!(current, ')' | ']' | '}') {
            return cursor + 1;
        }

        let mut insert_cursor = cursor + 1;
        while insert_cursor < chars.len() {
            let ch = chars[insert_cursor];
            if ch == ' ' || matches!(ch, ')' | ']' | '}') {
                break;
            }
            insert_cursor += 1;
        }

        insert_cursor
    }

    pub fn insert_script_reference(&mut self, reference: &str) {
        if !self.script_editor_fullscreen {
            self.enter_script_editor();
        }

        let line_idx = self.script_editor.current_field();
        let line = self.script_editor.current_text().to_string();
        let cursor = self
            .script_editor
            .cursor_position()
            .min(line.chars().count());
        let insert_cursor = Self::reference_insert_cursor(&line, cursor);
        let byte_idx = Self::char_to_byte_idx(&line, insert_cursor);
        let insert_text = Self::reference_insert_text(&line, insert_cursor, reference);
        let mut updated_line = line;
        updated_line.insert_str(byte_idx, &insert_text);

        self.script_editor
            .data_provider_mut()
            .set_field_value(line_idx, updated_line);
        let inserted_cursor = if reference.ends_with(" via )") {
            insert_cursor + insert_text.chars().count() - 1
        } else {
            insert_cursor + insert_text.chars().count()
        };
        self.script_editor.set_cursor_position(inserted_cursor);
        self.script_editor.dismiss_suggestions();
        self.mark_script_changed();
        if reference.ends_with('.') {
            self.script_editor.check_suggestion_trigger();
        }
    }

}
