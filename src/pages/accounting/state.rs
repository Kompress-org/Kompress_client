use super::model::{Period, kind_label};
use super::report::ReportDocument;
use common::proto::kompress::{accounting::*, auth::AuthorizationSnapshot};
use std::collections::HashMap;
use tui_pages::canvas::{ComputedContext, ComputedProvider, DataProvider, FormEditor};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    Trial,
    Book,
    Denomination,
    Opening,
}

impl ReportKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Trial => "trial-balance",
            Self::Book => "book-balances",
            Self::Denomination => "denomination-balances",
            Self::Opening => "opening-balances",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalFilter {
    Period,
    Unbalanced,
    Blocking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountingAction {
    Open(Option<String>),
    Menu,
    Periods,
    NewPeriod,
    Journals(JournalFilter),
    Report(ReportKind),
    Close,
    Reopen,
    Approve,
    Refresh,
    Save,
    SaveAndQuit,
    Revert,
    Previous,
    Next,
    PickField,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormMode {
    Period,
    Create,
    CloseReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKey {
    Kind,
    Start,
    End,
    Status,
    Previous,
    ClosedAt,
    ClosedBy,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub key: FieldKey,
    pub label: &'static str,
    pub value: String,
    pub editable: bool,
}

impl Field {
    pub fn new(
        key: FieldKey,
        label: &'static str,
        value: impl Into<String>,
        editable: bool,
    ) -> Self {
        Self {
            key,
            label,
            value: value.into(),
            editable,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AccountingForm {
    pub fields: Vec<Field>,
}

impl DataProvider for AccountingForm {
    fn field_count(&self) -> usize {
        self.fields.len()
    }
    fn field_name(&self, index: usize) -> &str {
        self.fields.get(index).map_or("", |field| field.label)
    }
    fn field_value(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map_or("", |field| field.value.as_str())
    }
    fn set_field_value(&mut self, index: usize, value: String) {
        if let Some(field) = self.fields.get_mut(index).filter(|field| field.editable) {
            field.value = value;
        }
    }
}

impl AccountingForm {
    pub fn value(&self, key: FieldKey) -> &str {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map_or("", |field| field.value.as_str())
    }
}

impl ComputedProvider for AccountingForm {
    fn handles_field(&self, index: usize) -> bool {
        self.fields.get(index).is_some_and(|field| !field.editable)
    }
    fn compute_field(&mut self, context: ComputedContext) -> String {
        self.field_value(context.target_field).to_string()
    }
    fn field_dependencies(&self, _: usize) -> Vec<usize> {
        Vec::new()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Access {
    ReadJournal,
    Manage,
}

#[derive(Debug, Clone, Default)]
pub struct Permissions {
    pub snapshot: AuthorizationSnapshot,
}

impl Permissions {
    pub fn permits(&self, access: Access, profile: &str) -> bool {
        let (object, action) = match access {
            Access::ReadJournal => (format!("journal:{profile}"), "read"),
            Access::Manage => ("struct:accounting".to_string(), "manage"),
        };
        self.snapshot.permissions.iter().any(|permission| {
            permission.action == action
                && match permission.object.strip_suffix('*') {
                    Some(prefix) => object.starts_with(prefix),
                    None => permission.object == object,
                }
        })
    }
}

#[derive(Debug)]
pub struct CloseBlocker {
    pub label: String,
    pub inspect: Option<PickerChoice>,
}

#[derive(Debug)]
pub struct CloseReview {
    pub period: Period,
    pub preview: Option<String>,
    pub blockers: Vec<CloseBlocker>,
    pub document: ReportDocument,
}

#[derive(Debug)]
pub struct AccountingPage {
    pub profile: String,
    pub periods: Vec<Period>,
    pub selected_id: Option<i64>,
    pub approval: ProfileApproval,
    pub permissions: Permissions,
    pub mode: FormMode,
    pub editor: FormEditor<AccountingForm>,
    pub baseline: Vec<String>,
    pub predecessor: Option<Period>,
    pub review: Option<CloseReview>,
}

impl AccountingPage {
    pub fn new(
        profile: String,
        periods: Vec<Period>,
        approval: ProfileApproval,
        permissions: Permissions,
    ) -> Self {
        let selected_id = periods.last().map(|period| period.id);
        let mut page = Self {
            profile,
            periods,
            selected_id,
            approval,
            permissions,
            mode: FormMode::Period,
            editor: FormEditor::new(AccountingForm::default()),
            baseline: Vec::new(),
            predecessor: None,
            review: None,
        };
        page.show_period();
        page
    }

    pub fn selected(&self) -> Option<&Period> {
        self.periods
            .iter()
            .find(|period| Some(period.id) == self.selected_id)
    }

    pub fn dirty(&self) -> bool {
        self.mode == FormMode::Create
            && self.editor.data_provider().capture_content() != self.baseline
    }

    pub fn set_form(&mut self, mode: FormMode, fields: Vec<Field>) {
        let form = AccountingForm { fields };
        self.baseline = form.capture_content();
        self.editor = FormEditor::new(form.clone());
        self.editor.set_computed_provider(form);
        self.mode = mode;
        self.review = None;
    }

    pub fn show_period(&mut self) {
        let mut fields = Vec::new();
        if let Some(period) = self.selected() {
            fields = vec![
                Field::new(FieldKey::Kind, "Type", kind_label(period.kind), false),
                Field::new(FieldKey::Start, "Start", period.start.to_string(), false),
                Field::new(FieldKey::End, "End", period.end.to_string(), false),
                Field::new(
                    FieldKey::Status,
                    "Status",
                    if self.approval.approved {
                        "Final"
                    } else if period.is_open() {
                        "Open"
                    } else {
                        "Closed"
                    },
                    false,
                ),
                Field::new(
                    FieldKey::Previous,
                    "Predecessor",
                    period
                        .previous_id
                        .map(|id| {
                            self.periods
                                .iter()
                                .chain(self.predecessor.iter())
                                .find(|period| period.id == id)
                                .map(Period::label)
                                .unwrap_or_else(|| format!("#{id}"))
                        })
                        .unwrap_or_else(|| "None".to_string()),
                    false,
                ),
            ];
            if !period.is_open() {
                fields.push(Field::new(
                    FieldKey::ClosedAt,
                    "Closed at",
                    &period.closed_at,
                    false,
                ));
                fields.push(Field::new(
                    FieldKey::ClosedBy,
                    "Closed by",
                    &period.closed_by,
                    false,
                ));
            }
        }
        self.set_form(FormMode::Period, fields);
    }

    pub fn select(&mut self, id: i64) -> bool {
        if self.periods.iter().any(|period| period.id == id) {
            self.selected_id = Some(id);
            self.show_period();
            true
        } else {
            false
        }
    }

    pub fn title(&self) -> String {
        let name = match self.mode {
            FormMode::Period => "periods",
            FormMode::Create => "new period",
            FormMode::CloseReview => "close review",
        };
        format!("{} / {name}", self.profile)
    }
}

#[derive(Debug, Clone)]
pub enum Mutation {
    Close {
        profile: String,
        period: Period,
        preview: String,
    },
    Reopen {
        profile: String,
        period: Period,
    },
    Approve {
        profile: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerChoice {
    Action(AccountingAction),
    Period(i64),
    Journal(i64),
    Predecessor(Option<i64>),
    Field(FieldKey, String),
    SourceRecord(String, String, i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountingPicker {
    pub profile: String,
    pub choices: Vec<PickerChoice>,
    pub predecessors: Vec<Period>,
}

#[derive(Default)]
pub struct AccountingRuntime {
    pub pages: HashMap<String, AccountingPage>,
    pub pending: Option<Mutation>,
    pub pending_discard: Option<String>,
    pub journal_previews: HashMap<(String, i64), Result<Journal, String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_fields_cannot_be_edited_by_canvas_or_undo() {
        let mut form = AccountingForm {
            fields: vec![Field::new(FieldKey::Status, "Status", "Open", false)],
        };
        form.set_field_value(0, "Closed".into());
        form.restore_content(&["Closed".into()]);
        assert_eq!(form.field_value(0), "Open");
    }

    #[test]
    fn permissions_follow_grants_instead_of_role_names() {
        use common::proto::kompress::auth::Permission;
        let permissions = Permissions {
            snapshot: AuthorizationSnapshot {
                role: "custom-accountant".into(),
                permissions: vec![Permission {
                    object: "journal:company*".into(),
                    action: "read".into(),
                }],
            },
        };
        assert!(permissions.permits(Access::ReadJournal, "company-a"));
        assert!(!permissions.permits(Access::ReadJournal, "other"));
        assert!(!permissions.permits(Access::Manage, "company-a"));
    }
}
