impl FormState {
    pub(super) fn accepted_company(&self, index: usize) -> Option<(i64, i64)> {
        let &(id, version) = self.company_autocomplete.selected.get(&index)?;
        let column = &self.fields.get(index)?.data_key;
        if self.is_overridable_field(column)
            && !self.value_overrides.get(column).is_some_and(|entry| entry.is_manual())
        {
            return None;
        }
        (self.values.get(index)?.parse::<i64>().ok()? == id).then_some((id, version))
    }

    pub(super) fn accepted_company_links(&self) -> HashSet<String> {
        self.company_autocomplete.selected.keys().filter_map(|&index| {
            self.accepted_company(index)?;
            Some(self.fields[index].data_key.clone())
        }).collect()
    }

    pub fn convert_save_data(
        &self,
        data: &HashMap<String, String>,
        schema: &common::proto::kompress::table_structure::TableStructureResponse,
    ) -> Result<HashMap<String, common::proto::kompress::common::CellWrite>, String> {
        use common::proto::kompress::common::CellWrite;
        use kompress_app::scripts::OverrideWrite;
        let mut writes = self.override_writes()?;
        let mut converted = HashMap::new();
        for (field, raw) in data {
            if self.table_scripts.iter().any(|script| script.target_column == *field
                && (script.enforcement.is_strict() || !script.applies_to(self.id)))
            {
                continue;
            }
            let mode = writes.remove(field);
            if mode.is_none() && self.is_overridable_field(field) {
                continue;
            }
            let column = schema.columns.iter().find(|column| &column.name == field)
                .ok_or_else(|| format!("Unknown column '{field}'"))?;
            let plain = |raw: &str| {
                if let Some(index) = self.fields.iter().position(|item| &item.data_key == field)
                    && let Some((id, version)) = self.accepted_company(index)
                    && raw.parse::<i64>().ok() == Some(id)
                {
                    return kompress_app::value::accepted_link_value(id, version);
                }
                let field_type = common::field_type::FieldType::parse(&column.field_type).map_err(|error| error.to_string())?;
                let currency = common::money_layout::row_currency(column, |name| {
                    self.fields.iter().position(|field| field.data_key == name)
                        .and_then(|index| self.values.get(index))
                        .or_else(|| self.stored_row_data.get(name)).map(String::as_str)
                });
                let kind = common::proto::kompress::common::CellKind::try_from(column.cell_kind).map_err(|error| error.to_string())?;
                kompress_app::value::convert_input_value(raw, kind, &field_type, currency, field)
            };
            let value = match mode {
                Some(OverrideWrite::Automatic) => CellWrite::automatic(),
                Some(OverrideWrite::Manual(value)) => CellWrite::manual(plain(&value)?),
                None => plain(raw)?.into(),
            };
            converted.insert(field.clone(), value);
        }
        Ok(converted)
    }

    pub fn lay_out_money_fields(
        fields: &mut Vec<FieldDefinition>,
        groups: &[common::money_layout::MoneyGroup],
    ) -> (Vec<usize>, HashMap<String, String>) {
        use common::money_layout::LaidOutField;
        let old = std::mem::take(fields);
        let names = old.iter().map(|field| field.data_key.clone()).collect::<Vec<_>>();
        let mut indices = vec![0; old.len()];
        let mut fixed = HashMap::new();
        for field in common::money_layout::lay_out_fields(&names, groups) {
            let is_fixed = matches!(&field, LaidOutField::FixedCurrency(_));
            match field {
                LaidOutField::Column(name) => {
                    let index = names.iter().position(|key| *key == name).unwrap();
                    indices[index] = fields.len();
                    fields.push(old[index].clone());
                }
                LaidOutField::FixedCurrency(name) | LaidOutField::SourceCurrency(name) => {
                    let key = if is_fixed { format!("__fixed_currency_{name}") } else { name.clone() };
                    if is_fixed { fixed.insert(key.clone(), name.clone()); }
                    fields.push(FieldDefinition {
                        original_display_name: name.clone(),
                        display_name: name,
                        data_key: key,
                        field_type: common::field_type::FieldType::Currency,
                        is_link: false,
                        is_computed: true,
                        link_target_table: None,
                    });
                }
            }
        }
        (indices, fixed)
    }

