use crate::config::colors::themes::Theme;
use crate::focus_manager::{ClientFocusManager, FocusIntent, FocusManagerExt, show_picker};
use crate::pages::forms::behaviour::{carry_fields, set_carry_fields};
use crate::pages::forms::{FormFilter, FormState};
use crate::picker::{ClientPickerMode, PickerData, PickerEntry};
use crate::services::{grpc_client::GrpcClient, ui_service::UiService};
use crate::state::app::state::{AppState, CarryScope, PendingFormPickerSelection, PendingFormTarget};
use anyhow::{Context, Result};
use common::carry::{CarryDestination, CarryRule, CarryRuleKind, CarryTransfer};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::collections::{BTreeMap, HashMap};
use tui_pages::canvas::{FormEditor, TextInput};

#[derive(Debug, Clone)]
struct Destination {
    label: String,
    path: String,
    kind: CarryDestination,
    field: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Source,
    Target,
    Destination,
    Rule,
}

pub struct CarryPicker {
    source_path: String,
    source: FormState,
    target: Option<FormState>,
    scope: CarryScope,
    working: Vec<CarryTransfer>,
    destinations: Vec<Destination>,
    destination: usize,
    source_field: usize,
    target_field: usize,
    selected_source: Option<String>,
    step: Step,
    popup_return: Step,
    toolbar: bool,
    action_index: usize,
    searching: bool,
    rule: usize,
    needs_load: bool,
    message: String,
    source_editor: FormEditor<FormState>,
    target_editor: Option<FormEditor<FormState>>,
    opened: bool,
    confirming_exit: bool,
    save_requested: Option<bool>,
}

const REMOVE_RULE: usize = CarryRuleKind::ALL.len();

/// What one carry menu row does. Stored in [`ClientPickerMode::Carry`] in the
/// same order as the picker entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryMenuItem {
    Field(usize),
    Destination(usize),
    ChooseDestination,
    Rule(CarryRuleKind),
    RemoveRule,
    Back,
    Toolbar(CarryToolbarAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryToolbarAction {
    SwitchSide,
    Rule,
    Save,
    Cancel,
}

/// The form side the horizontal keys move to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrySide {
    Source,
    Target,
}

fn rule_label(rule: CarryRuleKind) -> &'static str {
    match rule {
        CarryRuleKind::Copy => "Copy",
        CarryRuleKind::Increment => "Increment (+1)",
        CarryRuleKind::Sticky => "Sticky",
        CarryRuleKind::Today => "Today",
        CarryRuleKind::Clear => "Clear",
    }
}

fn rule_annotation(rule: CarryRuleKind) -> &'static str {
    match rule {
        CarryRuleKind::Increment => "+1",
        _ => rule.as_str(),
    }
}

impl CarryPicker {
    pub fn open(state: &AppState, path: &str) -> Result<Self, String> {
        let editor = state
            .editor_for_path_ref(path)
            .ok_or("Carry needs a loaded form")?;
        let source = editor.data_provider().clone();
        let field = editor.current_field();
        let mut destinations = vec![Destination {
            label: "Same table · New entry".to_string(),
            path: path.to_string(),
            kind: CarryDestination::This,
            field: None,
        }];
        for (index, definition) in source.fields.iter().enumerate() {
            if let Some(child) = source.child_references.get(&index) {
                if source.id > 0 {
                    destinations.push(Destination {
                        label: format!("{} · New child ({})", child.child_table, child.foreign_key),
                        path: format!("{}/{}", source.child_reference_profile, child.child_table),
                        kind: CarryDestination::Child {
                            table: child.child_table.clone(),
                            link_column: child.foreign_key.clone(),
                        },
                        field: Some(index),
                    });
                }
            } else if let Some(table) = &definition.link_target_table {
                destinations.push(Destination {
                    label: format!("{table} · New entry ({})", definition.data_key),
                    path: format!("{}/{table}", source.profile_name),
                    kind: CarryDestination::Parent {
                        link_column: definition.data_key.clone(),
                    },
                    field: Some(index),
                });
            }
        }
        let reference_field = source
            .reference_displays
            .values()
            .find(|display| display.read_only_fields.contains(&field))
            .map_or(field, |display| display.reference_field);
        let destination = destinations
            .iter()
            .position(|item| item.field == Some(reference_field))
            .unwrap_or(0);
        if source.is_child_reference(field) && source.id <= 0 {
            return Err("Save the parent before carrying to its children".to_string());
        }
        let scope = state.carry_edit_scope();
        Ok(Self {
            source_path: path.to_string(),
            source_editor: FormEditor::new(source.clone()),
            scope,
            working: scope.rules(&source.carry_rules).to_vec(),
            source,
            target: None,
            destinations,
            destination,
            source_field: field,
            target_field: 0,
            selected_source: None,
            step: Step::Source,
            popup_return: Step::Source,
            toolbar: false,
            action_index: 0,
            searching: false,
            rule: 0,
            needs_load: true,
            message: String::new(),
            target_editor: None,
            opened: false,
            confirming_exit: false,
            save_requested: None,
        })
    }

    fn destination(&self) -> &Destination {
        &self.destinations[self.destination]
    }

    fn rules(&self) -> BTreeMap<String, CarryRule> {
        carry_fields(&self.working, &self.destination().kind)
            .cloned()
            .unwrap_or_default()
    }

    fn has_unsaved_changes(&self) -> bool {
        self.working.as_slice() != self.scope.rules(&self.source.carry_rules)
    }

    fn switch_scope(&mut self) -> Result<()> {
        anyhow::ensure!(!self.has_unsaved_changes(), "Save or discard changes before switching scope.");
        self.scope = match self.scope {
            CarryScope::Mine => CarryScope::Everyone,
            CarryScope::Everyone => CarryScope::Mine,
        };
        self.working = self.scope.rules(&self.source.carry_rules).to_vec();
        self.selected_source = None;
        self.rule = 0;
        self.message.clear();
        self.rebuild()
    }

    fn filter(&self) -> Option<FormFilter> {
        match &self.destination().kind {
            CarryDestination::This => self.source.active_filter.clone(),
            CarryDestination::Child { link_column, .. } => {
                Some(child_filter(link_column, self.source.id))
            }
            CarryDestination::Parent { .. } => None,
        }
    }

