// src/pages/forms/definition.rs
//!
//! Go-to-definition for the forms page: `gd` on a reference field opens the
//! table that field points at. When the field holds a foreign key the target
//! table opens on that row; when it is empty the table opens on a new row.
//!
//! The cursor may also sit on one of the read-only columns a reference projects
//! into the form (the `[link]` fields following it), so those resolve back to
//! the reference they belong to.

use crate::buffer::AppView;
use crate::executor::action::AppAction;
use crate::pages::forms::FormState;
use crate::state::app::state::AppState;
use common::proto::komp_ac::search::{
    ColumnConstraint, MatchMode, SearchOrder, SearchOrderDirection,
};
use std::collections::HashMap;
use tui_pages::RoutingOutcome;

/// Where a go-to-definition on the current form field leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToDefinition {
    /// The reference holds a row id: open the target table on that row.
    Row { path: String, record_id: i64 },
    /// The reference is empty: open a new row in the target table.
    NewRow { path: String },
    /// A reverse FK opens a new child row with its parent already selected.
    ChildRow {
        path: String,
        foreign_key: String,
        parent_id: i64,
    },
}

impl GoToDefinition {
    pub fn path(&self) -> &str {
        match self {
            Self::Row { path, .. } | Self::NewRow { path } | Self::ChildRow { path, .. } => path,
        }
    }

    pub fn record_id(&self) -> Option<i64> {
        match self {
            Self::Row { record_id, .. } => Some(*record_id),
            Self::NewRow { .. } | Self::ChildRow { .. } => None,
        }
    }
}

/// Resolve the form path (and row, when one is referenced) `field_index` leads
/// to. `None` when the field references nothing.
pub fn resolve(form_state: &FormState, field_index: usize) -> Option<GoToDefinition> {
    if let Some(child) = form_state.child_references.get(&field_index) {
        if form_state.id <= 0 {
            return None;
        }
        return Some(GoToDefinition::ChildRow {
            path: format!(
                "{}/{}",
                form_state.child_reference_profile, child.child_table
            ),
            foreign_key: child.foreign_key.clone(),
            parent_id: form_state.id,
        });
    }

    let reference_field = reference_field_for(form_state, field_index)?;
    let target_table = form_state
        .fields
        .get(reference_field)?
        .link_target_table
        .clone()?;
    let path = format!("{}/{}", form_state.profile_name, target_table);

    let value = form_state.values.get(reference_field)?.trim();
    if target_table == common::company_registry::DIRECTORY_TABLE
        && (value.is_empty()
            || form_state
                .company_autocomplete
                .unaccepted
                .contains(&reference_field))
    {
        return Some(GoToDefinition::NewRow {
            path: format!("{}/{}", form_state.profile_name, common::company_registry::DIRECTORY_TABLE),
        });
    }
    if value.is_empty() {
        if empty_conversion_proof(form_state, reference_field) { return None; }
        return Some(GoToDefinition::NewRow { path });
    }

    let record_id = value
        .parse::<i64>()
        .ok()
        .filter(|record_id| *record_id > 0)?;
    Some(GoToDefinition::Row { path, record_id })
}

fn empty_conversion_proof(form: &FormState, index: usize) -> bool {
    let Some(reference) = reference_field_for(form, index) else { return false; };
    form.fields.get(reference).is_some_and(|field|
        field.link_target_table.as_deref() == Some("conversions")
            && field.is_computed)
        && form.values.get(reference).is_some_and(|value| value.trim().is_empty())
}

