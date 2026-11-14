impl FormState {
    pub fn deactivate_autocomplete(&mut self) {
        self.autocomplete_active = false;
        self.autocomplete_suggestions.clear();
        self.selected_suggestion_index = None;
        self.autocomplete_loading = false;
    }

    /// The key this table's persisted form-navigation rules are filed under.
    /// It uses the profile the server stores the table in, so a global table
    /// opened through any profile shares one rule set.
    pub fn navigation_path(&self) -> String {
        format!("{}/{}", self.owner_profile, self.table_name)
    }

    /// Build automatic data-menu rows for the active field. Specialized fields
    /// include parsed semantic data; every other column still reports its type.
    pub fn semantic_data_menu(
        &self,
        field_index: usize,
    ) -> Option<(String, Vec<(String, String)>)> {
        if let Some(menu) = self.conversion_data_menu(field_index) {
            return Some(menu);
        }
        let field = self.fields.get(field_index)?;
        if self.table_name == "journal_books" && field.data_key == "accounting_period_id" {
            let mut rows = vec![("Type".to_string(), "Accounting period".to_string())];
            if let Some(id) = self.pending_accounting_period_id() {
                rows.push(("ID".to_string(), id.to_string()));
                if let Some(period) = self.accounting_period_details.as_ref().filter(|period| period.id == id) {
                    rows.push(("Start".to_string(), period.start.to_string()));
                    rows.push(("End".to_string(), period.end.to_string()));
                    rows.push(("Status".to_string(), match period.status {
                        AccountingPeriodStatus::Open => "Open",
                        AccountingPeriodStatus::Closed => "Closed",
                        AccountingPeriodStatus::Unspecified => unreachable!("period status is validated when loaded"),
                    }.to_string()));
                } else {
                    rows.push(("Details".to_string(), "Unavailable".to_string()));
                }
            }
            return Some((field.display_name.clone(), rows));
        }
        if field.is_link {
            let mut rows = vec![("Type".to_string(), field.field_type.to_string())];
            if let Some(link) = self.resolved_links.get(&field.data_key) {
                let saved = link.saved.as_ref()?;
                rows.push(("Saved version".to_string(), saved.version.to_string()));
                let status = ResolvedTableLinkStatus::try_from(link.status)
                    .unwrap_or(ResolvedTableLinkStatus::Unavailable);
                rows.push((
                    "Status".to_string(),
                    match status {
                        ResolvedTableLinkStatus::Current => "Current".to_string(),
                        ResolvedTableLinkStatus::Superseded => {
                            "Newer version available".to_string()
                        }
                        ResolvedTableLinkStatus::Unavailable => {
                            "Current row unavailable".to_string()
                        }
                        ResolvedTableLinkStatus::Deleted => "Current row deleted".to_string(),
                        ResolvedTableLinkStatus::Restricted => {
                            "Target details restricted".to_string()
                        }
                    },
                ));

                let newer = link.newer.as_ref();
                if let Some(newer) = newer {
                    rows.push(("Current version".to_string(), newer.version.to_string()));
                }
                let changed = newer
                    .map(|newer| newer.changed_fields.iter().collect::<HashSet<_>>())
                    .unwrap_or_default();
                let columns = saved
                    .data
                    .keys()
                    .chain(newer.into_iter().flat_map(|newer| newer.data.keys()))
                    .filter(|column| !matches!(column.as_str(), "id" | "deleted" | "row_revision"))
                    .collect::<BTreeSet<_>>();
                for column in columns {
                    let saved_value = saved.data.get(column).cloned().unwrap_or_default();
                    let current = newer
                        .and_then(|newer| newer.data.get(column))
                        .cloned()
                        .unwrap_or_default();
                    if changed.contains(column) {
                        rows.push((
                            format!("{column} changed"),
                            format!("{saved_value} → {current}"),
                        ));
                    } else {
                        rows.push((column.clone(), saved_value));
                    }
                }
            }
            return Some((field.display_name.clone(), rows));
        }
        let raw = self.values.get(field_index)?.as_str();
        let semantic = self.field_semantics.get(field_index)?.as_ref().copied();
        let Some(semantic) = semantic else {
            return Some((
                field.display_name.clone(),
                vec![("Type".to_string(), field.field_type.to_string())],
            ));
        };
        let diagnostics = semantic.semantic().diagnostics(raw);

        let mut rows = vec![("Type".to_string(), field.field_type.to_string())];

        if !raw.trim().is_empty() && diagnostics.is_empty() {
            if matches!(
                semantic,
                ClientFieldSemantic::Jiff(field)
                    if field.field_type().requires_authenticated_user_timezone()
            ) {
                rows.push((
                    "Timezone".to_string(),
                    self.user_timezone
                        .clone()
                        .unwrap_or_else(|| "Unavailable".to_string()),
                ));
            }
            rows.extend(semantic.data_facts(raw));
        } else if !raw.trim().is_empty() {
            if let ClientFieldSemantic::Gtin(gtin) = semantic {
                if let Some(repair) = gtin_repair_fact(gtin, raw) {
                    rows.push(repair);
                }
            }
        }

        Some((field.display_name.clone(), rows))
    }

    pub fn clear_accounting_period_details(&mut self) {
        self.accounting_period_details = None;
    }

    pub fn pending_accounting_period_id(&self) -> Option<i64> {
        if self.table_name != "journal_books" { return None; }
        let index = self.fields.iter().position(|field| field.data_key == "accounting_period_id")?;
        self.values.get(index)?.parse::<i64>().ok().filter(|id| *id > 0)
    }

    pub fn set_accounting_period_details(&mut self, period: AccountingPeriod) -> Result<(), String> {
        self.accounting_period_details = None;
        if self.pending_accounting_period_id() != Some(period.id) || period.profile_name != self.owner_profile {
            return Err("Accounting period does not match the displayed record".to_string());
        }
        let status = AccountingPeriodStatus::try_from(period.status)
            .map_err(|_| "Invalid accounting period status".to_string())?;
        if status == AccountingPeriodStatus::Unspecified {
            return Err("Missing accounting period status".to_string());
        }
        let start = period.period_start.parse::<civil::Date>().map_err(|error| error.to_string())?;
        let end = period.period_end.parse::<civil::Date>().map_err(|error| error.to_string())?;
        if end < start { return Err("Invalid accounting period range".to_string()); }
        self.accounting_period_details = Some(AccountingPeriodDetails { id: period.id, start, end, status });
        Ok(())
    }

    pub fn new(profile_name: String, table_name: String, fields: Vec<FieldDefinition>) -> Self {
        let table_column_types = Self::build_current_table_column_types(&table_name, &fields);
        let field_semantics = fields
            .iter()
            .map(|field| {
                ClientFieldSemantic::from_field_type(
                    &field.field_type,
                    None,
                    JiffDateOrder::YearMonthDay,
                )
            })
            .collect();
        let values = fields.iter().map(|field| {
            if field.field_type == common::field_type::FieldType::ExchangeRates(common::field_type::ExchangeRatesField::RateMode) {
                common::field_type::RateMode::None.as_str().to_string()
            } else { String::new() }
        }).collect::<Vec<_>>();
        let option_suggestions = fields.iter().enumerate().filter(|(_, field)| {
            field.field_type == common::field_type::FieldType::ExchangeRates(common::field_type::ExchangeRatesField::RateMode)
        }).map(|(index, field)| (index, super::revaluation::suggestions(&field.field_type, ""))).collect();
        let len = values.len();
        FormState {
            is_search: false,
            id: 0,
            row_revision: 0,
            journal_id: None,
            owner_profile: profile_name.clone(),
            child_reference_profile: profile_name.clone(),
            profile_name,
            table_name,
            is_global: false,
            confirm_versioned_update: false,
            confirmed_affected_profiles: Vec::new(),
            total_count: 0,
            current_position: 1,
            loaded_position: 1,
            active_filter: None,
            unfiltered_navigation: UnfilteredNavigationMode::default(),
            fields,
            field_semantics,
            user_timezone: None,
            phone_country: None,
            jiff_date_order: JiffDateOrder::YearMonthDay,
            baseline_values: values.clone(),
            values,
            has_unsaved_changes: false,
            conversions: Vec::new(),
            conversion_proofs: HashMap::new(),
            conversion_previews: HashMap::new(),
            conversion_preview_display: HashMap::new(),
            conversion_preview_pending: true,
            custom_rate_dates: HashMap::new(),
            pending_post_operation: None,
            autocomplete_active: false,
            autocomplete_suggestions: Vec::new(),
            suggestion_catalog: Vec::new(),
            option_suggestions,
            company_source_fields: HashMap::new(),
            company_autocomplete: Default::default(),
            selected_suggestion_index: None,
            autocomplete_loading: false,
            link_display_map: HashMap::new(),
            resolved_links: HashMap::new(),
            accounting_period_details: None,
            reference_displays: HashMap::new(),
            child_references: HashMap::new(),
            child_count_request: None,
            child_counts_pending: false,
            quantity_ledger_fields: HashSet::new(),
            server_owned_fields: HashSet::new(),
            read_only_fields: HashSet::new(),
            link_projection_fields: HashMap::new(),
            link_projection_states: HashMap::new(),
            linked_value_sources: Vec::new(),
            hidden_linked_values: HashMap::new(),
            app_mode: tui_pages::canvas::AppMode::Nor,
            table_scripts: Vec::new(),
            related_row_cache: HashMap::new(),
            script_dependency_cache: ScriptDependencyCache::default(),
            stored_row_data: HashMap::new(),
            hidden_script_values: HashMap::new(),
            table_column_types,
            table_column_currencies: HashMap::new(),
            column_money_rounding: HashMap::new(),
            computed_recompute_version: 0,
            edit_version: 0,
            carry_rules: BTreeMap::new(),
            carry_mappings: BTreeMap::new(),
            sticky_values: HashMap::new(),
            last_row_values: HashMap::new(),
            #[cfg(feature = "validation")]
            field_validations: vec![None; len],
            #[cfg(feature = "validation")]
            server_validations: vec![None; len],
        }
    }

    pub fn uses_ordinal_navigation(&self) -> bool {
        self.active_filter.is_some()
            || self.unfiltered_navigation == UnfilteredNavigationMode::Position
    }

    pub fn set_user_preferences(
        &mut self,
        timezone: Option<String>,
        phone_country: Option<String>,
    ) {
        self.user_timezone = timezone.filter(|timezone| !timezone.trim().is_empty());
        self.phone_country = phone_country.and_then(phone::parse_country);
        self.rebuild_field_semantics();
    }

    pub fn set_jiff_date_order(&mut self, date_order: JiffDateOrder) {
        self.jiff_date_order = date_order;
        self.rebuild_field_semantics();
    }

    fn rebuild_field_semantics(&mut self) {
        self.field_semantics = self
            .fields
            .iter()
            .map(|field| {
                ClientFieldSemantic::from_field_type(
                    &field.field_type,
                    self.phone_country,
                    self.jiff_date_order,
                )
            })
            .collect();
    }

    pub fn canonical_server_value(&self, index: usize, raw: &str) -> Result<String, String> {
        if !self.is_search && self.fields.get(index).is_some_and(|field| field.field_type == common::field_type::FieldType::ExchangeRates(common::field_type::ExchangeRatesField::RateMode)) {
            return common::field_type::RateMode::parse(raw).map(|mode| mode.as_str().to_string()).map_err(str::to_string);
        }
        let canonical = self
            .field_semantics
            .get(index)
            .and_then(|semantic| *semantic)
            .map_or_else(
                || Ok(raw.to_string()),
                |semantic| semantic.canonical_value(raw),
            )?;

        #[cfg(feature = "validation")]
        if let Some(mask) = self
            .field_validations
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|validation| validation.display_mask.as_ref())
        {
            return self.account_number_value(index, mask.apply_to_storage(&canonical));
        }

        self.account_number_value(index, canonical)
    }

    /// An account number goes to the server as digits, however it was typed.
    fn account_number_value(&self, index: usize, value: String) -> Result<String, String> {
        let account = !self.is_search
            && !value.is_empty()
            && self.fields.get(index).is_some_and(|field| {
                common::account_number::is_account_number_type(&field.field_type)
            });
        if account {
            common::account_number::normalize_account_number(&value)
        } else {
            Ok(value)
        }
    }

    fn editor_value_from_server(&self, index: usize, stored: &str) -> Result<String, String> {
        #[cfg(feature = "validation")]
        let raw = self
            .field_validations
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|validation| validation.display_mask.as_ref())
            .map_or_else(|| Ok(stored.to_string()), |mask| mask.parse_stored(stored))?;
        #[cfg(not(feature = "validation"))]
        let raw = stored.to_string();

        Ok(self
            .field_semantics
            .get(index)
            .and_then(|semantic| *semantic)
            .map_or(raw.clone(), |semantic| semantic.presentation_value(&raw)))
    }

    /// The row scripts read: the stored row overlaid with every column the form shows.
    /// Read-only columns count too: the server resolves link projections from the
    /// selected link before it runs scripts, so a stale stored projection would not match.
    pub fn script_row_data(&self) -> Result<HashMap<String, String>, String> {
        let mut row_data = self.stored_row_data.clone();
        row_data.extend(self.hidden_linked_values.clone());
        row_data.extend(self.canonical_values(|index| {
            !self.is_reference_display(index) && !self.is_child_reference(index)
        })?);
        Ok(row_data)
    }

    pub fn canonical_row_data(&self) -> Result<HashMap<String, String>, String> {
        self.canonical_values(|index| {
            !self.is_reference_display(index)
                && !self.is_child_reference(index)
                && !self.quantity_ledger_fields.contains(&index)
                && !self.server_owned_fields.contains(&index)
                && !self.read_only_fields.contains(&index)
                && !self.conversions.iter().any(|conversion| conversion.rate_date == Some(index)
                    && matches!(conversion.mode(self), Ok(common::field_type::RateMode::None | common::field_type::RateMode::Rate)))
        })
    }

    fn canonical_values(
        &self,
        include: impl Fn(usize) -> bool,
    ) -> Result<HashMap<String, String>, String> {
        self.fields
            .iter()
            .zip(self.values.iter())
            .enumerate()
            .filter(|(index, _)| include(*index))
            .map(|(index, (field, value))| {
                self.canonical_server_value(index, value)
                    .map(|canonical| (field.data_key.clone(), canonical))
                    .map_err(|error| {
                        format!(
                            "Invalid value for '{}': {error}",
                            field.original_display_name
                        )
                    })
            })
            .collect()
    }

    fn build_current_table_column_types(
        table_name: &str,
        fields: &[FieldDefinition],
    ) -> HashMap<String, HashMap<String, common::field_type::FieldType>> {
        let current_table_types = fields
            .iter()
            .map(|field| (field.data_key.clone(), field.field_type.clone()))
            .collect::<HashMap<_, _>>();

        let mut table_column_types = HashMap::new();
        table_column_types.insert(table_name.to_string(), current_table_types);
        table_column_types
    }

}
