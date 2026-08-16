//! A read-only look at the row `:carry` would build next.
//!
//! The row shown here is not described a second time: the preview clones the
//! form, runs the real [`FormState::begin_new_row`] on the copy and reads the
//! result, so what it shows and what the user gets are the same code path. The
//! copy is thrown away, and the open row is never touched.
//!
//! It shows the whole form, not only the fields with a rule: the point is to
//! see a blank new entry the way it would actually arrive, so the fields you
//! would still have to type are as much of the answer as the ones that arrive
//! filled.

use crate::config::colors::themes::Theme;
use crate::config::form_navigation::FieldBehaviour;
use crate::pages::forms::FormState;
use crate::pages::preview::{PreviewDocument, PreviewTarget};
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

pub const DESCRIPTION: &str = "Show what the next new row would be filled with";

pub fn target(form: &FormState) -> PreviewTarget {
    PreviewTarget::new(
        CARRY_PREVIEW_KIND,
        form.profile_name.clone(),
        form.table_name.clone(),
    )
}

/// The form a preview belongs to, spelled the way the rest of the client spells
/// it. Both directions live here so the two never drift apart.
pub fn path_of(form: &FormState) -> String {
    format!("{}/{}", form.profile_name, form.table_name)
}

pub fn form_path(target: &PreviewTarget) -> String {
    format!("{}/{}", target.profile_name, target.resource_id)
}

/// A rule being typed into the command bar, before it has been committed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DraftRule {
    /// A field named, its rule not chosen yet.
    Pending,
    /// `:carry FIELD default` — the field goes back to having no rule.
    Cleared,
    Set(FieldBehaviour),
}

/// A field named in the command bar, and what it would be given.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CarryDraft {
    pub field: String,
    pub rule: DraftRule,
}

/// Why the preview is open, which is what decides when it shuts again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryArm {
    /// The user is typing a carry command. Backing the command out again takes
    /// the preview with it -- it was only ever there to show what was being
    /// typed.
    Typing,
    /// A carry command was run. The pane outlives the command bar on purpose:
    /// setting three rules in a row should not make it flicker once per
    /// command.
    Committed,
}

/// What the carry preview is showing, and for which form.
#[derive(Debug, Clone, Default)]
pub struct CarryPreviewSession {
    armed: Option<(String, CarryArm)>,
    draft: Option<CarryDraft>,
}

impl CarryPreviewSession {
    /// Open the preview for as long as the command is being typed. A form that
    /// already ran a carry command keeps the stronger reason.
    pub fn arm_typing(&mut self, path: impl Into<String>) {
        let path = path.into();
        if self.armed.as_ref().is_some_and(|(armed, arm)| {
            *armed == path && *arm == CarryArm::Committed
        }) {
            return;
        }
        self.armed = Some((path, CarryArm::Typing));
    }

    /// Open the preview until it is closed by hand.
    pub fn arm_committed(&mut self, path: impl Into<String>) {
        self.armed = Some((path.into(), CarryArm::Committed));
    }

    /// The command being typed is gone -- backed out, or abandoned with the
    /// command bar. A preview that only existed to show it goes too.
    pub fn abandon_typing(&mut self) {
        self.draft = None;
        if self.armed.as_ref().is_some_and(|(_, arm)| *arm == CarryArm::Typing) {
            self.armed = None;
        }
    }

    pub fn disarm(&mut self) {
        self.armed = None;
        self.draft = None;
    }

    pub fn is_armed_for(&self, path: &str) -> bool {
        self.armed
            .as_ref()
            .is_some_and(|(armed, _)| armed == path)
    }

    pub fn set_draft(&mut self, draft: Option<CarryDraft>) {
        self.draft = draft;
    }

    pub fn draft(&self) -> Option<&CarryDraft> {
        self.draft.as_ref()
    }

    pub fn clear_draft(&mut self) {
        self.draft = None;
    }
}

/// One field of the row a new entry would arrive as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryField {
    pub field: String,
    /// The rule that filled it, if any -- the draft included.
    pub rule: Option<&'static str>,
    pub value: String,
    /// Whether this is the field the command bar is on right now.
    pub drafted: bool,
}

/// The form with the half-typed rule folded in, ready to be asked what a new
/// row looks like.
fn with_draft(form: &FormState, draft: Option<&CarryDraft>) -> FormState {
    let mut next = form.clone();
    match draft {
        Some(CarryDraft {
            field,
            rule: DraftRule::Set(rule),
        }) => {
            next.carry_rules.insert(field.clone(), *rule);
        }
        Some(CarryDraft {
            field,
            rule: DraftRule::Cleared,
        }) => {
            next.carry_rules.remove(field);
        }
        _ => {}
    }
    next
}

/// Every field of the blank row a new entry would start from, in form order.
pub fn rows(form: &FormState, draft: Option<&CarryDraft>) -> Vec<CarryField> {
    let mut next = with_draft(form, draft);
    let rules = next.carry_rules.clone();
    next.begin_new_row();
    form.fields
        .iter()
        .enumerate()
        .map(|(index, field)| CarryField {
            field: field.display_name.clone(),
            rule: rules.get(&field.data_key).map(FieldBehaviour::as_str),
            value: next.values.get(index).cloned().unwrap_or_default(),
            drafted: draft.is_some_and(|draft| draft.field == field.data_key),
        })
        .collect()
}

/// Whether the preview would still show the same thing. The form owns most of
/// this: it is the one that knows every input `begin_new_row` reads. The draft
/// is added here, so a rule being typed redraws the pane as it is typed.
pub fn fingerprint(form: &FormState, draft: Option<&CarryDraft>) -> u64 {
    let mut hasher = DefaultHasher::new();
    with_draft(form, draft).new_row_fingerprint().hash(&mut hasher);
    draft.hash(&mut hasher);
    hasher.finish()
}