    async fn load(&mut self, state: &mut AppState, grpc: &mut GrpcClient) -> Result<()> {
        self.needs_load = false;
        let mut target = if self.destination().kind == CarryDestination::This {
            self.source.clone()
        } else if let Some(form) = state.form_state_for_path_ref(&self.destination().path) {
            form.clone()
        } else {
            let (profile, table) = self
                .destination()
                .path
                .split_once('/')
                .context("Invalid destination")?;
            UiService::load_table_view(grpc, state, profile, table).await?
        };
        target.active_filter = self.filter();
        target.unfiltered_navigation = state.form_navigation
            .unfiltered_navigation_for_table(&target.navigation_path());
        target.set_jiff_date_order(self.source.jiff_date_order);
        target.set_date_words(self.source.date_words.clone());
        if target.profile_name == self.source.profile_name {
            target.set_accounting_year(self.source.accounting_year);
        }
        if self.destination().kind != CarryDestination::This && target.active_filter.is_none() {
            UiService::load_last_table_data(grpc, &mut target).await?;
        }
        self.target = Some(target);
        self.target_field = 0;
        self.rebuild()?;
        self.message.clear();
        Ok(())
    }

    fn rebuild(&mut self) -> Result<()> {
        let rules = self.rules();
        let sources = source_values(&self.source, &rules).map_err(anyhow::Error::msg)?;
        let same = self.destination().kind == CarryDestination::This;
        if let Some(target) = &mut self.target {
            if same {
                target.carry_rules = Default::default();
            }
            target.begin_new_row();
            target
                .apply_carry_transfer(&rules, &sources)
                .map_err(anyhow::Error::msg)?;
        }
        if let Some(target) = &self.target {
            if let Some(editor) = &mut self.target_editor {
                *editor.data_provider_mut() = target.clone();
            } else {
                self.target_editor = Some(FormEditor::new(target.clone()));
            }
        }
        Ok(())
    }

    fn select_source(&mut self) {
        if self.source.is_child_reference(self.source_field)
            || self.source.is_reference_display(self.source_field)
        {
            self.message = "Choose a data field as the source.".to_string();
            return;
        }
        let Some(field) = self.source.fields.get(self.source_field) else {
            return;
        };
        self.selected_source = Some(field.data_key.clone());
        if let Some(target) = &self.target {
            self.target_field = target
                .fields
                .iter()
                .position(|other| other.data_key == field.data_key)
                .unwrap_or(self.target_field);
        }
        self.rule = 0;
        self.step = Step::Target;
    }

    fn apply_mapping(&mut self) -> Result<()> {
        let target = self
            .target
            .as_ref()
            .context("Destination is still loading")?;
        let key = target
            .fields
            .get(self.target_field)
            .context("Choose a destination field")?
            .data_key
            .clone();
        let mut rules = self.rules();
        if let Some(rule) = CarryRuleKind::ALL.get(self.rule).copied() {
            anyhow::ensure!(
                target.is_carry_writable(self.target_field),
                "This destination is locked or computed"
            );
            anyhow::ensure!(
                rule.fits(&target.fields[self.target_field].field_type),
                "The {} rule does not fit {key}",
                rule.as_str()
            );
            let source = if rule.needs_source() {
                self.selected_source.clone().context("Select a source field first")?
            } else {
                String::new()
            };
            rules.insert(key, rule.rule(source));
        } else {
            rules.remove(&key);
        }
        let destination = self.destination().kind.clone();
        let before = self.working.clone();
        set_carry_fields(&mut self.working, destination, rules);
        if let Err(error) = self.rebuild() {
            self.working = before;
            let _ = self.rebuild();
            return Err(error);
        }
        self.message = "Unsaved changes".to_string();
        self.step = Step::Target;
        Ok(())
    }

    fn change_destination(&mut self, delta: isize) {
        self.destination = (self.destination as isize + delta)
            .rem_euclid(self.destinations.len() as isize) as usize;
        self.target = None;
        self.target_editor = None;
        self.selected_source = None;
        self.needs_load = true;
    }

    fn edit_rule(&mut self) {
        self.popup_return = self.step;
        if let Some(key) = self
            .target
            .as_ref()
            .and_then(|target| target.fields.get(self.target_field))
            .map(|field| &field.data_key)
        {
            if let Some(mapping) = self.rules().get(key) {
                if self.selected_source.is_none() {
                    self.selected_source = mapping.source().map(str::to_string);
                }
                self.rule = CarryRuleKind::ALL
                    .iter()
                    .position(|rule| *rule == mapping.kind())
                    .unwrap_or(0);
            }
        }
        self.step = Step::Rule;
    }

    async fn save(
        &mut self,
        state: &mut AppState,
        grpc: &mut GrpcClient,
        open: bool,
    ) -> Result<Option<String>> {
        anyhow::ensure!(
            !self.needs_load && self.target.is_some(),
            "Load a destination before saving"
        );
        self.rebuild()?;
        let (carry_rules, table_revision) = state.save_carry_rules(
            grpc,
            &self.source_path,
            self.scope,
            self.source.table_revision,
            &self.working,
        ).await?;
        self.source.table_revision = Some(table_revision);
        self.source.carry_rules = carry_rules;
        if !open {
            state.interaction.command_message = "Carry rules saved.".to_string();
            return Ok(None);
        }
        let path = self.destination().path.clone();
        if state.form_state_for_path_ref(&path).is_none() {
            state.replace_form_editor(
                &path,
                self.target.clone().context("Destination not loaded")?,
            );
            if let Some(editor) = state.editor_for_path(&path) {
                crate::pages::forms::apply_computed_field_registration(editor);
            }
        }
        state.cache_form_draft_for_path(&self.source_path);
        let rules = carry_fields(self.source.carry_rules.effective(), &self.destination().kind)
            .cloned()
            .unwrap_or_default();
        let sources = source_values(&self.source, &rules).map_err(anyhow::Error::msg)?;
        state.pending_form_picker_selection = Some(PendingFormPickerSelection {
            path: path.clone(),
            target: PendingFormTarget::CarryNewEntry {
                filter: self.filter(),
                rules,
                sources,
            },
        });
        if let Err(error) =
            crate::pages::forms::picker::apply_pending_selection(state, grpc, &path).await
        {
            state.pending_form_picker_selection = None;
            state.apply_form_draft_for_current_row(&self.source_path);
            state.apply_form_draft_for_current_row(&path);
            anyhow::bail!("Rules were saved, but the entry could not be opened: {error:#}");
        }
        state.interaction.command_message =
            "Rules saved. Review the new entry and save it normally; an existing draft is resumed."
                .to_string();
        Ok(Some(path))
    }
}

pub fn source_values(
    source: &FormState,
    rules: &BTreeMap<String, CarryRule>,
) -> Result<HashMap<String, String>, String> {
    let mut values = HashMap::new();
    for key in rules.values().filter_map(CarryRule::source) {
        let value = if let Some(index) = source.fields.iter().position(|field| field.data_key == key) {
            if source.is_child_reference(index) || source.is_reference_display(index) {
                return Err(format!("Carry source must be a data field: {key}"));
            }
            source.canonical_server_value(index, &source.values[index])?
        } else {
            source.stored_row_data.get(key).cloned()
                .ok_or_else(|| format!("Carry source field not found: {key}"))?
        };
        values.insert(key.to_string(), value);
    }
    Ok(values)
}

