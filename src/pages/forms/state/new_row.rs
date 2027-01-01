impl FormState {
    /// Put the form on a fresh new row.
    ///
    /// Every route into a new entry — navigating past the last row, opening an
    /// empty table, reverting, the picker — goes through here so they all end up
    /// in the same state: the row blanked, then the values a new row must always
    /// carry put back on top. Values restored here are deliberately written after
    /// the baseline is synced, so the row reads as unsaved.
    pub fn begin_new_row(&mut self) {
        self.remember_row_left();
        self.reset_to_empty();
        self.apply_filter_locked_values();
        self.apply_carry_rules();
    }

    /// Keep the row being blanked as the one a new row carries from — but only
    /// when it is a saved row. Clearing a new entry and starting it over must
    /// carry the same values rather than incrementing off its own.
    fn remember_row_left(&mut self) {
        if self.id == 0 {
            return;
        }
        self.last_row_values.clone_from(&self.stored_row_data);
        self.last_row_values.extend(self.fields.iter()
            .zip(self.values.iter())
            .enumerate()
            .filter(|(index, _)| !self.child_references.contains_key(index))
            .map(|(_, (field, value))| (field.data_key.clone(), value.clone())));
    }

    /// Fill the fields of a blank row from their configured rules.
    ///
    /// Written with `mark_unsaved`, on top of the filter-locked values and the
    /// defaults `reset_to_empty` installs, so a carried row is one the user can
    /// still walk away from.
    fn apply_carry_rules(&mut self) {
        let Some(rules) = carry_fields(self.carry_rules.effective(), &CarryDestination::This) else {
            return;
        };
        let today = self.today_date();
        let fields = self
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| NewRowField {
                data_key: &field.data_key,
                current: &self.values[index],
                writable: self.is_carry_writable(index),
            })
            .collect::<Vec<_>>();
        let last_row = rules.values().filter_map(CarryRule::source).filter_map(|key| {
            let value = self.last_row_values.get(key).filter(|value| !value.is_empty())?;
            let Some(index) = self.fields.iter().position(|field| field.data_key == key) else {
                return Some((key.to_string(), value.clone()));
            };
            match self.canonical_server_value(index, value) {
                Ok(value) => Some((key.to_string(), value)),
                Err(error) => {
                    tracing::warn!("Could not carry source field {key}: {error}");
                    None
                }
            }
        }).collect();
        let resolved = resolve_new_row_values(
            &fields,
            rules,
            &NewRowSources {
                last_row: &last_row,
                sticky: &self.sticky_values,
                today: &today.to_string(),
            },
        );

        let resolved = resolved.into_iter().enumerate().filter_map(|(index, value)| {
            let value = value?;
            let field = &self.fields[index];
            let rule = &rules[&field.data_key];
            let kind = rule.kind();
            if !kind.fits(&field.field_type) {
                tracing::warn!("The {} rule does not fit {}", kind.as_str(), field.data_key);
                return None;
            }
            let value = match rule {
                CarryRule::Today => self.today_for_field(index, today),
                CarryRule::Copy { .. } | CarryRule::Increment { .. } => {
                    match self.editor_value_from_server(index, &value) {
                        Ok(value) => value,
                        Err(error) => {
                            tracing::warn!("Could not carry field {}: {error}", field.data_key);
                            return None;
                        }
                    }
                }
                _ => value,
            };
            (!value.is_empty() || *rule == CarryRule::Clear).then_some((index, value))
        }).collect::<Vec<_>>();
        for (index, value) in resolved {
            self.assign_new_row_value(index, value);
        }
    }

    /// An explicit carry or locked input supplies a value for the new row.
    /// Passive source hydration never comes through this path.
    fn assign_new_row_value(&mut self, index: usize, value: String) {
        self.set_field_value_with_mode(index, value.clone(), true);
        if self.id != 0 || self.is_search || self.values.get(index) != Some(&value) {
            return;
        }
        if value.is_empty() {
            super::scripts::reset_value_override(self, index);
        } else {
            super::scripts::mark_value_override(self, index);
        }
    }

    /// Fields a new row's rules may write: everything the user could type into
    /// themselves.
    pub fn is_carry_writable(&self, index: usize) -> bool {
        self.fields
            .get(index)
            .is_some_and(|field| !field.is_computed)
            && !self.is_filter_locked_field(index)
            && !self.is_reference_display(index)
            && !self.is_child_reference(index)
            && !self.server_owned_fields.contains(&index)
    }

    pub fn apply_carry_transfer(
        &mut self,
        rules: &BTreeMap<String, CarryRule>,
        sources: &HashMap<String, String>,
    ) -> Result<(), String> {
        if self.id != 0 { return Err("Carry rules can only fill a new entry".to_string()); }
        let mut next = self.clone();
        for (key, rule) in rules {
            let index = next.fields.iter().position(|field| field.data_key == *key)
                .ok_or_else(|| format!("Carry destination field not found: {key}"))?;
            if !next.is_carry_writable(index) {
                return Err(format!("Carry destination is locked or computed: {key}"));
            }
            if !rule.kind().fits(&next.fields[index].field_type) {
                return Err(format!("The {} rule does not fit {key}", rule.kind().as_str()));
            }
            let source = rule.source().and_then(|source| sources.get(source));
            let value = match rule {
                CarryRule::Copy { .. } => source.cloned(),
                CarryRule::Increment { .. } => source.and_then(|value| {
                    crate::pages::forms::behaviour::increment_trailing_number(value)
                }),
                CarryRule::Sticky => next.sticky_values.get(key).cloned(),
                CarryRule::Today => Some(next.today_for_field(index, next.today_date())),
                CarryRule::Clear => Some(String::new()),
            };
            if let Some(value) = value {
                let value = if rule.source().is_some() {
                    next.editor_value_from_server(index, &value)?
                } else { value };
                next.canonical_server_value(index, &value)?;
                next.assign_new_row_value(index, value);
            }
        }
        *self = next;
        Ok(())
    }

    /// Record what the user just entered so a `sticky` rule can hand it back on
    /// a later row. Only the editor's own write path calls this, so a value put
    /// there by a script, a filter or a rule never counts as something typed.
    fn remember_sticky_value(&mut self, index: usize) {
        if self.is_filter_locked_field(index) {
            return;
        }
        let Some((data_key, value)) = self
            .fields
            .get(index)
            .zip(self.values.get(index))
            .filter(|(_, value)| !value.is_empty())
            .map(|(field, value)| (field.data_key.clone(), value.clone()))
        else {
            return;
        };
        self.sticky_values.insert(data_key, value);
    }

    /// Today in the timezone this user's rows are stamped in.
    fn today_date(&self) -> civil::Date {
        self.user_timezone
            .as_deref()
            .and_then(|timezone| jiff::tz::TimeZone::get(timezone).ok())
            .map_or_else(jiff::ZonedDateTime::now, |timezone| {
                jiff::ZonedDateTime::now().with_time_zone(timezone)
            })
            .date()
    }

    /// Today written the way this date field displays it.
    fn today_for_field(&self, index: usize, today: civil::Date) -> String {
        match self.field_semantics.get(index).and_then(Option::as_ref) {
            Some(semantic) => semantic.presentation_value(&today.to_string()),
            None => today.to_string(),
        }
    }

    pub fn is_filter_locked_field(&self, field_index: usize) -> bool {
        self.fields
            .get(field_index)
            .and_then(|field| {
                self.active_filter
                    .as_ref()?
                    .locked_values
                    .get(&field.data_key)
            })
            .is_some()
    }

    fn filter_allows_value(&self, field_index: usize, value: &str) -> bool {
        self.fields
            .get(field_index)
            .and_then(|field| {
                self.active_filter
                    .as_ref()?
                    .locked_values
                    .get(&field.data_key)
            })
            .is_none_or(|locked_value| locked_value == value)
    }

}