    pub fn currency_group_name(group: &common::money_layout::MoneyGroup) -> Option<&str> {
        match &group.currency {
            common::money_layout::CurrencyField::Column { name, .. }
                if group.fill == common::proto::kompress::common::CurrencyFill::DefaultFromSource => Some(name),
            common::money_layout::CurrencyField::Source { name } => Some(name),
            _ => None,
        }
    }

    pub fn currency_sources_pending(&self) -> bool {
        self.money_groups.iter().any(|group| {
            let Some(name) = Self::currency_group_name(group) else { return false; };
            if !self.fields.iter().any(|field| field.data_key == name) { return false; }
            let Some(link) = &group.source_link else { return false; };
            let Some(index) = self.fields.iter().position(|field| &field.data_key == link) else { return false; };
            self.currency_source_links.get(name) != self.values.get(index)
        })
    }

    pub fn currency_source_changed(&mut self, index: usize) {
        for group in self.money_groups.clone() {
            if group.source_link.as_deref() != Some(self.fields[index].data_key.as_str()) { continue; }
            let Some(name) = Self::currency_group_name(&group) else { continue; };
            let Some(currency) = self.fields.iter().position(|field| field.data_key == name) else { continue; };
            let paired = self.paired_currencies.get(name).cloned().unwrap_or_else(|| self.values[currency].clone());
            let followed = common::money_layout::follow_source(
                group.fill, &self.values[currency], false, &paired, &self.values[index], None,
            );
            self.apply_followed_currency(&group, followed);
            self.currency_source_links.remove(name);
        }
    }

    pub fn apply_followed_currency(&mut self, group: &common::money_layout::MoneyGroup, followed: common::money_layout::FollowedCurrency) {
        let Some(name) = Self::currency_group_name(group) else { return; };
        if let Some(index) = self.fields.iter().position(|field| field.data_key == name) {
            if self.values[index] != followed.currency {
                self.values[index] = followed.currency;
                self.conversion_input_changed(index);
            }
        }
        self.paired_currencies.insert(name.to_string(), followed.paired);
        if followed.clear_amounts {
            for amount in &group.amounts {
                if let Some(index) = self.fields.iter().position(|field| &field.data_key == amount) {
                    if !self.values[index].is_empty() {
                        self.values[index].clear();
                        self.conversion_input_changed(index);
                    }
                }
            }
        }
        if let Some(currency) = followed.notice {
            tracing::warn!("Currency source for '{name}' uses {currency}; keeping the entered amounts and currency");
        }
        self.conversion_preview_pending = true;
        self.recompute_unsaved_changes();
    }

    pub async fn follow_currency_sources(&mut self, client: &mut GrpcClient) -> anyhow::Result<()> {
        for group in self.money_groups.clone() {
            let Some(name) = Self::currency_group_name(&group) else { continue; };
            let Some(link) = &group.source_link else { continue; };
            let Some(source) = self.fields.iter().position(|field| &field.data_key == link) else { continue; };
            let Some(currency) = self.fields.iter().position(|field| field.data_key == name) else { continue; };
            if self.currency_source_links.get(name) == self.values.get(source) { continue; }
            let held = group.amounts.iter().any(|amount| self.fields.iter().position(|field| &field.data_key == amount)
                .is_some_and(|index| !self.values[index].trim().is_empty()));
            let Ok(link_value) = self.canonical_server_value(source, &self.values[source]) else {
                let followed = common::money_layout::follow_source(group.fill, &self.values[currency], held,
                    self.paired_currencies.get(name).map_or(self.values[currency].as_str(), String::as_str),
                    &self.values[source], None);
                self.apply_followed_currency(&group, followed);
                self.currency_source_links.insert(name.to_string(), self.values[source].clone());
                continue;
            };
            let followed = client.follow_currency_source(
                self.profile_name.clone(), self.table_name.clone(), name.to_string(), &link_value,
                !self.fields[source].is_link,
                self.stored_row_data.get(link).map_or("", String::as_str),
                self.stored_row_data.get(name).map_or("", String::as_str),
                self.paired_currencies.get(name).map_or(self.values[currency].as_str(), String::as_str),
                group.fill, &self.values[currency], held,
            ).await?;
            self.apply_followed_currency(&group, followed);
            self.currency_source_links.insert(name.to_string(), self.values[source].clone());
        }
        Ok(())
    }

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
    /// Rows from the column's schema description follow the field's own rows.
    pub fn semantic_data_menu(
        &self,
        field_index: usize,
    ) -> Option<(String, Vec<(String, String)>)> {
        let mut notices = self.changed_rate_rows();
        if let Some((title, rows)) = self.conversion_data_menu(field_index) {
            notices.extend(rows);
            return Some((title, notices));
        }
        let (title, mut rows) = self.field_data_menu(field_index)?;
        if let Some(info) = self.column_info.get(&self.fields[field_index].data_key) {
            rows.extend(super::column_info_menu::column_info_rows(self, field_index, info));
        }
        notices.extend(rows);
        Some((title, notices))
    }