pub fn child_filter(foreign_key: &str, parent_id: i64) -> FormFilter {
    use common::proto::kompress::search::{
        ColumnConstraint, MatchMode, SearchOrder, SearchOrderDirection,
    };
    FormFilter {
        linked: Vec::new(),
        children: Vec::new(),
        child_reference_profile: None,
        free_query: String::new(),
        constraints: vec![ColumnConstraint {
            column: foreign_key.to_string(),
            query: parent_id.to_string(),
            mode: MatchMode::Exact as i32,
        }],
        order: Some(SearchOrder {
            column: "position".to_string(),
            direction: SearchOrderDirection::Asc as i32,
        }),
        locked_values: HashMap::from([(foreign_key.to_string(), parent_id.to_string())]),
    }
}

pub fn is_carry(picker: &PickerData) -> bool {
    matches!(picker.mode_ref(), Some(ClientPickerMode::Carry(_)))
}

fn selection(picker: &PickerData) -> Option<CarryMenuItem> {
    let Some(ClientPickerMode::Carry(items)) = picker.mode_ref() else {
        return None;
    };
    items.get(picker.rows.selected_source_index()?).copied()
}

impl CarryPicker {
    pub fn accepts_query(&self) -> bool {
        self.searching || matches!(self.step, Step::Rule | Step::Destination)
    }

    fn remember_field(&mut self, menu: &PickerData) {
        if let Some(CarryMenuItem::Field(index)) = selection(menu) {
            if self.step == Step::Source {
                self.source_field = index;
            } else if self.step == Step::Target {
                self.target_field = index;
            }
        }
    }

    fn menu(&self) -> PickerData {
        let mut entries = Vec::new();
        let rules = self.rules();
        let title = match self.step {
            Step::Source | Step::Target => {
                let form = if self.step == Step::Source {
                    Some(&self.source)
                } else {
                    self.target.as_ref()
                };
                if let Some(form) = form {
                    for (index, field) in form.fields.iter().enumerate() {
                        if self.step == Step::Source
                            && (form.is_child_reference(index) || form.is_reference_display(index))
                        {
                            continue;
                        }
                        if self.step == Step::Target
                            && !form.is_carry_writable(index)
                            && !rules.contains_key(&field.data_key)
                        {
                            continue;
                        }
                        entries.push((field.display_name.clone(), CarryMenuItem::Field(index)));
                    }
                }
                if self.step == Step::Source {
                    "Source"
                } else {
                    "Destination"
                }
            }
            Step::Destination => {
                entries.extend(
                    self.destinations
                        .iter()
                        .enumerate()
                        .map(|(index, item)| (item.label.clone(), CarryMenuItem::Destination(index))),
                );
                entries.push(("Back".to_string(), CarryMenuItem::Back));
                "Destination table"
            }
            Step::Rule => {
                let field_type = self
                    .target
                    .as_ref()
                    .and_then(|target| target.fields.get(self.target_field))
                    .map(|field| &field.field_type);
                entries.extend(
                    CarryRuleKind::ALL.into_iter()
                        .filter(|rule| field_type.is_none_or(|field_type| rule.fits(field_type)))
                        .map(|rule| (rule_label(rule).to_string(), CarryMenuItem::Rule(rule))),
                );
                entries.push(("Remove rule".to_string(), CarryMenuItem::RemoveRule));
                entries.push(("Back".to_string(), CarryMenuItem::Back));
                "Rule"
            }
        };
        if self.toolbar {
            entries = [
                ("Switch side", CarryToolbarAction::SwitchSide),
                ("Rule", CarryToolbarAction::Rule),
                ("Save rules", CarryToolbarAction::Save),
                ("Cancel", CarryToolbarAction::Cancel),
            ]
            .into_iter()
            .map(|(label, action)| (label.to_string(), CarryMenuItem::Toolbar(action)))
            .collect();
        }
        let selected = match self.step {
            Step::Source => CarryMenuItem::Field(self.source_field),
            Step::Target => CarryMenuItem::Field(self.target_field),
            Step::Destination => CarryMenuItem::Destination(self.destination),
            Step::Rule => CarryRuleKind::ALL
                .get(self.rule)
                .map_or(CarryMenuItem::RemoveRule, |rule| CarryMenuItem::Rule(*rule)),
        };
        let selected = entries.iter().position(|(_, item)| *item == selected);
        let (labels, items): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
        let entries = labels
            .into_iter()
            .map(|label| PickerEntry::new(label, Vec::new()))
            .collect();
        let mut picker = PickerData::with_entries(entries).single_pane();
        picker.title = Some(if self.step == Step::Rule {
            format!(
                "Rule · {}",
                self.target
                    .as_ref()
                    .and_then(|target| target.fields.get(self.target_field))
                    .map(|field| field.display_name.as_str())
                    .unwrap_or("—")
            )
        } else {
            title.to_string()
        });
        picker.query_placeholder = "Search".to_string();
        picker.set_mode(ClientPickerMode::Carry(items));
        picker.set_selected_source_index(if self.toolbar {
            Some(self.action_index)
        } else {
            selected.or(Some(0))
        });
        picker
    }

    fn select(&mut self, item: CarryMenuItem) -> Result<bool> {
        self.toolbar = false;
        self.searching = false;
        match item {
            CarryMenuItem::Field(index) if self.step == Step::Source => {
                self.source_field = index;
                self.select_source();
            }
            CarryMenuItem::Field(index) => {
                self.target_field = index;
                self.apply_mapping()?;
                self.step = Step::Source;
            }
            CarryMenuItem::Toolbar(CarryToolbarAction::SwitchSide) => {
                self.step = if self.step == Step::Source {
                    Step::Target
                } else {
                    Step::Source
                }
            }
            CarryMenuItem::ChooseDestination => {
                self.popup_return = self.step;
                self.step = Step::Destination;
            }
            CarryMenuItem::Toolbar(CarryToolbarAction::Rule) => self.edit_rule(),
            CarryMenuItem::Destination(index) => {
                self.change_destination(index as isize - self.destination as isize);
                self.step = Step::Source;
            }
            CarryMenuItem::Rule(rule) => {
                self.rule = CarryRuleKind::ALL
                    .iter()
                    .position(|kind| *kind == rule)
                    .unwrap_or(REMOVE_RULE);
                self.apply_mapping()?;
            }
            CarryMenuItem::RemoveRule => {
                self.rule = REMOVE_RULE;
                self.apply_mapping()?;
            }
            CarryMenuItem::Back => self.step = self.popup_return,
            CarryMenuItem::Toolbar(CarryToolbarAction::Save) => self.save_requested = Some(false),
            CarryMenuItem::Toolbar(CarryToolbarAction::Cancel) => return Ok(false),
        }
        Ok(true)
    }
}

