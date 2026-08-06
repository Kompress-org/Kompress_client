// src/pages/forms/definition.rs
//!
//! Go-to-definition for the forms page: `gd` on a reference field opens the
//! table that field points at. When the field holds a foreign key the target
//! table opens on that row; when it is empty the table opens as it is.
//!
//! The cursor may also sit on one of the read-only columns a reference projects
//! into the form (the `[auto]` fields following it), so those resolve back to
//! the reference they belong to.

use crate::pages::forms::FormState;

/// Where a go-to-definition on the current form field leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToDefinition {
    /// The reference holds a row id: open the target table on that row.
    Row { path: String, record_id: i64 },
    /// The reference is empty: open the target table without selecting a row.
    Table { path: String },
}

impl GoToDefinition {
    pub fn path(&self) -> &str {
        match self {
            Self::Row { path, .. } | Self::Table { path } => path,
        }
    }

    pub fn record_id(&self) -> Option<i64> {
        match self {
            Self::Row { record_id, .. } => Some(*record_id),
            Self::Table { .. } => None,
        }
    }
}

/// Resolve the form path (and row, when one is referenced) `field_index` leads
/// to. `None` when the field references nothing.
pub fn resolve(form_state: &FormState, field_index: usize) -> Option<GoToDefinition> {
    let reference_field = reference_field_for(form_state, field_index)?;
    let target_table = form_state
        .fields
        .get(reference_field)?
        .link_target_table
        .clone()?;
    let path = format!("{}/{}", form_state.profile_name, target_table);

    let record_id = form_state
        .values
        .get(reference_field)
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|record_id| *record_id > 0);

    Some(match record_id {
        Some(record_id) => GoToDefinition::Row { path, record_id },
        None => GoToDefinition::Table { path },
    })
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
    use crate::pages::forms::state::ReferenceDisplayFields;
    use crate::pages::forms::{FieldDefinition, FormState};

    fn field(data_key: &str, link_target_table: Option<&str>) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            data_type: "text".to_string(),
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
    fn empty_reference_resolves_to_the_table() {
        assert_eq!(
            resolve(&form_state(), 1),
            Some(GoToDefinition::Table {
                path: "profile/customers".to_string(),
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
    fn unparseable_reference_value_falls_back_to_the_table() {
        let mut form_state = form_state();
        form_state.values[1] = "not-an-id".to_string();

        assert_eq!(
            resolve(&form_state, 1),
            Some(GoToDefinition::Table {
                path: "profile/customers".to_string(),
            })
        );
    }
}
