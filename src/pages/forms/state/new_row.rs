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
        self.last_row_values = self
            .fields
            .iter()
            .zip(self.values.iter())
            .map(|(field, value)| (field.data_key.clone(), value.clone()))
            .collect();
    }

    /// Fill the fields of a blank row from their configured rules.
    ///
    /// Written with `mark_unsaved`, on top of the filter-locked values and the
    /// defaults `reset_to_empty` installs, so a carried row is one the user can
    /// still walk away from.
    fn apply_carry_rules(&mut self) {
        if self.carry_rules.is_empty() {
            return;
        }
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
        let resolved = resolve_new_row_values(
            &fields,
            &self.carry_rules,
            &NewRowSources {
                last_row: &self.last_row_values,
                sticky: &self.sticky_values,
                today: &today.to_string(),
            },
        );

        for (index, value) in resolved.into_iter().enumerate() {
            let Some(value) = value else {
                continue;
            };
            let rule = self
                .carry_rules
                .get(self.fields[index].data_key.as_str())
                .copied();
            // The resolver works in plain text; a temporal field needs today
            // written the way it displays it.
            let value = match rule {
                Some(FieldBehaviour::Today) => self.today_for_field(index, today),
                _ => value,
            };
            if value.is_empty() && rule != Some(FieldBehaviour::Clear) {
                continue;
            }
            self.set_field_value_with_mode(index, value, true);
        }
    }

    /// Fields a new row's rules may write: everything the user could type into
    /// themselves.
    fn is_carry_writable(&self, index: usize) -> bool {
        self.fields
            .get(index)
            .is_some_and(|field| !field.is_computed)
            && !self.is_filter_locked_field(index)
            && !self.is_reference_display(index)
            && !self.is_child_reference(index)
            && !self.server_owned_fields.contains(&index)
    }

    pub fn apply_child_carry_values(&mut self, values: &HashMap<String, String>) -> Result<(), String> {
        if self.id != 0 {
            return Err("Child carry can only fill a new entry".to_string());
        }
        let resolved = values.iter().map(|(key, stored)| {
            let index = self.fields.iter().position(|field| field.data_key == *key)
                .ok_or_else(|| format!("Child carry target field not found: {key}"))?;
            if !self.is_carry_writable(index) {
                return Err(format!("Child carry target is not editable: {key}"));
            }
            let value = self.editor_value_from_server(index, stored)
                .map_err(|error| format!("Child carry target {key}: {error}"))?;
            self.canonical_server_value(index, &value)
                .map_err(|error| format!("Child carry target {key}: {error}"))?;
            Ok((index, value))
        }).collect::<Result<Vec<_>, String>>()?;
        for (index, value) in resolved {
            self.set_field_value_with_mode(index, value, true);
        }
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
            .map_or_else(jiff::Zoned::now, |timezone| {
                jiff::Zoned::now().with_time_zone(timezone)
            })
            .date()
    }

    /// Everything [`FormState::begin_new_row`] reads when it fills a new row,
    /// hashed. Two forms with the same fingerprint would build the same new row,
    /// so anything cached off a new row can be kept until this moves.
    ///
    /// It lives here because this is what knows the full set of inputs: the
    /// rules, the three sources they draw from, and — for a `today` rule — the
    /// date, which moves on its own at midnight with nothing else changing.
    pub fn new_row_fingerprint(&self) -> u64 {
        self.new_row_fingerprint_on(self.today_date())
    }

    fn new_row_fingerprint_on(&self, today: civil::Date) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.id.hash(&mut hasher);
        self.edit_version.hash(&mut hasher);
        self.carry_rules.hash(&mut hasher);
        hash_sorted(&self.sticky_values, &mut hasher);
        hash_sorted(&self.last_row_values, &mut hasher);
        if let Some(filter) = &self.active_filter {
            hash_sorted(&filter.locked_values, &mut hasher);
        }
        // Only where a rule actually reads the clock: a form without one must
        // not rebuild everything it caches once a day for no reason.
        if self
            .carry_rules
            .values()
            .any(|rule| *rule == FieldBehaviour::Today)
        {
            today.to_string().hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Today written the way this field displays it: a date field takes the
    /// date, a date-and-time field the start of the day, a time-only field
    /// nothing at all.
    fn today_for_field(&self, index: usize, today: civil::Date) -> String {
        let Some(semantic) = self
            .field_semantics
            .get(index)
            .and_then(|semantic| *semantic)
        else {
            return today.to_string();
        };
        let ClientFieldSemantic::Jiff(jiff) = semantic else {
            return today.to_string();
        };
        let canonical = match jiff.field_type() {
            JiffFieldType::Date => today.to_string(),
            JiffFieldType::Time { .. } => return String::new(),
            _ => today.to_datetime(civil::Time::midnight()).to_string(),
        };
        semantic.presentation_value(&canonical)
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