/// Open the table the form's current reference field points at. A field holding
/// a row id opens that row; an empty field opens a new row.
pub fn go_to_definition(state: &mut AppState, path: &str) -> RoutingOutcome<AppAction> {
    if state.editor_for_path_ref(path).is_some_and(|editor|
        empty_conversion_proof(editor.data_provider(), editor.current_field()))
    {
        state.interaction.command_message = crate::tr!("conversion-nothing-used");
        return RoutingOutcome::none();
    }
    let target = state
        .editor_for_path_ref(path)
        .and_then(|editor| resolve(editor.data_provider(), editor.current_field()));

    let Some(target) = target else {
        state.interaction.command_message = crate::tr!("status-goto-definition-unavailable");
        return RoutingOutcome::none();
    };

    let target_path = target.path().to_string();
    let child_values = if let GoToDefinition::ChildRow { foreign_key, .. } = &target {
        let Some(parent) = state.form_state_for_path_ref(path) else {
            state.interaction.command_message = crate::tr!("status-goto-definition-unavailable");
            return RoutingOutcome::none();
        };
        let child_table = target_path.rsplit('/').next().unwrap_or_default();
        let fields = state
            .form_navigation
            .tables
            .get(&parent.navigation_path())
            .and_then(|table| table.children.get(&format!("{child_table}/{foreign_key}")));
        match child_carry_values(parent, fields) {
            Ok(values) => values,
            Err(error) => {
                state.interaction.command_message = error;
                return RoutingOutcome::none();
            }
        }
    } else {
        HashMap::new()
    };
    state.interaction.command_message = match target.record_id() {
        Some(record_id) => {
            crate::pages::forms::picker::set_pending_selection(
                state,
                target_path.clone(),
                record_id,
            );
            crate::tr!(
                "status-goto-definition-row",
                "table" => target_path.clone(),
                "id" => record_id.to_string()
            )
        }
        None => {
            if let GoToDefinition::ChildRow {
                foreign_key,
                parent_id,
                ..
            } = &target
            {
                crate::pages::forms::picker::set_pending_filtered_new_entry(
                    state,
                    target_path.clone(),
                    crate::pages::forms::FormFilter {
                        linked: Vec::new(),
                        children: Vec::new(),
                        free_query: String::new(),
                        constraints: vec![ColumnConstraint {
                            column: foreign_key.clone(),
                            query: parent_id.to_string(),
                            mode: MatchMode::Exact as i32,
                        }],
                        order: Some(SearchOrder {
                            column: "position".to_string(),
                            direction: SearchOrderDirection::Asc as i32,
                        }),
                        locked_values: HashMap::from([(
                            foreign_key.clone(),
                            parent_id.to_string(),
                        )]),
                    },
                    child_values,
                );
            } else {
                crate::pages::forms::picker::set_pending_new_entry(state, target_path.clone());
            }
            crate::tr!("status-goto-definition-new", "table" => target_path.clone())
        }
    };

    let transfer = state.form_state_for_path_ref(path).and_then(|source| {
        let (key, filter) = match &target {
            GoToDefinition::ChildRow {
                foreign_key,
                parent_id,
                ..
            } => {
                let table = target_path.rsplit('/').next()?;
                (
                    format!("child:{table}/{foreign_key}"),
                    Some(crate::pages::forms::carry_picker::child_filter(
                        foreign_key,
                        *parent_id,
                    )),
                )
            }
            GoToDefinition::NewRow { .. } => {
                let field = state.editor_for_path_ref(path)?.current_field();
                let reference = reference_field_for(source, field)?;
                let table = target_path.rsplit('/').next()?;
                (
                    format!("link:{table}/{}", source.fields[reference].data_key),
                    None,
                )
            }
            _ => return None,
        };
        let rules = crate::pages::forms::carry_picker::rules_for(
            &state.form_navigation,
            &source.navigation_path(),
            &key,
        );
        if rules.is_empty() {
            return None;
        }
        Some((
            filter,
            crate::pages::forms::carry_picker::source_values(source, &rules),
            rules,
        ))
    });
    if let Some((filter, sources, mappings)) = transfer {
        match sources {
            Ok(sources) => {
                state.pending_form_picker_selection =
                    Some(crate::state::app::state::PendingFormPickerSelection {
                        path: target_path.clone(),
                        target: crate::state::app::state::PendingFormTarget::CarryNewEntry {
                            filter,
                            mappings,
                            sources,
                        },
                    })
            }
            Err(error) => {
                state.pending_form_picker_selection = None;
                state.interaction.command_message = error;
                return RoutingOutcome::none();
            }
        }
    }
    RoutingOutcome::effect(AppAction::Navigate(AppView::Form(target_path)))
}