pub fn build(form: &FormState, draft: Option<&CarryDraft>) -> Arc<dyn PreviewDocument> {
    Arc::new(CarryDocument {
        rows: rows(form, draft),
        table: form.table_name.clone(),
    })
}

pub fn pending_title(target: &PreviewTarget) -> String {
    format!("New entry · {}", target.resource_id)
}

#[derive(Debug)]
struct CarryDocument {
    rows: Vec<CarryField>,
    table: String,
}

impl PreviewDocument for CarryDocument {
    fn title(&self) -> String {
        format!("New entry · {}", self.table)
    }

    fn render(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        if self.rows.is_empty() {
            frame.render_widget(
                Paragraph::new("This form has no fields to fill.").style(theme.muted),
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
            .filter_map(|row| row.rule)
            .map(|rule| rule.chars().count())
            .max()
            .unwrap_or(0);

        let lines = self
            .rows
            .iter()
            .map(|row| {
                // The field the command bar is on is the one about to change,
                // so it is the one worth finding at a glance.
                let label_style = if row.drafted {
                    theme.success
                } else if row.rule.is_some() {
                    theme.text
                } else {
                    theme.muted
                };
                let value = if row.value.is_empty() {
                    Span::styled("(empty)", theme.muted)
                } else if row.drafted {
                    Span::styled(row.value.clone(), theme.success)
                } else {
                    Span::styled(row.value.clone(), theme.text)
                };
                Line::from(vec![
                    Span::styled(format!("{:field_width$}  ", row.field), label_style),
                    Span::styled(
                        format!("{:rule_width$}  ", row.rule.unwrap_or("")),
                        theme.muted,
                    ),
                    value,
                ])
            })
            .collect::<Vec<_>>();

        frame.render_widget(Paragraph::new(lines), area);
    }
}

#[cfg(test)]
mod tests {
    use super::{CarryDraft, CarryPreviewSession, DraftRule, fingerprint, rows};
    use crate::config::form_navigation::FieldBehaviour;
    use crate::pages::forms::FormState;
    use crate::pages::forms::state::FieldDefinition;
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
        let listed = rows(&form(), None);

        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].rule, Some("copy"));
        assert_eq!(listed[0].value, "INV-2026-0044");
        assert_eq!(listed[1].rule, Some("+1"));
        assert_eq!(listed[1].value, "010");
    }

    #[test]
    fn a_field_without_a_rule_is_shown_as_the_blank_it_would_be() {
        let listed = rows(&form(), None);

        assert_eq!(listed[2].field, "item_code");
        assert_eq!(listed[2].rule, None);
        assert_eq!(listed[2].value, "", "a new entry arrives empty here");
    }

    #[test]
    fn a_rule_being_typed_shows_before_it_is_committed() {
        let draft = CarryDraft {
            field: "item_code".to_string(),
            rule: DraftRule::Set(FieldBehaviour::Copy),
        };

        let listed = rows(&form(), Some(&draft));

        assert_eq!(listed[2].value, "SKU-1");
        assert_eq!(listed[2].rule, Some("copy"));
        assert!(listed[2].drafted);
    }

    #[test]
    fn typing_default_takes_the_rule_away_in_the_preview() {
        let draft = CarryDraft {
            field: "line_number".to_string(),
            rule: DraftRule::Cleared,
        };

        let listed = rows(&form(), Some(&draft));

        assert_eq!(listed[1].rule, None);
        assert_eq!(listed[1].value, "");
    }

    #[test]
    fn naming_a_field_marks_it_before_a_rule_is_chosen() {
        let draft = CarryDraft {
            field: "item_code".to_string(),
            rule: DraftRule::Pending,
        };

        let listed = rows(&form(), Some(&draft));

        assert!(listed[2].drafted);
        assert_eq!(listed[2].rule, None, "nothing was chosen yet");
    }

    #[test]
    fn backing_out_of_a_half_typed_command_shuts_the_preview() {
        let mut session = CarryPreviewSession::default();
        session.arm_typing("sales/invoice_lines");
        assert!(session.is_armed_for("sales/invoice_lines"));

        session.abandon_typing();

        assert!(!session.is_armed_for("sales/invoice_lines"));
    }

    #[test]
    fn a_command_that_was_run_keeps_the_preview_open() {
        let mut session = CarryPreviewSession::default();
        session.arm_committed("sales/invoice_lines");

        session.abandon_typing();

        assert!(session.is_armed_for("sales/invoice_lines"));
    }

    #[test]
    fn typing_a_command_again_does_not_weaken_one_that_was_run() {
        let mut session = CarryPreviewSession::default();
        session.arm_committed("sales/invoice_lines");

        session.arm_typing("sales/invoice_lines");
        session.abandon_typing();

        assert!(session.is_armed_for("sales/invoice_lines"));
    }

    #[test]
    fn building_the_preview_leaves_the_open_row_untouched() {
        let form = form();
        let _ = rows(&form, None);

        assert_eq!(form.field_value(0), "INV-2026-0044");
        assert_eq!(form.field_value(1), "009");
    }

    #[test]
    fn the_fingerprint_moves_only_when_the_next_row_would() {
        let form = form();
        let baseline = fingerprint(&form, None);
        let draft = CarryDraft {
            field: "item_code".to_string(),
            rule: DraftRule::Set(FieldBehaviour::Copy),
        };

        assert_eq!(baseline, fingerprint(&form, None));
        assert_ne!(baseline, fingerprint(&form, Some(&draft)));
    }
}
