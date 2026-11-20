impl UiService {
    pub async fn load_table_view(
        grpc_client: &mut GrpcClient,
        app_state: &mut AppState,
        profile_name: &str,
        table_name: &str,
    ) -> Result<FormState> {
        let scope = crate::table_scope::TableScope::from_path_component(profile_name);
        if app_state.table_catalog.as_ref().is_none_or(|catalog| catalog.scope != scope) {
            let catalog = grpc_client
                .get_table_catalog(scope.catalog_profile_name(&app_state.profile_tree.shared_profile_name))
                .await
                .and_then(crate::table_scope::validate_catalog)
                .context("Failed to load table catalog for form")?;
            app_state.set_table_catalog(scope, catalog.tables);
        }

        let mut profile_client = grpc_client.clone();
        let mut scripts_client = grpc_client.clone();
        #[cfg(feature = "validation")]
        let mut validation_client = grpc_client.clone();
        let structure_request = grpc_client
            .get_table_structure(profile_name.to_string(), table_name.to_string());
        let profile_request = profile_client.get_profile_details(profile_name.to_string());
        let scripts_request = scripts_client
            .get_table_scripts(profile_name.to_string(), table_name.to_string());
        #[cfg(feature = "validation")]
        let (table_structure, profile_details, table_scripts, validation) = tokio::join!(
            structure_request,
            profile_request,
            scripts_request,
            validation_client.get_table_validation(profile_name.to_string(), table_name.to_string()),
        );
        #[cfg(not(feature = "validation"))]
        let (table_structure, profile_details, table_scripts) = tokio::join!(
            structure_request,
            profile_request,
            scripts_request,
        );

        // Fetch and Cache Schema - UNCHANGED
        let table_structure = table_structure
            .context(format!(
                "Failed to get table structure for {}.{}",
                profile_name, table_name
            ))?;
        let cache_key = format!("{}.{}", profile_name, table_name);
        app_state
            .schema_cache
            .insert(cache_key, Arc::new(table_structure.clone()));
        tracing::info!("Schema for '{}.{}' cached.", profile_name, table_name);

        let profile_details = profile_details
            .and_then(crate::table_scope::validate_profile_details)
            .context(format!(
                "Failed to get logical table metadata for {}",
                profile_name
            ))?;
        let table_column_types = profile_details
            .tables
            .iter()
            .map(|table| {
                Ok((
                    table.name.clone(),
                    table
                        .columns
                        .iter()
                        .map(|column| {
                            common::field_type::FieldType::parse(&column.field_type)
                                .map(|kind| (column.name.clone(), kind))
                        })
                        .collect::<std::result::Result<std::collections::HashMap<_, _>, _>>()?,
                ))
            })
            .collect::<Result<std::collections::HashMap<_, _>>>()?;
        let table_column_currencies = profile_details
            .tables
            .iter()
            .map(|table| {
                (
                    table.name.clone(),
                    table
                        .columns
                        .iter()
                        .filter(|column| !column.currency.is_empty())
                        .map(|column| (column.name.clone(), column.currency.clone()))
                        .collect::<std::collections::HashMap<_, _>>(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        let table_detail = profile_details
            .tables
            .iter()
            .find(|table| table.name == table_name);
        let hidden_form_columns = table_detail
            .into_iter()
            .flat_map(|table| table.column_behaviors.iter())
            .filter(|(_, behavior)| behavior.hidden_from_forms)
            .map(|(column_name, _)| column_name.as_str())
            .collect::<std::collections::HashSet<_>>();
        let is_global = table_detail.is_some_and(|table| table.global);
        // The profile the server stores this table in. For a global table that
        // is not the profile the view was opened through, so it is taken from
        // the server rather than worked out here.
        let owner_profile = table_detail
            .map(|table| table.profile_name.clone())
            .unwrap_or_else(|| profile_name.to_string());
        let link_projections = profile_details
            .tables
            .iter()
            .find(|table| table.name == table_name)
            .into_iter()
            .flat_map(|table| table.columns.iter())
            .filter_map(|column| {
                let projection = column.linked_value.as_ref()?;
                let link_column = &projection.link_column;
                let source_column = &projection.source_column;
                Some((
                    column.name.clone(),
                    link_column.to_string(),
                    source_column.to_string(),
                ))
            })
            .collect::<Vec<_>>();
        let projection_names = link_projections
            .iter()
            .map(|projection| projection.0.as_str())
            .collect::<std::collections::HashSet<_>>();
        let accounting_account_columns = profile_details
            .tables
            .iter()
            .find(|table| table.name == table_name)
            .into_iter()
            .flat_map(|table| table.columns.iter().map(move |column| (table, column)))
            .filter(|(table, column)| {
                table_column_types.get(&table.name)
                    .and_then(|columns| columns.get(&column.name))
                    .and_then(common::field_type::FieldType::link_target)
                    .is_some_and(|target| target == "ledger_accounts")
                    && table
                        .column_behaviors
                        .get(&column.name)
                        .is_some_and(|behavior| behavior.generated_from == "accounting")
            })
            .map(|(_, column)| column.name.as_str())
            .collect::<std::collections::HashSet<_>>();
        let current_column_types = table_column_types
            .get(table_name)
            .cloned()
            .unwrap_or_default();

        let table_scripts: Vec<FormTableScript> = table_scripts
            .with_context(|| {
                format!(
                    "Failed to load computed-field scripts for {}.{}",
                    profile_name, table_name
                )
            })
            .map(form_scripts_from_response)??;
        let quantity_ledger_columns = table_structure
            .columns
            .iter()
            .filter(|column| column.quantity_ledger)
            .map(|column| column.name.clone())
            .collect::<std::collections::HashSet<_>>();

        for column in table_structure.columns.iter()
            .filter(|column| !is_system_column(&column.name))
        {
            anyhow::ensure!(
                current_column_types.contains_key(&column.name),
                "Missing logical type for column '{}'", column.name,
            );
        }

        // Create definitions for REGULAR fields first.
        let mut fields: Vec<FieldDefinition> = table_structure
            .columns
            .iter()
            .filter(|col| {
                let logical_type = current_column_types
                    .get(&col.name)
                    .and_then(common::field_type::FieldType::link_target);
                !col.is_primary_key
                    && !hidden_form_columns.contains(col.name.as_str())
                    && col.name != "deleted"
                    && col.name != "created_at"
                    && col.name != "row_revision"
                    && (logical_type.is_none()
                        || accounting_account_columns.contains(col.name.as_str()))
                    && !projection_names.contains(col.name.as_str())
            })
            .map(|col| FieldDefinition {
                original_display_name: col.name.clone(),
                display_name: if col.read_only {
                    format!("{} [auto]", col.name)
                } else {
                    col.name.clone()
                },
                data_key: col.name.clone(),
                field_type: current_column_types[&col.name].clone(),
                is_link: false,
                is_computed: col.read_only,
                link_target_table: None,
            })
            .collect();

        if table_name == "ledger_accounts" {
            fields.retain(|field| {
                !matches!(field.data_key.as_str(), "segment" | "parent_account_id")
            });
            if let Some(currency) = fields
                .iter_mut()
                .find(|field| field.data_key == "denomination_currency")
            {
                currency.is_computed = false;
                currency.original_display_name = "denomination_currency".to_string();
                currency.display_name = "denomination_currency".to_string();
            }
            fields.insert(
                0,
                FieldDefinition {
                    original_display_name: "account".to_string(),
                    display_name: "account".to_string(),
                    data_key: "account".to_string(),
                    field_type: common::field_type::FieldType::Text,
                    is_link: false,
                    is_computed: false,
                    link_target_table: None,
                },
            );
        }

        // Append each real link field followed by immutable projections of its
        // target table's additional configured display columns.
        let mut reference_displays = Vec::new();
        let mut projection_fields = std::collections::HashMap::new();
        for col in table_structure.columns.iter().filter(|col| {
            !hidden_form_columns.contains(col.name.as_str())
                && !accounting_account_columns.contains(col.name.as_str())
                && current_column_types
                    .get(&col.name)
                    .is_some_and(|field_type| field_type.link_target().is_some())
        }) {
            let full_target_table_name = current_column_types[&col.name]
                .link_target()
                .expect("link fields have a target")
                .to_string();
            let field_display_name = col.name.clone();
            let target_detail = profile_details
                .tables
                .iter()
                .find(|table| table.name == full_target_table_name);

            let reference_field = fields.len();
            fields.push(FieldDefinition {
                original_display_name: field_display_name.clone(),
                display_name: field_display_name,
                data_key: col.name.clone(),
                field_type: current_column_types[&col.name].clone(),
                is_link: true,
                is_computed: col.read_only,
                link_target_table: Some(full_target_table_name.clone()),
            });

            let mut read_only_fields = Vec::new();
            if let Some(target_detail) = target_detail {
                for (position, display_column) in
                    target_detail.row_display_columns.iter().enumerate().skip(1)
                {
                    let field_index = fields.len();
                    let data_type = table_column_types[&target_detail.name]
                        .get(display_column)
                        .cloned()
                        .ok_or_else(|| anyhow::anyhow!("Missing display column '{display_column}'"))?;
                    fields.push(FieldDefinition {
                        original_display_name: display_column.clone(),
                        display_name: format!("{} [link]", display_column),
                        data_key: format!("__link_display_{}_{}", col.name, position),
                        field_type: data_type,
                        is_link: false,
                        is_computed: true,
                        link_target_table: None,
                    });
                    read_only_fields.push(field_index);
                }
            }
            reference_displays.push(ReferenceDisplayFields {
                reference_field,
                read_only_fields,
            });

            let mut owned = Vec::new();
            for projection in link_projections
                .iter()
                .filter(|projection| {
                    projection.1 == col.name
                        && !hidden_form_columns.contains(projection.0.as_str())
                })
            {
                let field_index = fields.len();
                fields.push(FieldDefinition {
                    original_display_name: projection.0.clone(),
                    display_name: format!("{} [linked]", projection.0),
                    data_key: projection.0.clone(),
                    field_type: current_column_types[&projection.0].clone(),
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                });
                owned.push((field_index, projection.2.clone()));
            }
            if !owned.is_empty() {
                projection_fields.insert(reference_field, owned);
            }
        }

        let money_groups = common::money_layout::money_groups(&table_structure.columns);
        let (field_indices, fixed_currencies) = FormState::lay_out_money_fields(&mut fields, &money_groups);
        for display in &mut reference_displays {
            display.reference_field = field_indices[display.reference_field];
            for index in &mut display.read_only_fields { *index = field_indices[*index]; }
        }
        projection_fields = projection_fields.into_iter().map(|(index, mut owned)| {
            for (index, _) in &mut owned { *index = field_indices[*index]; }
            (field_indices[index], owned)
        }).collect();

        // Reverse relationships are view-only and stay below all stored fields
        // and forward (parent) relationships.
        let child_references = app_state
            .table_catalog
            .as_ref()
            .filter(|catalog| catalog.scope.profile_name() == profile_name)
            .into_iter()
            .flat_map(|catalog| catalog.tables.iter())
            .flat_map(|candidate| {
                candidate
                    .depends_on
                    .iter()
                    .filter(|dependency| dependency.table_name == table_name)
                    .map(move |dependency| (candidate, dependency))
            })
            .map(|(candidate, dependency)| {
                let field_index = fields.len();
                fields.push(FieldDefinition {
                    original_display_name: candidate.name.clone(),
                    display_name: format!("{} [ch]", candidate.name),
                    data_key: format!("__child_reference_{}", candidate.name),
                    field_type: common::field_type::FieldType::BigInt,
                    is_link: false,
                    is_computed: true,
                    link_target_table: None,
                });
                ChildReferenceField {
                    field_index,
                    child_table: candidate.name.clone(),
                    // The child names the link; that name is its column.
                    foreign_key: dependency.column_name.clone(),
                }
            })
            .collect::<Vec<_>>();

        #[cfg(feature = "ui-debug")]
        {
            use tracing::info;
            info!(
                "UiService built {} total fields for {}.{}",
                fields.len(),
                profile_name,
                table_name
            );
            for (i, f) in fields.iter().enumerate() {
                info!(
                    "  FIELDDEF[{}]: key='{}' display='{}' is_link={}, link_target={:?}",
                    i, f.data_key, f.display_name, f.is_link, f.link_target_table
                );
            }
        }
        let mut form_state =
            FormState::new(profile_name.to_string(), table_name.to_string(), fields);
        form_state.link_modes = table_structure.columns.iter()
            .filter(|column| current_column_types.get(&column.name)
                .is_some_and(|kind| kind.link_target().is_some()))
            .map(|column| {
                common::proto::komp_ac::table_definition::LinkMode::try_from(column.link_mode)
                    .map(|mode| (column.name.clone(), mode))
                    .with_context(|| format!("Invalid link mode for column '{}'", column.name))
            })
            .collect::<Result<std::collections::HashMap<_, _>>>()?;
        form_state.money_groups = money_groups;
        form_state.fixed_currencies = fixed_currencies;
        for (index, field) in form_state.fields.iter().enumerate() {
            if let Some(code) = form_state.fixed_currencies.get(&field.data_key) {
                form_state.values[index] = code.clone();
                form_state.baseline_values[index] = code.clone();
            }
        }

        form_state.conversions = crate::pages::forms::conversion_info::from_schema(
            &form_state,
            &table_structure.columns,
            table_detail.map_or(&[], |table| table.columns.as_slice()),
        ).map_err(anyhow::Error::msg)?;
        if form_state.conversions.iter().any(|conversion| conversion.target.is_empty()) {
            let settings = grpc_client.get_profile_exchange_rate_settings(profile_name.to_string()).await
                .context("Failed to load accounting conversion currency")?;
            for conversion in &mut form_state.conversions {
                if conversion.target.is_empty() {
                    conversion.target = settings.accounting_currency.clone();
                }
            }
        }
        if let Some(table) = table_detail {
            let rules = common::carry::CarryRules::try_from(table.carry_rules.clone().unwrap_or_default())
                .map_err(anyhow::Error::msg)
                .context("Invalid table carry rules")?;
            let layers = std::iter::once(rules.defaults.as_slice()).chain(rules.mine.iter()
                .flat_map(|mine| [mine.transfers.as_slice(), mine.seen_defaults.as_slice()]));
            for transfers in layers {
                common::carry::validate(transfers)
                    .map_err(anyhow::Error::msg)
                    .context("Invalid table carry rules")?;
            }
            form_state.carry_rules = rules;
            form_state.table_row_version = table.row_version;
        }
        form_state.is_global = is_global;
        form_state.owner_profile = owner_profile;
        form_state.set_reference_displays(reference_displays);
        form_state.set_link_projection_fields(projection_fields);
        form_state.linked_value_sources = table_detail
            .map(komp_app::scripts::linked_value_sources)
            .transpose()?
            .unwrap_or_default();
        form_state.set_read_only_fields(
            form_state.fields.iter().enumerate()
                .filter(|(_, field)| table_structure.columns.iter()
                    .any(|column| column.name == field.data_key && column.read_only)
                    || form_state.fixed_currencies.contains_key(&field.data_key)
                    || form_state.money_groups.iter().any(|group| matches!(
                        &group.currency, common::money_layout::CurrencyField::Source { name } if name == &field.data_key
                    )))
                .map(|(index, _)| index).collect(),
        );
        form_state.set_child_references(child_references);
        let quantity_ledger_fields = form_state
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| quantity_ledger_columns.contains(&field.data_key))
            .map(|(index, _)| index)
            .collect();
        form_state.set_quantity_ledger_fields(quantity_ledger_fields);
        if let Some(current_types) = table_column_types.get(table_name) {
            for field in &mut form_state.fields {
                if let Some(logical_type) = current_types.get(&field.data_key) {
                    field.field_type = logical_type.clone();
                }
            }
        }
        crate::pages::forms::revaluation::apply_labels(&mut form_state);
        form_state.set_catalog_suggestions(&profile_details.tables);
        form_state.set_user_preferences(
            app_state.auth_state.timezone.clone(),
            app_state.auth_state.phone_country.clone(),
        );
        form_state.table_column_types = table_column_types;
        form_state.table_column_currencies = table_column_currencies;
        form_state.column_money_rounding = table_detail
            .into_iter()
            .flat_map(|table| table.columns.iter())
            .map(|column| {
                common::proto::komp_ac::table_definition::MoneyRounding::try_from(column.rounding)
                    .map(|rounding| (column.name.clone(), rounding))
                    .with_context(|| format!("Invalid money rounding for '{}'", column.name))
            })
            .collect::<Result<_>>()?;
        form_state.set_table_scripts(table_scripts);

        #[cfg(feature = "validation")]
        match validation {
            Ok(response) => {
                let validation_set = build_form_validation_set(&form_state.fields, response.fields);
                form_state.set_validation_rules(validation_set.canvas, validation_set.server);
            }
            Err(error) => {
                tracing::warn!(
                    "Failed to fetch validation rules for {}.{}: {}",
                    profile_name,
                    table_name,
                    error
                );
            }
        }

        Ok(form_state)
    }

}
