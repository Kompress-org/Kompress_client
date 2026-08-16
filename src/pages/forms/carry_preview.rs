//! A read-only look at the row `:carry` would build next.
//!
//! The rows shown here are not described a second time: the preview clones the
//! form, runs the real [`FormState::begin_new_row`] on the copy and reads the
//! result, so what it shows and what the user gets are the same code path. The
//! copy is thrown away, and the open row is never touched.

use crate::config::colors::themes::Theme;
use crate::pages::forms::FormState;
use crate::pages::preview::{PreviewDocument, PreviewProvider, PreviewTarget};
use crate::services::grpc_client::GrpcClient;
use async_trait::async_trait;
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub const CARRY_PREVIEW_KIND: &str = "carry";

pub struct CarryPreviewProvider;

pub static CARRY_PREVIEW_PROVIDER: CarryPreviewProvider = CarryPreviewProvider;

pub fn target(form: &FormState) -> PreviewTarget {
    PreviewTarget::new(
        CARRY_PREVIEW_KIND,
        form.profile_name.clone(),
        form.table_name.clone(),
    )
}

/// One field the next row would arrive with a rule on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryRow {
    pub field: String,
    pub rule: &'static str,
    pub value: String,
}

/// What the next new row would hold, field by field, for the fields that have a
/// rule. Fields without one are left out: they are the ones a new row leaves
/// alone, and listing them would bury the answer.
pub fn rows(form: &FormState) -> Vec<CarryRow> {
    if form.carry_rules.is_empty() {
        return Vec::new();
    }
    let mut next = form.clone();
    next.begin_new_row();
    form.fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| {
            let rule = form.carry_rules.get(&field.data_key)?;
            Some(CarryRow {
                field: field.display_name.clone(),
                rule: rule.as_str(),
                value: next.values.get(index).cloned().unwrap_or_default(),
            })
        })
        .collect()
}

/// Everything the next row's values are a function of. The preview is rebuilt
/// when this changes and left alone when it does not, which keeps a per-frame
/// clone of the form off the render path.
///
/// The two source maps are hashed outright rather than trusted to move with
/// `edit_version`. Sorting a handful of entries each frame is far cheaper than
/// the clone this avoids, and it leaves no way for a source to change behind a
/// version number that happened not to bump.
pub fn fingerprint(form: &FormState) -> u64 {
    let mut hasher = DefaultHasher::new();
    form.id.hash(&mut hasher);
    form.edit_version.hash(&mut hasher);
    form.carry_rules.hash(&mut hasher);
    hash_unordered(&form.sticky_values, &mut hasher);
    hash_unordered(&form.last_row_values, &mut hasher);
    if let Some(filter) = &form.active_filter {
        hash_unordered(&filter.locked_values, &mut hasher);
    }
    hasher.finish()
}

/// Hash a map by its sorted entries, so an unchanged map hashes the same way
/// twice regardless of how it happens to be laid out.
fn hash_unordered(values: &std::collections::HashMap<String, String>, hasher: &mut DefaultHasher) {
    let mut entries = values.iter().collect::<Vec<_>>();
    entries.sort_unstable();
    entries.hash(hasher);
}

pub fn document(rows: Vec<CarryRow>, table: String) -> Arc<dyn PreviewDocument> {
    Arc::new(CarryDocument { rows, table })
}

#[async_trait]
impl PreviewProvider for CarryPreviewProvider {
    fn kind(&self) -> &'static str {
        CARRY_PREVIEW_KIND
    }

    fn description(&self) -> &'static str {
        "Show what the next new row would be filled with"
    }

    fn builds_locally(&self) -> bool {
        true
    }

    fn resolve_form(&self, form: &FormState) -> Option<PreviewTarget> {
        Some(target(form))
    }

    fn pending_title(&self, target: &PreviewTarget) -> String {
        format!("Next row · {}", target.resource_id)
    }

    async fn load(
        &self,
        _grpc_client: &mut GrpcClient,
        target: &PreviewTarget,
    ) -> Result<Arc<dyn PreviewDocument>, String> {
        Err(format!(
            "The {} preview is built from the open form, not loaded.",
            target.kind
        ))
    }
}

