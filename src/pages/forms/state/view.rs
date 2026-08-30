impl FormState {
    pub fn current_mode(&self) -> AppMode {
        self.app_mode
    }

    // Add missing methods that used to come from CanvasState trait
    pub fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_changes
    }

    pub fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.has_unsaved_changes = changed;
    }

    #[cfg(feature = "validation")]
    pub fn set_validation_rules(
        &mut self,
        field_validations: Vec<Option<ValidationConfig>>,
        server_validations: Vec<Option<FieldValidation>>,
    ) {
        if field_validations.len() == self.fields.len()
            && server_validations.len() == self.fields.len()
        {
            self.field_validations = field_validations;
            self.server_validations = server_validations;
        } else {
            tracing::warn!(
                "Validation config count {}/{} != field count {} for {}.{}",
                field_validations.len(),
                server_validations.len(),
                self.fields.len(),
                self.profile_name,
                self.table_name
            );
        }
    }

    #[cfg(feature = "validation")]
    pub fn server_validation(&self, index: usize) -> Option<&FieldValidation> {
        self.server_validations.get(index)?.as_ref()
    }

    pub fn max_input_width_for_field(&self, index: usize) -> Option<u16> {
        self.validation_max_input_width_for_field(index)
    }

    #[cfg(feature = "validation")]
    fn validation_max_input_width_for_field(&self, index: usize) -> Option<u16> {
        let validation = self.server_validation(index)?;
        let limits = validation.limits.as_ref()?;
        if limits.max == 0 {
            return None;
        }

        let mask_literal_width = validation
            .mask
            .as_ref()
            .and_then(|mask| {
                let mut input_chars = mask.input_char.chars();
                let input_char = input_chars.next()?;
                input_chars.next().is_none().then(|| {
                    mask.pattern
                        .chars()
                        .filter(|ch| *ch != input_char)
                        .map(|ch| ch.width().unwrap_or(0) as u32)
                        .sum::<u32>()
                })
            })
            .unwrap_or(0);

        Some(
            limits
                .max
                .saturating_add(mask_literal_width)
                .min(u16::MAX as u32) as u16,
        )
    }

    #[cfg(not(feature = "validation"))]
    fn validation_max_input_width_for_field(&self, _index: usize) -> Option<u16> {
        None
    }

    // This is the MAPPING.
    // It figures out what the focus index means for this specific page.
    pub fn map_focus(&self, focus_index: usize) -> FocusTarget {
        if focus_index < self.fields.len() {
            FocusTarget::CanvasField(focus_index)
        } else {
            // TODO form have no buttons this never happens, fix later i dont have metal focus rn
            tracing::debug!("something is wrong bro");
            FocusTarget::CanvasField(focus_index)
        }
    }
}