pub fn route_intent(
    state: &mut AppState,
    focus: &mut ClientFocusManager,
    intent: tui_pages::InteractionIntent,
) -> bool {
    use tui_pages::InteractionIntent as I;
    let Some(carry) = state.carry_picker.as_mut() else {
        return false;
    };
    if carry.accepts_query() {
        if intent != I::Exit {
            return false;
        }
        focus.with_picker(|menu| carry.remember_field(menu));
        carry.searching = false;
        if matches!(carry.step, Step::Rule | Step::Destination) {
            carry.step = carry.popup_return;
        }
        carry.toolbar = false;
        focus.with_picker_mut(|menu| *menu = carry.menu());
        return true;
    }
    focus.with_picker(|menu| carry.remember_field(menu));
    match intent {
        I::Move(movement) => {
            if carry.toolbar {
                carry.toolbar = false;
                focus.with_picker_mut(|menu| *menu = carry.menu());
            }
            focus.with_picker_mut(|menu| {
                menu.handle_interaction_intent(I::Move(movement));
                carry.remember_field(menu);
            });
        }
        I::Select => activate(state, focus),
        I::Exit if carry.toolbar => {
            carry.toolbar = false;
            focus.with_picker_mut(|menu| *menu = carry.menu());
        }
        I::Exit => request_close(state, focus),
    }
    true
}

pub fn route_side(state: &mut AppState, focus: &mut ClientFocusManager, side: CarrySide) -> bool {
    let Some(carry) = state.carry_picker.as_mut() else {
        return false;
    };
    if carry.accepts_query() {
        return false;
    }
    focus.with_picker(|menu| carry.remember_field(menu));
    carry.toolbar = false;
    carry.step = match side {
        CarrySide::Source => Step::Source,
        CarrySide::Target => Step::Target,
    };
    focus.with_picker_mut(|menu| *menu = carry.menu());
    true
}

pub fn route_command(
    state: &mut AppState,
    focus: &mut ClientFocusManager,
    command: &crate::interaction::action::KeybindActionCommand,
) -> bool {
    use crate::interaction::action::KeybindActionCommand as C;
    let can_edit_defaults = state.can_edit_carry_defaults();
    let Some(carry) = state.carry_picker.as_mut() else {
        return false;
    };
    if carry.accepts_query() {
        return false;
    }
    focus.with_picker(|menu| carry.remember_field(menu));
    match command {
        C::CarryNextAction | C::CarryPreviousAction => {
            if !carry.toolbar {
                if *command == C::CarryPreviousAction {
                    return true;
                }
                carry.toolbar = true;
                carry.action_index = 0;
                focus.with_picker_mut(|menu| *menu = carry.menu());
            } else if *command == C::CarryPreviousAction && carry.action_index == 0 {
                carry.toolbar = false;
                focus.with_picker_mut(|menu| *menu = carry.menu());
            } else {
                focus.with_picker_mut(|menu| {
                    menu.handle_interaction_intent(tui_pages::InteractionIntent::Move(
                        if *command == C::CarryNextAction {
                            tui_pages::InteractionMovement::Next
                        } else {
                            tui_pages::InteractionMovement::Previous
                        },
                    ));
                    carry.action_index = menu.rows.selected_source_index().unwrap_or(0);
                });
            }
            return true;
        }
        C::CarryRule if carry.step == Step::Target => {
            carry.toolbar = false;
            carry.edit_rule();
        }
        C::CarryDeleteRule if carry.step == Step::Target && !carry.toolbar => {
            let rule = carry.rule;
            carry.rule = REMOVE_RULE;
            if let Err(error) = carry.apply_mapping() {
                carry.message = error.to_string();
            }
            carry.rule = rule;
        }
        C::CarrySearch => {
            carry.toolbar = false;
            carry.searching = true;
        }
        C::CarrySwitchScope if can_edit_defaults => {
            if let Err(error) = carry.switch_scope() {
                carry.message = error.to_string();
            }
            state.carry_scope = carry.scope;
        }
        _ => return true,
    }
    focus.with_picker_mut(|menu| *menu = carry.menu());
    true
}

pub fn request_close(state: &mut AppState, focus: &mut ClientFocusManager) {
    let Some(carry) = state.carry_picker.as_mut() else {
        return;
    };
    if carry.has_unsaved_changes() {
        carry.confirming_exit = true;
        focus.apply_client_focus_intent(crate::focus_manager::show_dialog(
            crate::dialog::state::DialogData::new(
                "Discard carry changes?",
                "Your carry rules have unsaved changes.",
                ["Keep editing", "Discard"],
                crate::ui::handlers::context::DialogPurpose::DiscardCarryRules,
            ),
        ));
    } else {
        state.carry_picker = None;
        focus.apply_client_focus_intent(FocusIntent::ClearOverlay);
    }
}

pub fn activate(state: &mut AppState, focus: &mut ClientFocusManager) {
    let Some(item) = focus.with_picker(selection).flatten() else {
        return;
    };
    let Some(picker) = state.carry_picker.as_mut() else {
        return;
    };
    match picker.select(item) {
        Ok(false) => {
            request_close(state, focus);
            return;
        }
        Err(error) => picker.message = format!("{error:#}"),
        Ok(true) => {}
    }
    focus.with_picker_mut(|data| *data = picker.menu());
}

pub async fn prepare(
    state: &mut AppState,
    grpc: &mut GrpcClient,
    focus: &mut ClientFocusManager,
) -> (bool, Option<String>) {
    let Some(mut picker) = state.carry_picker.take() else {
        return (false, None);
    };
    if picker.confirming_exit {
        if focus.get_dialog_purpose()
            == Some(crate::ui::handlers::context::DialogPurpose::DiscardCarryRules)
        {
            state.carry_picker = Some(picker);
            return (false, None);
        }
        picker.confirming_exit = false;
        focus.apply_client_focus_intent(show_picker(picker.menu()));
        state.carry_picker = Some(picker);
        return (true, None);
    }
    if picker.opened && !focus.with_picker(is_carry).unwrap_or(false) {
        return (true, None);
    }
    let refresh = picker.needs_load || !picker.opened;
    let changed = refresh || picker.save_requested.is_some();
    if picker.needs_load {
        if let Err(error) = picker.load(state, grpc).await {
            picker.message = format!("{error:#}");
        }
    }
    if let Some(open) = picker.save_requested.take() {
        match picker.save(state, grpc, open).await {
            Ok(path) => {
                focus.apply_client_focus_intent(FocusIntent::ClearOverlay);
                return (true, path);
            }
            Err(error) => picker.message = format!("Could not save/open: {error:#}"),
        }
    }
    if !picker.opened {
        focus.apply_client_focus_intent(show_picker(picker.menu()));
        picker.opened = true;
    } else if refresh {
        focus.with_picker_mut(|data| *data = picker.menu());
    }
    state.carry_picker = Some(picker);
    (changed, None)
}