fn child_carry_values(
    parent: &FormState,
    fields: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<HashMap<String, String>, String> {
    fields
        .into_iter()
        .flatten()
        .map(|(target, source)| {
            let index = parent
                .fields
                .iter()
                .position(|field| field.data_key == *source)
                .ok_or_else(|| format!("Child carry source field not found: {source}"))?;
            if parent.is_child_reference(index) || parent.is_reference_display(index) {
                return Err(format!("Child carry source must be a data field: {source}"));
            }
            let value = parent
                .canonical_server_value(index, &parent.values[index])
                .map_err(|error| format!("Child carry source {source}: {error}"))?;
            Ok((target.clone(), value))
        })
        .collect()
}

/// The reference a form field belongs to: the field itself when it is the
/// reference, otherwise the reference whose display columns it projects.
fn reference_field_for(form_state: &FormState, field_index: usize) -> Option<usize> {
    if form_state.is_link_field(field_index) {
        return Some(field_index);
    }

    form_state
        .reference_displays
        .values()
        .find(|display| display.read_only_fields.contains(&field_index))
        .map(|display| display.reference_field)
}

#[cfg(test)]
mod tests {
    use super::{GoToDefinition, resolve};
    use crate::pages::forms::state::{ChildReferenceField, ReferenceDisplayFields};
    use crate::pages::forms::{FieldDefinition, FormState};

    fn field(data_key: &str, link_target_table: Option<&str>) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            field_type: common::field_type::FieldType::Text,
            is_link: link_target_table.is_some(),
            is_computed: false,
            link_target_table: link_target_table.map(str::to_string),
        }
    }

    /// `name`, then a `customer_id` reference followed by one of its projected
    /// display columns.
    fn form_state() -> FormState {
        let mut form_state = FormState::new(
            "profile".to_string(),
            "orders".to_string(),
            vec![
                field("name", None),
                field("customer_id", Some("customers")),
                field("__link_display_customer_id_1", None),
            ],
        );
        form_state.set_reference_displays(vec![ReferenceDisplayFields {
            reference_field: 1,
            read_only_fields: vec![2],
        }]);
        form_state
    }

    #[test]
    fn empty_generated_conversion_proof_does_not_create_a_row() {
        let mut form = form_state();
        form.fields[1].link_target_table = Some("conversions".into());
        form.fields[1].is_computed = true;
        assert_eq!(resolve(&form, 1), None);
        form.values[1] = "42".into();
        assert_eq!(resolve(&form, 1), Some(GoToDefinition::Row {
            path: "profile/conversions".into(), record_id: 42,
        }));
    }

    #[test]
    fn child_carry_captures_only_mapped_parent_fields() {
        let mut parent = form_state();
        parent.values[0] = "Order description".to_string();
        parent.values[1] = "42".to_string();
        let fields =
            std::collections::BTreeMap::from([("description".to_string(), "name".to_string())]);
        let values = super::child_carry_values(&parent, Some(&fields)).unwrap();
        parent.values[0] = "Changed later".to_string();
        assert_eq!(
            values,
            std::collections::HashMap::from([(
                "description".to_string(),
                "Order description".to_string()
            ),])
        );
        assert!(super::child_carry_values(&parent, None).unwrap().is_empty());
    }

    #[test]
    fn child_carry_rejects_unknown_parent_fields() {
        let fields =
            std::collections::BTreeMap::from([("description".to_string(), "missing".to_string())]);
        assert!(super::child_carry_values(&form_state(), Some(&fields)).is_err());
    }

    #[test]
    fn filled_reference_resolves_to_its_row() {
        let mut form_state = form_state();
        form_state.values[1] = "42".to_string();

        assert_eq!(
            resolve(&form_state, 1),
            Some(GoToDefinition::Row {
                path: "profile/customers".to_string(),
                record_id: 42,
            })
        );
    }

    #[test]
    fn empty_reference_resolves_to_a_new_row() {
        assert_eq!(
            resolve(&form_state(), 1),
            Some(GoToDefinition::NewRow {
                path: "profile/customers".to_string(),
            })
        );
    }

    #[test]
    fn unselected_company_opens_manual_creation_instead_of_generated_storage() {
        let mut form = form_state();
        form.fields[1].link_target_table = Some(common::company_registry::DIRECTORY_TABLE.into());
        assert_eq!(
            resolve(&form, 1),
            Some(GoToDefinition::NewRow {
                path: format!("profile/{}", common::company_registry::DIRECTORY_TABLE)
            })
        );
        form.values[1] = "00123456".into();
        form.company_autocomplete.unaccepted.insert(1);
        assert_eq!(
            resolve(&form, 1),
            Some(GoToDefinition::NewRow {
                path: format!("profile/{}", common::company_registry::DIRECTORY_TABLE)
            })
        );
    }

    #[test]
    fn projected_display_column_resolves_through_its_reference() {
        let mut form_state = form_state();
        form_state.values[1] = "7".to_string();

        assert_eq!(
            resolve(&form_state, 2),
            Some(GoToDefinition::Row {
                path: "profile/customers".to_string(),
                record_id: 7,
            })
        );
    }

    #[test]
    fn plain_field_references_nothing() {
        assert_eq!(resolve(&form_state(), 0), None);
    }

    #[test]
    fn unparseable_reference_value_resolves_to_nothing() {
        let mut form_state = form_state();
        form_state.values[1] = "not-an-id".to_string();

        assert_eq!(resolve(&form_state, 1), None);
    }

    #[test]
    fn child_reference_opens_a_new_row_with_the_parent_fk() {
        let mut form_state = form_state();
        form_state.id = 42;
        form_state.fields.push(FieldDefinition {
            original_display_name: "items".to_string(),
            display_name: "items [ch]".to_string(),
            data_key: "__child_reference_items".to_string(),
            field_type: common::field_type::FieldType::BigInt,
            is_link: false,
            is_computed: true,
            link_target_table: None,
        });
        form_state.values.push("3".to_string());
        form_state.baseline_values.push("3".to_string());
        form_state.set_child_references(vec![ChildReferenceField {
            field_index: 3,
            child_table: "items".to_string(),
            foreign_key: "orders_id".to_string(),
        }]);

        assert_eq!(
            resolve(&form_state, 3),
            Some(GoToDefinition::ChildRow {
                path: "profile/items".to_string(),
                foreign_key: "orders_id".to_string(),
                parent_id: 42,
            })
        );
    }
}
