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
use crate::pages::forms::behaviour::carry_fields;
use crate::pages::forms::carry_picker::{child_filter, source_values};
use crate::state::app::state::{AppState, PendingFormPickerSelection, PendingFormTarget};
use common::carry::CarryDestination;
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

    if form_state.fields.get(field_index)?.field_type.is_exchange_rate() {
        let record_id = form_state.values.get(field_index)?.parse::<i64>().ok().filter(|id| *id > 0)?;
        return Some(GoToDefinition::Row {
            path: format!("{}/rate_evidence", form_state.profile_name),
            record_id,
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
    if form.fields.get(index).is_some_and(|field| field.field_type.is_exchange_rate()) {
        return form.values.get(index).is_none_or(|value| value.trim().is_empty());
    }
    let Some(reference) = reference_field_for(form, index) else { return false; };
    form.fields.get(reference).is_some_and(|field|
        field.link_target_table.as_deref() == Some("conversions")
            && field.is_computed)
        && form.values.get(reference).is_some_and(|value| value.trim().is_empty())
}

/// Open the table the form's current reference field points at. A field holding
/// a row id opens that row; an empty field opens a new row.
pub fn go_to_definition(state: &mut AppState, path: &str) -> RoutingOutcome<AppAction> {
    let Some(editor) = state.editor_for_path_ref(path) else {
        state.interaction.command_message = crate::tr!("status-goto-definition-unavailable");
        return RoutingOutcome::none();
    };
    let source = editor.data_provider();
    let field = editor.current_field();
    if empty_conversion_proof(source, field) {
        state.interaction.command_message = crate::tr!("conversion-nothing-used");
        return RoutingOutcome::none();
    }
    let Some(target) = resolve(source, field) else {
        state.interaction.command_message = crate::tr!("status-goto-definition-unavailable");
        return RoutingOutcome::none();
    };

    let target_path = target.path().to_string();
    let (destination, filter) = match target {
        GoToDefinition::Row { record_id, .. } => {
            crate::pages::forms::picker::set_pending_selection(
                state,
                target_path.clone(),
                record_id,
            );
            state.interaction.command_message = crate::tr!(
                "status-goto-definition-row",
                "table" => target_path.clone(),
                "id" => record_id.to_string()
            );
            return RoutingOutcome::effect(AppAction::Navigate(AppView::Form(target_path)));
        }
        GoToDefinition::ChildRow { foreign_key, parent_id, .. } => (
            CarryDestination::Child {
                table: source.child_references[&field].child_table.clone(),
                link_column: foreign_key.clone(),
            },
            Some(child_filter(&foreign_key, parent_id)),
        ),
        GoToDefinition::NewRow { .. } => {
            let reference = reference_field_for(source, field)
                .expect("new linked row has a reference field");
            (CarryDestination::Parent {
                link_column: source.fields[reference].data_key.clone(),
            }, None)
        }
    };
    let rules = carry_fields(source.carry_rules.effective(), &destination)
        .cloned()
        .unwrap_or_default();
    let sources = match source_values(source, &rules) {
        Ok(sources) => sources,
        Err(error) => {
            state.pending_form_picker_selection = None;
            state.interaction.command_message = error;
            return RoutingOutcome::none();
        }
    };
    let target = if rules.is_empty() && filter.is_none() {
        PendingFormTarget::NewEntry
    } else {
        PendingFormTarget::CarryNewEntry { filter, rules, sources }
    };
    state.pending_form_picker_selection = Some(PendingFormPickerSelection {
        path: target_path.clone(),
        target,
    });
    state.interaction.command_message =
        crate::tr!("status-goto-definition-new", "table" => target_path.clone());
    RoutingOutcome::effect(AppAction::Navigate(AppView::Form(target_path)))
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
    use super::{GoToDefinition, resolve, source_values};
    use crate::pages::forms::state::{ChildReferenceField, ReferenceDisplayFields};
    use crate::pages::forms::{FieldDefinition, FormState};
    use common::carry::CarryRule;
    use std::collections::{BTreeMap, HashMap};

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
        let rules = BTreeMap::from([(
            "description".to_string(),
            CarryRule::Copy { source: "name".to_string() },
        )]);
        let values = source_values(&parent, &rules).unwrap();
        parent.values[0] = "Changed later".to_string();
        assert_eq!(
            values,
            HashMap::from([("name".to_string(), "Order description".to_string())])
        );
        assert!(source_values(&parent, &BTreeMap::new()).unwrap().is_empty());
    }

    #[test]
    fn child_carry_rejects_unknown_parent_fields() {
        let rules = BTreeMap::from([(
            "description".to_string(),
            CarryRule::Copy { source: "missing".to_string() },
        )]);
        assert!(source_values(&form_state(), &rules).is_err());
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
            data_key: "items".to_string(),
            field_type: common::field_type::FieldType::ChildReference,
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
