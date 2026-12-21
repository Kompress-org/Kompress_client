impl DataProvider for AddTableState {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            14..=18 => &self.conversion_labels[index - 14],
            Self::RATE_COLUMN_FIELD_INDEX => &self.conversion_labels[5],
            19..=21 => &self.posting_labels[index - 19],
            25..=28 => &self.rate_labels[index - 25],
            Self::SCOPE_FIELD_INDEX => "Scope",
            Self::PROFILE_NAME_FIELD_INDEX => "Profile name",
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => "Accounting currency",
            Self::TABLE_NAME_FIELD_INDEX => "Table name",
            Self::COLUMN_NAME_FIELD_INDEX => "Column name",
            Self::COLUMN_TYPE_FIELD_INDEX => "Column type",
            Self::LINK_MODE_FIELD_INDEX => "Link mode",
            Self::OVERRIDABLE_FIELD_INDEX => "Overridable",
            Self::TEMPORAL_TYPE_FIELD_INDEX => "Temporal type",
            Self::GTIN_TYPE_FIELD_INDEX => "GTIN type",
            Self::COLUMN_INDEXING_FIELD_INDEX => "Indexing",
            Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX => "Quantity ledger",
            Self::COLUMN_ROUNDING_FIELD_INDEX => "Rounding",
            Self::COLUMN_CURRENCY_FIELD_INDEX => "Currency",
            Self::RATE_SOURCE_FIELD_INDEX => "Rate source",
            Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => "Initial foreign currencies",
            _ => "",
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::REQUIRED_FIELD_INDEX => &self.column_required_input,
            Self::CONVERT_FIELD_INDEX => &self.column_convert_input,
            Self::CONVERSION_TARGET_FIELD_INDEX => &self.conversion_target_input,
            Self::CONVERSION_NAME_FIELD_INDEX => &self.conversion_name_input,
            Self::CONVERSION_DATE_FIELD_INDEX => &self.conversion_date_input,
            Self::RATE_COLUMN_FIELD_INDEX => &self.rate_column_input,
            Self::OWNER_LINK_FIELD_INDEX => &self.owner_link_input,
            Self::OWNER_RATE_FIELD_INDEX => &self.owner_rate_input,
            Self::CONVERTED_POSTING_LINK => &self.converted_posting_link,
            Self::CONVERTED_POSTING_TARGET => &self.converted_posting_target,
            Self::POSTING_LINK_FIELD_INDEX => &self.posting_link_input,
            Self::POSTING_TARGET_FIELD_INDEX => &self.posting_target_input,
            Self::POSTING_DATE_FIELD_INDEX => &self.posting_date_input,
            Self::SCOPE_FIELD_INDEX => &self.scope_input,
            Self::PROFILE_NAME_FIELD_INDEX => &self.profile_name_input,
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => &self.accounting_currency,
            Self::TABLE_NAME_FIELD_INDEX => &self.table_name,
            Self::COLUMN_NAME_FIELD_INDEX => &self.column_name_input,
            Self::COLUMN_TYPE_FIELD_INDEX => &self.column_type_input,
            Self::LINK_MODE_FIELD_INDEX => &self.column_link_mode_input,
            Self::OVERRIDABLE_FIELD_INDEX => &self.column_overridable_input,
            Self::TEMPORAL_TYPE_FIELD_INDEX => &self.temporal_type_input,
            Self::GTIN_TYPE_FIELD_INDEX => &self.gtin_type_input,
            Self::COLUMN_INDEXING_FIELD_INDEX => &self.column_indexing_input,
            Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX => &self.column_quantity_ledger_input,
            Self::COLUMN_ROUNDING_FIELD_INDEX => &self.column_rounding_input,
            Self::COLUMN_CURRENCY_FIELD_INDEX => &self.column_currency_input,
            Self::RATE_SOURCE_FIELD_INDEX => &self.rate_source_id,
            Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => &self.initial_foreign_currencies,
            _ => "",
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::REQUIRED_FIELD_INDEX => self.column_required_input = value,
            Self::CONVERT_FIELD_INDEX => {
                self.column_convert_input = if self.conversion_available() { value } else { "no".to_string() };
                if self.conversion_enabled() && self.conversion_target_input.is_empty() {
                    self.conversion_target_input = self.conversion_target();
                }
            }
            Self::CONVERSION_TARGET_FIELD_INDEX => self.conversion_target_input = value,
            Self::CONVERSION_NAME_FIELD_INDEX => self.conversion_name_input = value,
            Self::CONVERSION_DATE_FIELD_INDEX => self.conversion_date_input = value,
            Self::RATE_COLUMN_FIELD_INDEX => {
                if let Some(rate) = self.rate(value.trim()).cloned() {
                    self.conversion_target_input = rate.target_currency;
                    self.conversion_date_input = rate.date_column;
                }
                self.rate_column_input = value;
            }
            Self::OWNER_LINK_FIELD_INDEX => {
                if self.owner_link_input != value { self.owner_rate_input.clear(); }
                self.owner_link_input = value;
            }
            Self::OWNER_RATE_FIELD_INDEX => {
                if let Some((_, rate)) = self.owner_rate_choices().iter().find(|(name, _)| name == value.trim()).cloned() {
                    if !rate.source_currency.is_empty() { self.column_currency_input = rate.source_currency; }
                    self.conversion_target_input = rate.target_currency;
                }
                self.owner_rate_input = value;
            }
            Self::CONVERTED_POSTING_LINK => self.converted_posting_link = value,
            Self::CONVERTED_POSTING_TARGET => self.converted_posting_target = value,
            Self::POSTING_LINK_FIELD_INDEX => self.posting_link_input = value,
            Self::POSTING_TARGET_FIELD_INDEX => self.posting_target_input = value,
            Self::POSTING_DATE_FIELD_INDEX => self.posting_date_input = value,
            Self::SCOPE_FIELD_INDEX => self.scope_input = value,
            Self::PROFILE_NAME_FIELD_INDEX => self.profile_name_input = value,
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX => self.accounting_currency = value,
            Self::TABLE_NAME_FIELD_INDEX => self.table_name = value,
            Self::COLUMN_NAME_FIELD_INDEX => self.column_name_input = value,
            Self::COLUMN_TYPE_FIELD_INDEX => {
                self.column_type_input = value;
                if !self.is_temporal_column_input() {
                    self.temporal_type_input.clear();
                }
                if !self.is_gtin_column_input() {
                    self.gtin_type_input.clear();
                }
            }
            Self::LINK_MODE_FIELD_INDEX => self.column_link_mode_input = value,
            Self::OVERRIDABLE_FIELD_INDEX => self.column_overridable_input = value,
            Self::TEMPORAL_TYPE_FIELD_INDEX => self.temporal_type_input = value,
            Self::GTIN_TYPE_FIELD_INDEX => self.gtin_type_input = value,
            Self::COLUMN_INDEXING_FIELD_INDEX => self.column_indexing_input = value,
            Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX => self.column_quantity_ledger_input = value,
            Self::COLUMN_ROUNDING_FIELD_INDEX => self.column_rounding_input = value,
            Self::COLUMN_CURRENCY_FIELD_INDEX => self.column_currency_input = value,
            Self::RATE_SOURCE_FIELD_INDEX => self.rate_source_id = value,
            Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => self.initial_foreign_currencies = value,
            _ => return,
        }

        self.has_unsaved_changes = true;
    }

    fn field_visibility(
        &self,
        field_index: usize,
        _context: FieldVisibilityContext,
    ) -> FieldVisibility {
        match field_index {
            Self::LINK_MODE_FIELD_INDEX => FieldVisibility::when(
                !self.rate_input() && FieldType::parse(&self.column_type_input).is_ok_and(|kind| kind.link_target().is_some())
                    || parse_projection_type(&self.column_type_input).is_some()),
            Self::OVERRIDABLE_FIELD_INDEX => FieldVisibility::when(self.overridable_available()),
            Self::REQUIRED_FIELD_INDEX => FieldVisibility::when(
                self.canonical_column_type_input().is_some_and(|kind|
                    FieldType::parse(&kind).is_ok_and(|kind| kind == FieldType::Date))),
            Self::CONVERT_FIELD_INDEX => FieldVisibility::when(
                FieldType::parse(&self.column_type_input).is_ok_and(|kind| kind.is_money())),
            Self::CONVERSION_TARGET_FIELD_INDEX => FieldVisibility::when(
                self.rate_input() || (self.conversion_enabled() && self.rate(self.rate_column_input.trim()).is_none())),
            Self::CONVERSION_DATE_FIELD_INDEX => FieldVisibility::when(
                (self.rate_input() && self.owner_rate_input.trim().is_empty())
                    || (self.conversion_enabled() && self.rate(self.rate_column_input.trim()).is_none())),
            Self::OWNER_LINK_FIELD_INDEX => FieldVisibility::when(!self.is_global() && self.link_columns().next().is_some()
                && (self.rate_input() || !self.owner_link_input.is_empty())),
            Self::OWNER_RATE_FIELD_INDEX => FieldVisibility::when(self.rate_input() && !self.owner_link_input.trim().is_empty()),
            Self::CONVERTED_POSTING_LINK => FieldVisibility::when(self.conversion_enabled() && self.posting_available()),
            Self::CONVERTED_POSTING_TARGET => FieldVisibility::when(self.conversion_enabled() && self.posting_available()
                && !self.converted_posting_link.trim().is_empty()),
            Self::CONVERSION_NAME_FIELD_INDEX | Self::RATE_COLUMN_FIELD_INDEX => FieldVisibility::when(self.conversion_enabled()),
            Self::POSTING_LINK_FIELD_INDEX => FieldVisibility::when(self.posting_available()),
            Self::POSTING_TARGET_FIELD_INDEX => FieldVisibility::when(self.posting_enabled()),
            Self::POSTING_DATE_FIELD_INDEX => FieldVisibility::when(self.posting_needs_date()),
            Self::PROFILE_NAME_FIELD_INDEX => {
                FieldVisibility::when(self.creating_new_profile && !self.is_global())
            }
            Self::ACCOUNTING_CURRENCY_FIELD_INDEX
            | Self::RATE_SOURCE_FIELD_INDEX
            | Self::INITIAL_FOREIGN_CURRENCIES_FIELD_INDEX => {
                FieldVisibility::when(self.creating_new_profile && !self.is_global())
            }
            Self::TEMPORAL_TYPE_FIELD_INDEX => {
                FieldVisibility::when(self.is_temporal_column_input())
            }
            Self::GTIN_TYPE_FIELD_INDEX => FieldVisibility::when(self.is_gtin_column_input()),
            Self::COLUMN_CURRENCY_FIELD_INDEX => FieldVisibility::when(self.is_money_column_input() || self.rate_input()),
            Self::COLUMN_ROUNDING_FIELD_INDEX => FieldVisibility::when(self.is_money_column_input()),
            _ => FieldVisibility::Visible,
        }
    }

    fn supports_suggestions(&self, field_index: usize) -> bool {
        if matches!(field_index, Self::LINK_MODE_FIELD_INDEX | Self::OVERRIDABLE_FIELD_INDEX | Self::REQUIRED_FIELD_INDEX | Self::CONVERT_FIELD_INDEX | Self::CONVERSION_TARGET_FIELD_INDEX | Self::CONVERSION_DATE_FIELD_INDEX
            | Self::OWNER_LINK_FIELD_INDEX | Self::OWNER_RATE_FIELD_INDEX | Self::CONVERTED_POSTING_LINK
            | Self::RATE_COLUMN_FIELD_INDEX | Self::POSTING_LINK_FIELD_INDEX | Self::POSTING_DATE_FIELD_INDEX) {
            return true;
        }
        field_index == Self::SCOPE_FIELD_INDEX
            || self.is_profile_name_field(field_index)
            || (self.creating_new_profile && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX)
            || (self.creating_new_profile && field_index == Self::RATE_SOURCE_FIELD_INDEX)
            || ((self.is_money_column_input() || self.rate_input()) && field_index == Self::COLUMN_CURRENCY_FIELD_INDEX)
            || field_index == Self::COLUMN_TYPE_FIELD_INDEX
            || (self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX)
            || (self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX)
            || field_index == Self::COLUMN_INDEXING_FIELD_INDEX
            || field_index == Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX
            || (self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX)
    }

    fn suggestion_trigger(&self, field_index: usize) -> SuggestionTrigger {
        if matches!(field_index, Self::LINK_MODE_FIELD_INDEX | Self::OVERRIDABLE_FIELD_INDEX | Self::REQUIRED_FIELD_INDEX | Self::CONVERT_FIELD_INDEX | Self::CONVERSION_TARGET_FIELD_INDEX | Self::CONVERSION_DATE_FIELD_INDEX
            | Self::OWNER_LINK_FIELD_INDEX | Self::OWNER_RATE_FIELD_INDEX | Self::CONVERTED_POSTING_LINK
            | Self::RATE_COLUMN_FIELD_INDEX | Self::POSTING_LINK_FIELD_INDEX | Self::POSTING_DATE_FIELD_INDEX) {
            return SuggestionTrigger::WhenFieldStarts;
        }
        if field_index == Self::SCOPE_FIELD_INDEX
            || self.is_profile_name_field(field_index)
            || (self.creating_new_profile && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX)
            || (self.creating_new_profile && field_index == Self::RATE_SOURCE_FIELD_INDEX)
            || ((self.is_money_column_input() || self.rate_input()) && field_index == Self::COLUMN_CURRENCY_FIELD_INDEX)
            || field_index == Self::COLUMN_TYPE_FIELD_INDEX
            || (self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX)
            || (self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX)
            || field_index == Self::COLUMN_INDEXING_FIELD_INDEX
            || field_index == Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX
            || (self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX)
        {
            SuggestionTrigger::WhenFieldStarts
        } else {
            SuggestionTrigger::None
        }
    }

    fn fetch_suggestions_sync(&self, field_index: usize, query: &str) -> Vec<SuggestionItem> {
        if field_index == Self::LINK_MODE_FIELD_INDEX {
            fixed_suggestions(query, &LinkMode::ALL.map(LinkMode::label))
        } else if field_index == Self::OWNER_RATE_FIELD_INDEX {
            let names = self.owner_rate_choices().iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>();
            fixed_suggestions(query, &names)
        } else if matches!(field_index, Self::POSTING_LINK_FIELD_INDEX | Self::OWNER_LINK_FIELD_INDEX | Self::CONVERTED_POSTING_LINK) {
            self.link_columns().filter(|column| column.name.to_lowercase().starts_with(&query.to_lowercase()))
                .map(|column| SuggestionItem { display_text: column.name.clone(), value_to_store: column.name.clone() }).collect()
        } else if field_index == Self::CONVERSION_DATE_FIELD_INDEX || field_index == Self::POSTING_DATE_FIELD_INDEX {
            self.required_dates().filter(|column| column.name.to_lowercase().starts_with(&query.to_lowercase()))
                .map(|column| SuggestionItem { display_text: column.name.clone(), value_to_store: column.name.clone() }).collect()
        } else if field_index == Self::RATE_COLUMN_FIELD_INDEX {
            let rates = self.columns.iter().filter(|column| column.exchange_rate.is_some())
                .map(|column| column.name.as_str()).collect::<Vec<_>>();
            fixed_suggestions(query, &rates)
        } else if field_index == Self::CONVERSION_TARGET_FIELD_INDEX {
            currency_suggestions(query)
        } else if field_index == Self::REQUIRED_FIELD_INDEX || field_index == Self::OVERRIDABLE_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if field_index == Self::CONVERT_FIELD_INDEX {
            fixed_suggestions(query, if self.conversion_available() { INDEXING_VALUES } else { &["no"] })
        } else if field_index == Self::SCOPE_FIELD_INDEX {
            fixed_suggestions(query, &["profile", "global"])
        } else if self.is_profile_name_field(field_index) {
            profile_name_suggestions(query, &self.available_profiles)
        } else if self.creating_new_profile && field_index == Self::ACCOUNTING_CURRENCY_FIELD_INDEX
        {
            currency_suggestions(query)
        } else if (self.is_money_column_input() || self.rate_input()) && field_index == Self::COLUMN_CURRENCY_FIELD_INDEX {
            currency_suggestions(query)
        } else if field_index == Self::COLUMN_TYPE_FIELD_INDEX {
            let mut suggestions = column_type_suggestions_sync(query, &self.available_column_types);
            let needle = query.to_ascii_lowercase();
            let rate_label = crate::tr!("conversion-rate-definition");
            let rate_type = FieldType::ExchangeRates(ExchangeRatesField::Rate).to_string();
            suggestions.retain(|entry| entry.value_to_store != rate_type);
            if self.supports_column_type(&rate_type)
                && (rate_label.to_lowercase().contains(&needle) || rate_type.contains(&needle)) {
                suggestions.push(SuggestionItem { display_text: rate_label, value_to_store: rate_type });
            }
            suggestions.extend(self.relation_tables.iter().filter(|name| name.as_str() != RATE_EVIDENCE).filter_map(|table| {
                let value = format!("link({table})");
                (needle.is_empty() || value.starts_with(&needle)).then(|| SuggestionItem {
                    display_text: value.clone(),
                    value_to_store: value,
                })
            }));
            suggestions.extend(self.link_columns().filter_map(|column| {
                FieldType::parse(&column.data_type)
                    .is_ok_and(|kind| kind.link_target().is_some())
                    .then(|| {
                        let value = format!("from({}.)", column.name);
                        SuggestionItem {
                            display_text: format!("from({}.<column>)", column.name),
                            value_to_store: value,
                        }
                    })
                    .filter(|suggestion| {
                        needle.is_empty() || suggestion.value_to_store.starts_with(&needle)
                    })
            }));
            suggestions
        } else if self.is_temporal_column_input() && field_index == Self::TEMPORAL_TYPE_FIELD_INDEX
        {
            grouped_type_suggestions(query, "temporal", &self.available_column_types)
        } else if self.is_gtin_column_input() && field_index == Self::GTIN_TYPE_FIELD_INDEX {
            grouped_type_suggestions(query, "gtin", &self.available_column_types)
        } else if field_index == Self::COLUMN_INDEXING_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if field_index == Self::COLUMN_QUANTITY_LEDGER_FIELD_INDEX {
            fixed_suggestions(query, INDEXING_VALUES)
        } else if self.is_money_column_input() && field_index == Self::COLUMN_ROUNDING_FIELD_INDEX {
            fixed_suggestions(query, ROUNDING_VALUES)
        } else {
            Vec::new()
        }
    }
}

fn fixed_suggestions(query: &str, values: &[&str]) -> Vec<SuggestionItem> {
    let query = query.to_ascii_lowercase();
    values
        .iter()
        .filter(|value| query.is_empty() || value.to_ascii_lowercase().starts_with(&query))
        .map(|value| SuggestionItem {
            display_text: (*value).to_string(),
            value_to_store: (*value).to_string(),
        })
        .collect()
}