#[derive(Debug)]
struct CarryDocument {
    rows: Vec<CarryRow>,
    table: String,
}

impl PreviewDocument for CarryDocument {
    fn title(&self) -> String {
        format!("Next row · {}", self.table)
    }

    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        if self.rows.is_empty() {
            frame.render_widget(
                Paragraph::new("No fields carry into a new row. Set one with :carry FIELD RULE.")
                    .style(theme.muted),
                area,
            );
            return;
        }

        let field_width = self
            .rows
            .iter()
            .map(|row| row.field.chars().count())
            .max()
            .unwrap_or(0);
        let rule_width = self
            .rows
            .iter()
            .map(|row| row.rule.chars().count())
            .max()
            .unwrap_or(0);

        let lines = self
            .rows
            .iter()
            .map(|row| {
                let value = if row.value.is_empty() {
                    Span::styled("(empty)", theme.muted)
                } else {
                    Span::styled(row.value.clone(), theme.text)
                };
                Line::from(vec![
                    Span::styled(format!("{:field_width$}  ", row.field), theme.text),
                    Span::styled(format!("{:rule_width$}  ", row.rule), theme.muted),
                    value,
                ])
            })
            .collect::<Vec<_>>();

        frame.render_widget(Paragraph::new(lines), area);
    }
}

#[cfg(test)]
mod tests {
    use super::{fingerprint, rows};
    use crate::config::form_navigation::FieldBehaviour;
    use crate::pages::forms::state::FieldDefinition;
    use crate::pages::forms::FormState;
    use tui_pages::canvas::DataProvider;

    fn named_semantic_field(data_key: &str, data_type: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: data_key.to_string(),
            display_name: data_key.to_string(),
            data_key: data_key.to_string(),
            data_type: data_type.to_string(),
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn form() -> FormState {
        let mut form = FormState::new(
            "sales".to_string(),
            "invoice_lines".to_string(),
            vec![
                named_semantic_field("document_number", "text"),
                named_semantic_field("line_number", "text"),
                named_semantic_field("item_code", "text"),
            ],
        );
        form.carry_rules = [
            ("document_number".to_string(), FieldBehaviour::Copy),
            ("line_number".to_string(), FieldBehaviour::Increment),
        ]
        .into_iter()
        .collect();
        form.id = 44;
        form.values[0] = "INV-2026-0044".to_string();
        form.values[1] = "009".to_string();
        form.values[2] = "SKU-1".to_string();
        form
    }

    #[test]
    fn the_preview_shows_the_values_the_next_row_would_arrive_with() {
        let listed = rows(&form());

        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].rule, "copy");
        assert_eq!(listed[0].value, "INV-2026-0044");
        assert_eq!(listed[1].rule, "+1");
        assert_eq!(listed[1].value, "010");
    }

    #[test]
    fn building_the_preview_leaves_the_open_row_untouched() {
        let form = form();
        let _ = rows(&form);

        assert_eq!(form.field_value(0), "INV-2026-0044");
        assert_eq!(form.field_value(1), "009");
        assert_eq!(form.id, 44);
        assert!(!form.has_unsaved_changes());
    }

    #[test]
    fn a_form_with_no_rules_previews_nothing() {
        let mut form = form();
        form.carry_rules.clear();

        assert!(rows(&form).is_empty());
    }

    #[test]
    fn the_fingerprint_moves_only_when_the_next_row_would() {
        let form = form();
        let unchanged = form.clone();
        assert_eq!(fingerprint(&form), fingerprint(&unchanged));

        let mut edited = form.clone();
        edited.set_field_value(1, "010".to_string());
        assert_ne!(fingerprint(&form), fingerprint(&edited));

        let mut reruled = form.clone();
        reruled
            .carry_rules
            .insert("item_code".to_string(), FieldBehaviour::Sticky);
        assert_ne!(fingerprint(&form), fingerprint(&reruled));

        // A source moving on its own, with no edit to bump the version.
        let mut restuck = form.clone();
        restuck
            .sticky_values
            .insert("item_code".to_string(), "SKU-8841".to_string());
        assert_ne!(fingerprint(&form), fingerprint(&restuck));
    }
}