pub fn render_behind_confirmation(f: &mut Frame, theme: &Theme, picker: &mut CarryPicker) {
    if picker.confirming_exit {
        let mut menu = picker.menu();
        render(f, theme, picker, &mut menu);
    }
}

pub fn render(f: &mut Frame, theme: &Theme, picker: &mut CarryPicker, menu: &mut PickerData) {
    if let Some(CarryMenuItem::Field(index)) = selection(menu) {
        if picker.step == Step::Source {
            picker.source_field = index;
        } else if picker.step == Step::Target {
            picker.target_field = index;
        }
    }
    let area = f.area().inner(ratatui::layout::Margin {
        horizontal: 1,
        vertical: 1,
    });
    f.render_widget(Clear, area);
    let block = Block::default()
        .title(match picker.scope {
            CarryScope::Mine => " Carry · My rules ",
            CarryScope::Everyone => " Carry · Everyone ",
        })
        .borders(Borders::ALL)
        .style(theme.app_bg);
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width < 50 || inner.height < 10 {
        f.render_widget(
            Paragraph::new("Enlarge the terminal to view both forms.").style(theme.text),
            inner,
        );
        return;
    }
    let choosing = matches!(picker.step, Step::Rule | Step::Destination);
    let selected = selection(menu);
    let field_focused = matches!(selected, Some(CarryMenuItem::Field(_)))
        && !choosing
        && !picker.confirming_exit;
    let searching = picker.searching && !choosing;
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(u16::from(searching)),
            Constraint::Length(if inner.width < 95 { 2 } else { 1 }),
        ])
        .split(inner);
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(48),
            Constraint::Length(4),
            Constraint::Min(1),
        ])
        .split(rows[0]);
    let arrow = Rect::new(
        panes[1].x,
        panes[1].y + panes[1].height / 2,
        panes[1].width,
        1,
    );
    f.render_widget(Paragraph::new(" → ").style(theme.text), arrow);
    let left = Block::default()
        .title(" Source ")
        .borders(Borders::ALL)
        .style(theme.text)
        .border_style(if field_focused && picker.step == Step::Source {
            theme.text.add_modifier(Modifier::BOLD)
        } else {
            theme.muted
        });
    let left_area = left.inner(panes[0]);
    f.render_widget(left, panes[0]);
    for (index, field) in picker.source.fields.iter().enumerate() {
        picker.source_editor.data_provider_mut().fields[index].display_name =
            if picker.selected_source.as_deref() == Some(field.data_key.as_str()) {
                format!("{} •", field.display_name)
            } else {
                field.display_name.clone()
            };
    }
    let _ = picker
        .source_editor
        .transition_to_field(picker.source_field);
    super::ui::render_form_page(
        f,
        left_area,
        &picker.source_editor,
        &picker.source.table_name,
        theme,
        picker.source.total_count,
        picker.source.current_position,
        field_focused && picker.step == Step::Source,
    );
    let title = if matches!(picker.destination().kind, CarryDestination::Child { .. }) {
        " New child "
    } else {
        " New entry "
    };
    let right = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .style(theme.text)
        .border_style(if field_focused && picker.step == Step::Target {
            theme.text.add_modifier(Modifier::BOLD)
        } else {
            theme.muted
        });
    let right_area = right.inner(panes[2]);
    f.render_widget(right, panes[2]);
    let rules = picker.rules();
    if let (Some(editor), Some(target)) = (&mut picker.target_editor, &picker.target) {
        for (index, field) in target.fields.iter().enumerate() {
            let annotation = if target.is_filter_locked_field(index) {
                Some("Locked".to_string())
            } else {
                rules
                    .get(&field.data_key)
                    .map(|mapping| match mapping.source() {
                        Some(source) => format!("← {source} · {}", rule_annotation(mapping.kind())),
                        None => rule_annotation(mapping.kind()).to_string(),
                    })
            };
            editor.data_provider_mut().fields[index].display_name = annotation.map_or_else(
                || field.display_name.clone(),
                |annotation| format!("{} [{annotation}]", field.display_name),
            );
        }
        let _ = editor.transition_to_field(picker.target_field);
        super::ui::render_form_page(
            f,
            right_area,
            editor,
            &editor.data_provider().table_name,
            theme,
            editor.data_provider().total_count,
            editor.data_provider().current_position,
            field_focused && picker.step == Step::Target,
        );
    }
    let target_key = picker
        .target
        .as_ref()
        .and_then(|form| form.fields.get(picker.target_field))
        .map(|field| field.data_key.as_str())
        .unwrap_or("—");
    let configured = picker
        .rules()
        .get(target_key)
        .map(|mapping| {
            format!(
                "{} → {target_key} ({})",
                mapping.source().unwrap_or("—"),
                rule_annotation(mapping.kind())
            )
        })
        .unwrap_or_default();
    let status = if picker.message.is_empty() {
        configured
    } else if configured.is_empty() {
        picker.message.clone()
    } else {
        format!("{configured} · {}", picker.message)
    };
    f.render_widget(Paragraph::new(status).style(theme.text), rows[1]);
    if searching {
        let search = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(6),
                Constraint::Min(1),
                Constraint::Length(12),
            ])
            .split(rows[2]);
        f.render_widget(Paragraph::new("Find: ").style(theme.muted), search[0]);
        f.render_stateful_widget(
            TextInput::default().wrap(true).style(theme.text),
            search[1],
            menu.input_mut(),
        );
        f.set_cursor_position(menu.input_ref().wrapped_cursor(search[1], None));
        if menu.filtered_len() == 0 {
            f.render_widget(Paragraph::new("No matches").style(theme.muted), search[2]);
        }
    }
    let actions = [
        (CarryToolbarAction::SwitchSide, "Switch side"),
        (CarryToolbarAction::Rule, "Rule ▾"),
        (CarryToolbarAction::Save, "Save rules"),
        (CarryToolbarAction::Cancel, "Cancel"),
    ];
    let spans = actions
        .into_iter()
        .map(|(action, label)| {
            let active = !choosing
                && !picker.confirming_exit
                && selected == Some(CarryMenuItem::Toolbar(action));
            Span::styled(
                format!("[{label}]  "),
                if active {
                    theme.text.add_modifier(Modifier::REVERSED)
                } else {
                    theme.text
                },
            )
        })
        .collect::<Vec<_>>();
    f.render_widget(
        Paragraph::new(Line::from(spans)).wrap(Wrap { trim: false }),
        rows[3],
    );
    if choosing {
        crate::picker::render_picker(
            f,
            crate::picker::centered_picker_area(inner),
            theme,
            menu,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::forms::{ChildReferenceField, FieldDefinition};
    use crate::state::pages::auth::UserRole;
    use common::carry::MyCarryRules;

    fn form() -> FormState {
        let fields = ["number", "description", "customer_id", "items"]
            .into_iter()
            .map(|key| FieldDefinition {
                original_display_name: key.to_string(),
                display_name: key.to_string(),
                data_key: key.to_string(),
                field_type: common::field_type::FieldType::Text,
                is_link: key == "customer_id",
                is_computed: key == "items",
                link_target_table: (key == "customer_id").then(|| "customers".to_string()),
            })
            .collect();
        let mut form = FormState::new("sales".to_string(), "orders".to_string(), fields);
        form.id = 42;
        form.values[0] = "INV-009".to_string();
        form.values[1] = "Delivery".to_string();
        form.values[2] = "7".to_string();
        form.set_child_references(vec![ChildReferenceField {
            field_index: 3,
            child_table: "items".to_string(),
            foreign_key: "orders_id".to_string(),
        }]);
        form.sync_baseline();
        form
    }

    fn app(form: FormState, field: usize) -> AppState {
        use tokio::sync::mpsc::channel;
        let mut state = AppState::new(
            channel(1).0,
            channel(1).0,
            channel(1).0,
            channel(1).0,
            channel(1).0,
            channel(1).0,
            channel(1).0,
            channel(1).0,
        )
        .unwrap();
        state.replace_form_editor("sales/orders", form);
        state
            .editor_for_path("sales/orders")
            .unwrap()
            .transition_to_field(field)
            .unwrap();
        state
    }

    fn picker() -> CarryPicker {
        let state = app(form(), 0);
        let mut picker = CarryPicker::open(&state, "sales/orders").unwrap();
        picker.target = Some(picker.source.clone());
        picker.needs_load = false;
        picker.rebuild().unwrap();
        picker
    }

    #[test]
    fn cursor_selects_same_table_fk_or_child_destination() {
        for (field, expected) in [
            (0, CarryDestination::This),
            (2, CarryDestination::Parent { link_column: "customer_id".into() }),
            (3, CarryDestination::Child { table: "items".into(), link_column: "orders_id".into() }),
        ] {
            let state = app(form(), field);
            let picker = CarryPicker::open(&state, "sales/orders").unwrap();
            assert_eq!(picker.destination().kind, expected);
            if field == 3 {
                assert_eq!(picker.filter().unwrap().locked_values["orders_id"], "42");
            } else if field == 2 {
                assert!(picker.filter().is_none());
            }
        }
    }

    #[test]
    fn selecting_source_then_target_maps_different_fields_without_editing_source() {
        let mut picker = picker();
        picker.select_source();
        assert_eq!(picker.step, Step::Target);
        picker.select(CarryMenuItem::Field(1)).unwrap();
        assert_eq!(picker.target.as_ref().unwrap().values[1], "INV-009");
        assert_eq!(picker.source.values[1], "Delivery");
        assert_eq!(picker.step, Step::Source);
        assert_eq!(
            picker.rules()["description"].source(),
            Some("number")
        );
    }

    #[test]
    fn increment_is_stable_and_removing_rule_restores_empty_destination() {
        let mut picker = picker();
        picker.select_source();
        picker.rule = 1;
        picker.apply_mapping().unwrap();
        picker.rebuild().unwrap();
        assert_eq!(picker.target.as_ref().unwrap().values[0], "INV-010");
        picker.rule = REMOVE_RULE;
        picker.apply_mapping().unwrap();
        assert!(picker.working.is_empty());
        assert_eq!(picker.target.as_ref().unwrap().values[0], "");
    }

    #[test]
    fn sticky_and_clear_need_no_source_and_locked_fields_reject_mapping() {
        let mut picker = picker();
        picker
            .target
            .as_mut()
            .unwrap()
            .sticky_values
            .insert("description".to_string(), "Last typed".to_string());
        picker.target_field = 1;
        picker.rule = 2;
        picker.apply_mapping().unwrap();
        assert_eq!(picker.target.as_ref().unwrap().values[1], "Last typed");
        picker.rule = 4;
        picker.apply_mapping().unwrap();
        assert_eq!(picker.target.as_ref().unwrap().values[1], "");
        picker.target.as_mut().unwrap().active_filter = Some(child_filter("description", 42));
        assert!(picker.apply_mapping().is_err());
    }

    #[test]
    fn existing_rules_open_for_editing_and_cancel_leaves_live_rules_alone() {
        let mut form = form();
        let fields = BTreeMap::from([(
            "number".to_string(),
            CarryRule::Increment { source: "number".into() },
        )]);
        set_carry_fields(&mut form.carry_rules.defaults, CarryDestination::This, fields.clone());
        let state = app(form, 0);
        let mut picker = CarryPicker::open(&state, "sales/orders").unwrap();
        picker.target = Some(picker.source.clone());
        picker.rebuild().unwrap();
        picker.edit_rule();
        assert_eq!(picker.rule, 1);
        assert_eq!(picker.selected_source.as_deref(), Some("number"));
        picker.rule = REMOVE_RULE;
        picker.apply_mapping().unwrap();
        drop(picker);
        assert_eq!(
            carry_fields(
                state.form_state_for_path_ref("sales/orders").unwrap().carry_rules.effective(),
                &CarryDestination::This,
            ),
            Some(&fields)
        );
    }

    #[test]
    fn same_table_mappings_are_used_by_normal_new_row_initialization() {
        let mut source = form();
        set_carry_fields(&mut source.carry_rules.defaults, CarryDestination::This, BTreeMap::from([(
            "description".to_string(),
            CarryRule::Increment { source: "number".into() },
        )]));
        source.begin_new_row();
        assert_eq!(source.values[1], "INV-010");
        source.begin_new_row();
        assert_eq!(source.values[1], "INV-010");
        source.carry_rules.mine = Some(MyCarryRules {
            transfers: Vec::new(),
            seen_defaults: source.carry_rules.defaults.clone(),
        });
        source.begin_new_row();
        assert_eq!(source.values[1], "");
        source.carry_rules.mine = None;
        source.begin_new_row();
        assert_eq!(source.values[1], "INV-010");
    }

    #[test]
    fn only_superadmin_can_switch_from_my_rules_to_everyone() {
        use crate::interaction::action::KeybindActionCommand as C;
        let mut form = form();
        set_carry_fields(&mut form.carry_rules.defaults, CarryDestination::This, BTreeMap::from([(
            "number".to_string(), CarryRule::Clear,
        )]));
        form.carry_rules.mine = Some(MyCarryRules {
            transfers: Vec::new(),
            seen_defaults: form.carry_rules.defaults.clone(),
        });
        let mut state = app(form, 0);
        state.auth_state.role = Some(UserRole::Admin);
        state.carry_picker = Some(CarryPicker::open(&state, "sales/orders").unwrap());
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));

        route_command(&mut state, &mut focus, &C::CarrySwitchScope);
        assert_eq!(state.carry_edit_scope(), CarryScope::Mine);
        assert!(state.carry_picker.as_ref().unwrap().rules().is_empty());

        state.auth_state.role = Some(UserRole::Superadmin);
        route_command(&mut state, &mut focus, &C::CarrySwitchScope);
        assert_eq!(state.carry_edit_scope(), CarryScope::Everyone);
        assert_eq!(state.carry_picker.as_ref().unwrap().rules()["number"], CarryRule::Clear);
        assert!(state.form_state_for_path_ref("sales/orders").unwrap().carry_rules.effective().is_empty());
        assert_eq!(CarryPicker::open(&state, "sales/orders").unwrap().scope, CarryScope::Everyone);

        route_command(&mut state, &mut focus, &C::CarrySwitchScope);
        assert_eq!(state.carry_edit_scope(), CarryScope::Mine);
        assert!(state.carry_picker.as_ref().unwrap().rules().is_empty());
    }

    #[test]
    fn delete_rule_only_removes_the_selected_destination_mapping() {
        use crate::interaction::action::KeybindActionCommand as C;
        let mut carry = picker();
        carry.select_source();
        carry.apply_mapping().unwrap();
        carry.target_field = 1;
        carry.apply_mapping().unwrap();
        let mut state = app(form(), 0);
        state.carry_picker = Some(carry);
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));

        assert_eq!(focus.with_picker(selection), Some(Some(CarryMenuItem::Field(1))));
        route_side(&mut state, &mut focus, CarrySide::Source);
        route_command(&mut state, &mut focus, &C::CarryDeleteRule);
        assert_eq!(state.carry_picker.as_ref().unwrap().rules().len(), 2);
        route_side(&mut state, &mut focus, CarrySide::Target);
        route_command(&mut state, &mut focus, &C::CarryDeleteRule);

        let carry = state.carry_picker.as_ref().unwrap();
        assert!(carry.rules().contains_key("number"));
        assert!(!carry.rules().contains_key("description"));
        assert_eq!(carry.target.as_ref().unwrap().values[1], "");
        assert_eq!(carry.step, Step::Target);
        assert_eq!(carry.rule, 0);
        assert_eq!(carry.message, "Unsaved changes");
    }

    #[test]
    fn library_picker_navigation_and_search_activate_carry_fields() {
        use tui_pages::{InteractionIntent, InteractionMovement, PickerEffect};
        let mut state = app(form(), 0);
        state.carry_picker = Some(picker());
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));
        let response = focus
            .with_picker_mut(|menu| {
                menu.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next))
            })
            .unwrap();
        assert!(response.effects.contains(&PickerEffect::SelectionChanged));
        assert_eq!(focus.with_picker(selection), Some(Some(CarryMenuItem::Field(1))));
        activate(&mut state, &mut focus);
        assert_eq!(
            state
                .carry_picker
                .as_ref()
                .unwrap()
                .selected_source
                .as_deref(),
            Some("description")
        );
        assert_eq!(state.carry_picker.as_ref().unwrap().step, Step::Target);
        focus.with_picker_mut(|menu| {
            menu.input_mut().set_text("number");
            menu.refresh_filter();
        });
        assert_eq!(focus.with_picker(selection), Some(Some(CarryMenuItem::Field(0))));
        activate(&mut state, &mut focus);
        let carry = state.carry_picker.as_ref().unwrap();
        assert_eq!(carry.target.as_ref().unwrap().values[0], "Delivery");
        assert_eq!(carry.source.values[0], "INV-009");
        assert_eq!(carry.step, Step::Source);
        assert_eq!(focus.with_picker(selection), Some(Some(CarryMenuItem::Field(1))));
    }

    #[test]
    fn destination_and_rule_options_use_library_picker_selection() {
        let mut picker = picker();
        picker.select(CarryMenuItem::ChooseDestination).unwrap();
        let mut menu = picker.menu();
        menu.input_mut().set_text("New child");
        menu.refresh_filter();
        picker.select(selection(&menu).unwrap()).unwrap();
        assert_eq!(
            picker.destination().kind,
            CarryDestination::Child { table: "items".into(), link_column: "orders_id".into() }
        );
        assert_eq!(picker.filter().unwrap().locked_values["orders_id"], "42");
        assert!(picker.needs_load);
        assert!(picker.target_editor.is_none());

        let mut picker = self::picker();
        picker.select_source();
        picker.select(CarryMenuItem::Toolbar(CarryToolbarAction::Rule)).unwrap();
        let mut menu = picker.menu();
        menu.input_mut().set_text("Increment");
        menu.refresh_filter();
        picker.select(selection(&menu).unwrap()).unwrap();
        assert_eq!(picker.target.as_ref().unwrap().values[0], "INV-010");
    }

    #[test]
    fn closing_changed_rules_requires_explicit_discard() {
        let mut state = app(form(), 0);
        let mut carry = picker();
        carry.select_source();
        carry.apply_mapping().unwrap();
        state.carry_picker = Some(carry);
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));
        request_close(&mut state, &mut focus);
        assert!(state.carry_picker.as_ref().unwrap().confirming_exit);
        assert_eq!(
            focus.get_dialog_purpose(),
            Some(crate::ui::handlers::context::DialogPurpose::DiscardCarryRules)
        );
        assert_eq!(focus.get_dialog_index(), Some(0));
        assert_eq!(
            focus.get_dialog_data().unwrap().buttons,
            vec!["Keep editing", "Discard"]
        );
        assert_eq!(
            state.carry_picker.as_ref().unwrap().rules()["number"],
            CarryRule::Copy { source: "number".into() }
        );
        assert!(
            state.form_state_for_path_ref("sales/orders").unwrap().carry_rules.effective().is_empty()
        );
    }

    #[test]
    fn closing_unchanged_rules_does_not_prompt() {
        let mut state = app(form(), 0);
        state.carry_picker = Some(CarryPicker::open(&state, "sales/orders").unwrap());
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));
        request_close(&mut state, &mut focus);
        assert!(state.carry_picker.is_none());
        assert!(!focus.is_dialog_visible());
    }

    #[test]
    fn carry_navigation_keeps_fields_and_actions_separate() {
        use crate::interaction::action::KeybindActionCommand as C;
        use tui_pages::{InteractionIntent as I, InteractionMovement};
        let mut state = app(form(), 0);
        state.carry_picker = Some(picker());
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));
        route_intent(&mut state, &mut focus, I::Move(InteractionMovement::Next));
        assert_eq!(state.carry_picker.as_ref().unwrap().source_field, 1);
        route_command(&mut state, &mut focus, &C::CarryNextAction);
        assert!(state.carry_picker.as_ref().unwrap().toolbar);
        assert_eq!(
            focus.with_picker(selection),
            Some(Some(CarryMenuItem::Toolbar(CarryToolbarAction::SwitchSide)))
        );
        route_command(&mut state, &mut focus, &C::CarryPreviousAction);
        assert!(!state.carry_picker.as_ref().unwrap().toolbar);
        route_command(&mut state, &mut focus, &C::CarryPreviousAction);
        assert!(!state.carry_picker.as_ref().unwrap().toolbar);
        for _ in 0..10 {
            route_command(&mut state, &mut focus, &C::CarryNextAction);
        }
        assert_eq!(
            focus.with_picker(selection),
            Some(Some(CarryMenuItem::Toolbar(CarryToolbarAction::Cancel)))
        );
        for _ in 0..10 {
            route_command(&mut state, &mut focus, &C::CarryPreviousAction);
        }
        assert!(!state.carry_picker.as_ref().unwrap().toolbar);
        assert_eq!(state.carry_picker.as_ref().unwrap().source_field, 1);
        route_intent(&mut state, &mut focus, I::Select);
        assert_eq!(state.carry_picker.as_ref().unwrap().step, Step::Target);
        route_command(&mut state, &mut focus, &C::CarryRule);
        assert!(state.carry_picker.as_ref().unwrap().accepts_query());
        route_intent(&mut state, &mut focus, I::Exit);
        assert!(!state.carry_picker.as_ref().unwrap().accepts_query());
        assert_eq!(state.carry_picker.as_ref().unwrap().step, Step::Target);
        route_intent(&mut state, &mut focus, I::Select);
        assert_eq!(state.carry_picker.as_ref().unwrap().step, Step::Source);
        route_side(&mut state, &mut focus, CarrySide::Source);
        assert_eq!(state.carry_picker.as_ref().unwrap().source_field, 1);
        route_command(&mut state, &mut focus, &C::CarrySearch);
        assert!(state.carry_picker.as_ref().unwrap().searching);
        route_intent(&mut state, &mut focus, I::Exit);
        assert!(!state.carry_picker.as_ref().unwrap().searching);
    }

    #[test]
    fn library_picker_actions_queue_save_and_cancel_without_changing_live_rules() {
        let mut state = app(form(), 0);
        state.carry_picker = Some(picker());
        state.carry_picker.as_mut().unwrap().toolbar = true;
        let mut focus = ClientFocusManager::default();
        focus.apply_client_focus_intent(show_picker(state.carry_picker.as_ref().unwrap().menu()));
        focus.with_picker_mut(|menu| {
            menu.input_mut().set_text("Save rules");
            menu.refresh_filter();
        });
        activate(&mut state, &mut focus);
        assert_eq!(
            state.carry_picker.as_ref().unwrap().save_requested,
            Some(false)
        );
        assert!(
            state.form_state_for_path_ref("sales/orders").unwrap().carry_rules.effective().is_empty()
        );
        route_command(
            &mut state,
            &mut focus,
            &crate::interaction::action::KeybindActionCommand::CarryNextAction,
        );
        focus.with_picker_mut(|menu| {
            menu.input_mut().set_text("Cancel");
            menu.refresh_filter();
        });
        activate(&mut state, &mut focus);
        assert!(state.carry_picker.is_none());
        assert!(!focus.with_picker(is_carry).unwrap_or(false));
    }

    #[test]
    fn field_search_highlights_form_without_duplicate_results() {
        let mut picker = picker();
        picker.searching = true;
        let mut menu = picker.menu();
        menu.input_mut().set_text("description");
        menu.refresh_filter();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
        let theme = crate::config::colors::themes::Theme::from_theme_manager(
            &tui_pages::ThemeManager::default_search_paths(std::path::PathBuf::from(
                "/nonexistent",
            )),
        );
        terminal
            .draw(|frame| render(frame, &theme, &mut picker, &mut menu))
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert_eq!(picker.source_field, 1);
        assert!(text.contains("Find:"));
        assert_eq!(text.matches("description").count(), 2);
        assert!(text.contains("[Save rules]"));
        assert!(!text.contains("[Source]"));
    }

    #[test]
    fn rule_picker_is_temporary_and_annotations_stay_on_destination() {
        let mut picker = picker();
        picker.select_source();
        picker.rule = 1;
        picker.apply_mapping().unwrap();
        let mut menu = picker.menu();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
        let theme = crate::config::colors::themes::Theme::from_theme_manager(
            &tui_pages::ThemeManager::default_search_paths(std::path::PathBuf::from(
                "/nonexistent",
            )),
        );
        terminal
            .draw(|frame| render(frame, &theme, &mut picker, &mut menu))
            .unwrap();
        assert!(
            picker
                .target_editor
                .as_ref()
                .unwrap()
                .data_provider()
                .fields[0]
                .display_name
                .contains("[← number · +1]")
        );
        assert_eq!(picker.source.fields[0].display_name, "number");
        picker.select(CarryMenuItem::Toolbar(CarryToolbarAction::Rule)).unwrap();
        menu = picker.menu();
        terminal
            .draw(|frame| render(frame, &theme, &mut picker, &mut menu))
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(text.contains("Increment (+1)"));
        picker.select(CarryMenuItem::Back).unwrap();
        assert_eq!(picker.step, Step::Target);
    }

    #[test]
    fn picker_renders_both_forms_and_save_controls_in_one_surface() {
        let mut picker = picker();
        let backend = ratatui::backend::TestBackend::new(120, 30);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        let theme = crate::config::colors::themes::Theme::from_theme_manager(
            &tui_pages::ThemeManager::default_search_paths(std::path::PathBuf::from(
                "/nonexistent",
            )),
        );
        let mut menu = picker.menu();
        terminal
            .draw(|frame| render(frame, &theme, &mut picker, &mut menu))
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(text.contains("INV-009"));
        assert!(text.contains("New entry"));
        assert!(text.contains("[Save rules]"));
        assert!(text.contains("[Rule ▾]"));
        assert!(!text.contains("[Destination ▾]"));
        assert!(!text.contains("[Save & open]"));
        assert_eq!(text.matches("number").count(), 2);
        assert_eq!(menu.layout, crate::picker::PickerLayout::SinglePane);
        assert!(
            !menu
                .visible_entries()
                .any(|(_, entry)| entry.label == "Save rules")
        );
    }
}