    fn field_data_menu(
        &self,
        field_index: usize,
    ) -> Option<(String, Vec<(String, String)>)> {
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
        if field.is_link || self.link_modes.contains_key(&field.data_key) {
            let mut rows = vec![("Type".to_string(), field.field_type.to_string())];
            let copied = self.link_modes.get(&field.data_key) == Some(&LinkMode::Copied);
            if let Some(mode) = self.link_modes.get(&field.data_key) {
                rows.push(("Link mode".to_string(), mode.label().to_string()));
            }
            if let Some(link) = self.resolved_links.get(&field.data_key)
                && let Some(saved) = link.saved.as_ref()
            {
                if copied {
                    rows.push(("Saved version".to_string(), saved.version.to_string()));
                }
                let status = ResolvedTableLinkStatus::try_from(link.status)
                    .unwrap_or(ResolvedTableLinkStatus::Unavailable);
                rows.push((
                    "Status".to_string(),
                    match status {
                        ResolvedTableLinkStatus::Current => "Current".to_string(),
                        ResolvedTableLinkStatus::Superseded if copied => {
                            "Newer version available".to_string()
                        }
                        ResolvedTableLinkStatus::Superseded => "Current".to_string(),
                        ResolvedTableLinkStatus::Unavailable => {
                            "Current row unavailable".to_string()
                        }
                        ResolvedTableLinkStatus::Deleted => "Current row deleted".to_string(),
                        ResolvedTableLinkStatus::Restricted => {
                            "Target details restricted".to_string()
                        }
                    },
                ));

                let newer = if copied { link.newer.as_ref() } else { None };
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
        let semantic = self.field_semantics.get(field_index)?.as_ref();
        let Some(semantic) = semantic else {
            return Some((
                field.display_name.clone(),
                vec![("Type".to_string(), field.field_type.to_string())],
            ));
        };
        let diagnostics = FieldSemantic::diagnostics(semantic, raw);

        let mut rows = vec![("Type".to_string(), field.field_type.to_string())];

        if !raw.trim().is_empty() && diagnostics.is_empty() {
            if matches!(
                semantic,
                ClientFieldSemantic::Jiff(field, ..)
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
                if let Some(repair) = gtin_repair_fact(*gtin, raw) {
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
                    &kompress_app::date_words::DateWords::default(),
                    None,
                    None,
                )
            })
            .collect();
        let values = fields.iter().map(|field| {
            if field.field_type == common::field_type::FieldType::ExchangeRates(common::field_type::ExchangeRatesField::RateMode) {
                common::field_type::RateMode::Automatic.as_str().to_string()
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
            owner_link_column: None,
            reload_warning: None,
            field_state_labels: HashMap::new(),
            child_reference_profile: profile_name.clone(),
            profile_name,
            table_name,
            is_global: false,
            confirm_versioned_update: false,
            confirmed_affected_profiles: Vec::new(),
            change_review: None,
            total_count: 0,
            current_position: 1,
            loaded_position: 1,
            filter_position: None,
            active_filter: None,
            unfiltered_navigation: UnfilteredNavigationMode::default(),
            fields,
            money_groups: Vec::new(),
            currency_source_links: HashMap::new(),
            paired_currencies: HashMap::new(),
            fixed_currencies: HashMap::new(),
            field_semantics,
            user_timezone: None,
            phone_country: None,
            jiff_date_order: JiffDateOrder::YearMonthDay,
            date_words: kompress_app::date_words::DateWords::default(),
            accounting_year: None,
            baseline_values: values.clone(),
            baseline_manual: HashMap::new(),
            values,
            has_unsaved_changes: false,
            conversions: Vec::new(),
            pending_manual_dates: HashSet::new(),
            accepted_rate_dates: HashMap::new(),
            conversion_proofs: HashMap::new(),
            changed_rates: Vec::new(),
            conversion_previews: HashMap::new(),
            conversion_preview_display: HashMap::new(),
            draft_conversion_labels: HashMap::new(),
            conversion_preview_pending: true,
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
            link_modes: HashMap::new(),
            column_info: HashMap::new(),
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
            value_overrides: HashMap::new(),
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
            carry_rules: CarryRules::default(),
            table_row_version: 0,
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

    pub fn set_date_words(&mut self, date_words: kompress_app::date_words::DateWords) {
        self.date_words = date_words;
        self.rebuild_field_semantics();
    }

    pub fn set_accounting_year(&mut self, year: Option<kompress_app::short_date::AccountingYear>) {
        self.accounting_year = year;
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
                    &self.date_words,
                    self.user_timezone.as_deref(),
                    self.accounting_year,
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
            .and_then(Option::as_ref)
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

    pub(super) fn editor_value_from_server(&self, index: usize, stored: &str) -> Result<String, String> {
        if let Some(currency) = self.fixed_currencies.get(&self.fields[index].data_key) {
            return Ok(currency.clone());
        }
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
            .and_then(Option::as_ref)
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
                && !self.fixed_currencies.contains_key(&self.fields[index].data_key)
        })?);
        Ok(row_data)
    }

    pub fn is_overridable_field(&self, column: &str) -> bool {
        self.is_overridable_copy(column) || self.applicable_scripts()
            .any(|script| script.target_column == column && !script.enforcement.is_strict())
    }

    /// The mode comes from the user's action. A saved manual choice can be
    /// omitted until the user edits its value or explicitly resets it.
    pub fn override_writes(&self) -> Result<HashMap<String, kompress_app::scripts::OverrideWrite>, String> {
        use kompress_app::scripts::OverrideWrite;
        let mut writes = HashMap::new();
        for (index, field) in self.fields.iter().enumerate() {
            if !self.is_overridable_field(&field.data_key) {
                continue;
            }
            let was_manual = self.baseline_manual.contains_key(&field.data_key);
            let mode = if self.value_overrides.get(&field.data_key).is_some_and(|entry| entry.is_manual()) {
                if was_manual && self.baseline_values.get(index) == Some(&self.values[index])
                    && self.accepted_company(index).is_none()
                {
                    continue;
                }
                OverrideWrite::Manual(self.canonical_server_value(index, &self.values[index])?)
            } else if was_manual || self.id == 0 {
                OverrideWrite::Automatic
            } else {
                continue;
            };
            writes.insert(field.data_key.clone(), mode);
        }
        Ok(writes)
    }

    pub(crate) fn owner_destination(&self) -> anyhow::Result<Option<(String, i64)>> {
        let Some(link) = self.owner_link_column.as_ref() else { return Ok(None) };
        let Some((index, field)) = self.fields.iter().enumerate().find(|(_, field)| &field.data_key == link)
            else { return Ok(None) };
        if self.values.get(index) == self.baseline_values.get(index) { return Ok(None) }
        let target = field.link_target_table.clone().ok_or_else(|| anyhow::anyhow!("Missing owner table"))?;
        let id = self.values[index].parse::<i64>()?;
        anyhow::ensure!(id > 0, "Invalid owner record");
        Ok(Some((target, id)))
    }

    pub fn canonical_row_data(&self) -> Result<HashMap<String, String>, String> {
        self.canonical_values(|index| {
            !self.is_reference_display(index)
                && !self.is_child_reference(index)
                && !self.quantity_ledger_fields.contains(&index)
                && !self.server_owned_fields.contains(&index)
                && !self.read_only_fields.contains(&index)
                && !self.fields[index].field_type.is_exchange_rate()
                && !self.table_scripts.iter().any(|script| script.target_column == self.fields[index].data_key
                    && (script.enforcement.is_strict() || !script.applies_to(self.id)))
                && !self.conversions.iter().any(|conversion| conversion.accepted_rate == Some(index) || conversion.rate == Some(index)
                    || (conversion.rate_date == Some(index)
                        && matches!(conversion.mode(self), Ok(common::field_type::RateMode::Automatic))))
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
