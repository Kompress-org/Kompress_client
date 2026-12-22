//! What a form knows about its converted money: which fields take part, what
//! this save would convert, and the proof behind a saved conversion.

use super::FormState;
use common::field_type::{FieldType, RateMode};
use common::proto::kompress::common::Money;
use common::proto::kompress::table_definition::ColumnDefinition;
use common::proto::kompress::table_structure::{CompanionRole, TableColumn};
use common::proto::kompress::exchange_rates::{AcceptedRate, ExchangeRateDateRule, ExchangeRateSelection, ExchangeRateSource, PreviewDirectConversionRequest, PreviewDirectConversionResponse};
use std::collections::HashMap;

const CONVERSIONS: &str = "conversions";
const EVIDENCE: &str = "rate_evidence";

/// A rate and an optional dependent amount, by form field index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormConversion {
    pub amount: Option<usize>,
    pub amount_name: String,
    pub converted: Option<usize>,
    pub proof: Option<usize>,
    pub mode: Option<usize>,
    pub rate_date: Option<usize>,
    pub rate: Option<usize>,
    pub rate_column: String,
    pub accepted_rate: Option<usize>,
    pub inherited: bool,
    pub date: Option<usize>,
    pub date_name: String,
    /// Empty on accounting rows: they convert to the profile's accounting currency.
    pub target: String,
    pub accounting: bool,
    pub fixed_currency: String,
    pub currency_field: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AmountStatus {
    Waiting,
    NothingToConvert(String),
    WillConvert,
}

/// A saved conversion, read from its proof row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProofDetails {
    pub conversion: HashMap<String, String>,
    pub evidence: Option<HashMap<String, String>>,
}

fn field_index(form: &FormState, name: &str) -> Option<usize> {
    form.fields.iter().position(|field| field.data_key == name)
}

fn is_money(column: &TableColumn) -> bool {
    FieldType::parse(&column.field_type).is_ok_and(|kind| kind.is_money())
}

fn currency_field(form: &FormState, column: Option<&TableColumn>) -> Option<usize> {
    column
        .filter(|column| !column.currency_column.is_empty())
        .and_then(|column| field_index(form, &column.currency_column))
}

/// Read the table's schema into the conversions its form shows.
pub fn from_schema(
    form: &FormState,
    columns: &[TableColumn],
    definitions: &[ColumnDefinition],
) -> Result<Vec<FormConversion>, String> {
    let roles = columns.iter().map(|column| {
        CompanionRole::try_from(column.generated_role)
            .map(|role| (column.name.as_str(), role))
            .map_err(|_| format!("Invalid companion role for '{}'", column.name))
    }).collect::<Result<HashMap<_, _>, _>>()?;
    for definition in definitions {
        let Some(rate) = &definition.exchange_rate else { continue };
        if !FieldType::parse(&definition.field_type).is_ok_and(|kind| kind.is_exchange_rate()) {
            return Err(crate::tr!("conversion-group-mismatch"));
        }
        if !rate.owner_rate_column.is_empty() && (!rate.date_column.is_empty()
            || columns.iter().any(|column| column.generated_from == definition.name
                && matches!(roles.get(column.name.as_str()),
                    Some(CompanionRole::RateMode | CompanionRole::RateDate | CompanionRole::Rate))))
        {
            return Err(crate::tr!("conversion-group-mismatch"));
        }
    }
    let mut found = Vec::new();
    for proof in columns.iter().filter(|column| roles.get(column.name.as_str()) == Some(&CompanionRole::Conversion)) {
        let source_name = &proof.generated_from;
        let Some(source) = columns.iter().find(|column| &column.name == source_name) else { continue; };
        let definition = definitions.iter().find(|definition| &definition.name == source_name)
            .and_then(|definition| definition.conversion.as_ref());
        let rate_name = definition.map(|conversion| conversion.rate_column.as_str()).unwrap_or_default();
        let rate = definition.map(|_| {
            definitions.iter().find(|column| column.name == rate_name)
                .and_then(|column| column.exchange_rate.as_ref())
                .ok_or_else(|| crate::tr!("conversion-group-mismatch"))
        }).transpose()?;
        // Accounting and generated pricing proofs have their own controls.
        let rate_source = if rate.is_some() { rate_name } else { source_name.as_str() };
        let companion = |role: CompanionRole| {
            let origin = if role == CompanionRole::Converted { source_name.as_str() } else { rate_source };
            columns.iter()
                .find(|column| column.generated_from == origin && roles.get(column.name.as_str()) == Some(&role))
                .and_then(|column| field_index(form, &column.name))
        };
        let accounting = source.generated_from == "accounting";
        let date_name = rate.map(|rate| rate.date_column.as_str())
            .or_else(|| accounting.then(|| columns.iter().find(|column| {
                column.generated_from == source.generated_from
                    && matches!(FieldType::parse(&column.field_type), Ok(FieldType::Date))
            })).flatten().map(|column| column.name.as_str()))
            .unwrap_or_default();
        let amounts = columns.iter().filter(|column| {
            column.name == *source_name || (accounting && column.generated_from == source.generated_from && is_money(column))
        });
        for amount in amounts {
            found.push(FormConversion {
                amount: field_index(form, &amount.name),
                amount_name: amount.name.clone(),
                converted: companion(CompanionRole::Converted),
                proof: field_index(form, &proof.name),
                mode: companion(CompanionRole::RateMode),
                rate_date: companion(CompanionRole::RateDate),
                rate: companion(CompanionRole::Rate),
                rate_column: rate_name.to_string(),
                accepted_rate: field_index(form, rate_name),
                inherited: rate.is_some_and(|rate| !rate.owner_rate_column.is_empty()),
                date: field_index(form, date_name),
                date_name: date_name.to_string(),
                accounting,
                target: rate.map(|rate| rate.target_currency.clone()).unwrap_or_default(),
                fixed_currency: amount.currency.clone(),
                currency_field: currency_field(form, Some(amount)),
            });
        }
    }
    for column in definitions {
        let Some(rate) = &column.exchange_rate else { continue };
        if found.iter().any(|entry| entry.rate_column == column.name) { continue; }
        let companion = |role: CompanionRole| columns.iter()
            .find(|input| input.generated_from == column.name && roles.get(input.name.as_str()) == Some(&role))
            .and_then(|input| field_index(form, &input.name));
        found.push(FormConversion {
            rate_column: column.name.clone(),
            accepted_rate: field_index(form, &column.name),
            mode: companion(CompanionRole::RateMode),
            rate_date: companion(CompanionRole::RateDate),
            rate: companion(CompanionRole::Rate),
            inherited: !rate.owner_rate_column.is_empty(),
            date: field_index(form, &rate.date_column),
            date_name: rate.date_column.clone(),
            target: rate.target_currency.clone(),
            fixed_currency: rate.source_currency.clone(),
            currency_field: field_index(form, &rate.source_currency_column),
            ..Default::default()
        });
    }
    Ok(found)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingConversion {
    pub label: String,
    pub original: Money,
    pub target_currency: String,
    pub basis_date: String,
}

#[derive(Debug, Clone)]
pub struct ConversionPreview {
    pub request: PreviewDirectConversionRequest,
    pub edit_version: u64,
    pub result: Option<PreviewDirectConversionResponse>,
    pub error: Option<String>,
}

fn money_label(money: &Money) -> String {
    common::iso_money::money_from_proto(money)
        .map(|value| format!("{} {}", common::iso_money::money_text(&value), money.currency))
        .unwrap_or_else(|error| error.to_string())
}

pub(crate) fn rate_label(result: &PreviewDirectConversionResponse) -> Option<String> {
    let foreign = result.foreign_currency.as_deref()?;
    let original = result.original.as_ref()?;
    let converted = result.converted.as_ref()?;
    let base = if original.currency == foreign { &converted.currency } else { &original.currency };
    Some(format!("{} {base} = {} {foreign}", result.accounting_units.as_deref()?, result.foreign_units.as_deref()?))
}

fn accepted_rate_label(rate: &AcceptedRate) -> String {
    format!("{} {} = {} {}", rate.source_units, rate.original_currency, rate.target_units, rate.target_currency)
}

pub(crate) fn display_date(form: &FormState, date: &str) -> String {
    use tui_pages::canvas::{FieldSemantic, JiffFieldType};
    FieldSemantic::display_value(&JiffFieldType::Date.with_date_order(form.jiff_date_order), date)
}

pub(crate) fn state_label(
    state: &common::proto::kompress::tables_data::FieldState,
) -> Result<Option<String>, String> {
    use common::proto::kompress::tables_data::ValueState;
    let label = match ValueState::try_from(state.state).map_err(|error| error.to_string())? {
        ValueState::Ready | ValueState::Empty => return Ok(None),
        ValueState::Waiting => crate::tr!("record-state-waiting"),
        ValueState::Invalid => crate::tr!("record-state-invalid"),
    };
    let mut parts = vec![label];
    if !state.reason.is_empty() { parts.push(state.reason.clone()); }
    if !state.source_table.is_empty() {
        let mut source = state.source_table.clone();
        if state.source_id > 0 { source.push_str(&format!(" #{}", state.source_id)); }
        parts.push(source);
    }
    if !state.source_column.is_empty() { parts.push(state.source_column.clone()); }
    Ok(Some(parts.join(" · ")))
}

pub(crate) fn review_message(
    form: &FormState,
    preview: &common::proto::kompress::tables_data::RecordChangePreview,
) -> anyhow::Result<String> {
    use common::proto::kompress::common::{CellValue, cell_value::Kind};
    use common::proto::kompress::exchange_rates::ConversionEvidence;
    use common::proto::kompress::tables_data::{DuplicateValueChange, RecordValueMode};
    fn cell(value: Option<&CellValue>, mode: RecordValueMode) -> anyhow::Result<String> {
        let text = match value.and_then(|value| value.kind.as_ref()) {
            None | Some(Kind::Empty(_)) => "∅".into(),
            Some(Kind::Money(money)) => money_label(money),
            Some(Kind::Boolean(value)) => value.to_string(),
            Some(Kind::Integer(value)) => value.to_string(),
            Some(Kind::Decimal(value) | Kind::Text(value) | Kind::Temporal(value)) => value.clone(),
            Some(Kind::Link(link)) => match link.version {
                Some(version) => format!("#{} v{version}", link.id),
                None => format!("#{}", link.id),
            },
        };
        Ok(match mode {
            RecordValueMode::Unspecified => text,
            RecordValueMode::Manual => format!("{text} ({})", crate::tr!("forms-stale-manual")),
            RecordValueMode::Calculated | RecordValueMode::Copied => {
                format!("{text} ({})", crate::tr!("forms-stale-automatic"))
            }
        })
    }
    fn describe(change: &DuplicateValueChange) -> anyhow::Result<String> {
        let before = cell(change.before.as_ref(), RecordValueMode::try_from(change.mode_before)?)?;
        let after = cell(change.after.as_ref(), RecordValueMode::try_from(change.mode_after)?)?;
        let mut line = format!("{}  {before} → {after}", change.column);
        if let Some(value) = &change.retained_manual {
            line.push_str(&format!(" · {}", cell(Some(value), RecordValueMode::Manual)?));
        }
        Ok(line)
    }
    let evidence = |proof: Option<&ConversionEvidence>| {
        let Some(proof) = proof else { return crate::tr!("conversion-nothing-used") };
        let mut source = proof.source_id.clone();
        if let Some(id) = proof.official_observation_id {
            source.push_str(&format!(" #{id}"));
        } else if let Some(id) = proof.custom_rate_record_id {
            source = format!("custom_rates #{id}");
            if let Some(version) = proof.custom_rate_version {
                source.push_str(&format!(" v{version}"));
            }
        }
        if let Some(date) = &proof.rate_date {
            source.push_str(&format!(" {}", display_date(form, date)));
        }
        let amount = proof.converted.as_ref().map(money_label).unwrap_or_default();
        format!("{amount} ({source})")
    };
    let quote = |rate: Option<&common::proto::kompress::exchange_rates::AcceptedRate>| {
        let Some(rate) = rate else { return crate::tr!("conversion-nothing-used") };
        let mut source = rate.source_id.clone();
        if let Some(id) = rate.official_observation_id {
            source.push_str(&format!(" #{id}"));
        } else if let Some(id) = rate.custom_rate_record_id {
            source = format!("custom_rates #{id}");
            if let Some(version) = rate.custom_rate_version {
                source.push_str(&format!(" v{version}"));
            }
        }
        let mut label = format!("{} ({source})", accepted_rate_label(rate));
        for (key, date) in [("conversion-info-basis-date", &rate.conversion_basis_date),
            ("conversion-info-rate-date", &rate.rate_date)] {
            if !date.is_empty() {
                label.push_str(&format!(" · {} {}", crate::i18n::lookup(key), display_date(form, date)));
            }
        }
        label
    };
    let mut lines = vec![format!("{} #{}", form.table_name, form.id)];
    for change in &preview.conversions {
        let (column, mut before, mut after) = if change.amount_column.is_empty() {
            (&change.rate_column, quote(change.before_rate.as_ref()), quote(change.after_rate.as_ref()))
        } else {
            (&change.amount_column, evidence(change.before.as_ref()), evidence(change.after.as_ref()))
        };
        if change.before_waiting { before = crate::tr!("rate-waiting"); }
        if change.waiting { after = crate::tr!("rate-waiting"); }
        lines.push(format!("{} #{} · {column}  {before} → {after}", change.table_name, change.id));
    }
    for source in &preview.refreshed_sources {
        if source.before_version != source.after_version {
            lines.push(format!("{} #{}  v{} → v{}", source.column, source.source_id, source.before_version, source.after_version));
        }
    }
    for change in preview.changes.iter().chain(&preview.underlying_copies) {
        lines.push(describe(change)?);
    }
    for ledger in &preview.ledgers {
        lines.push(format!("{} #{}", ledger.table_name, ledger.id));
        for change in &ledger.changes {
            lines.push(describe(change)?);
        }
        if !ledger.blocked_columns.is_empty() {
            lines.push(format!("⚠ {}", ledger.blocked_columns.join(", ")));
        }
    }
    for row in &preview.affected_records {
        let mut details = Vec::new();
        for change in &row.changes {
            if row.table_name == form.table_name && row.id == form.id && preview.changes.contains(change) {
                continue;
            }
            details.push(describe(change)?);
        }
        let mut states = row.field_states.iter().collect::<Vec<_>>();
        states.sort_by_key(|(name, _)| *name);
        for (name, state) in states {
            if let Some(label) = state_label(state).map_err(anyhow::Error::msg)? {
                details.push(format!("{name}  {label}"));
            }
        }
        lines.push(format!("{} #{} · r{}", row.table_name, row.id, row.row_revision));
        lines.extend(details);
    }
    if !preview.dependencies.is_empty() {
        lines.push(crate::tr!("record-change-inputs"));
        for input in &preview.dependencies {
            lines.push(format!("{} #{} · {} ← {} #{} · {}", input.table_name, input.id, input.column,
                input.input_table, input.input_id, input.input_column));
        }
    }
    if form.reviewed_rates(preview).any(|rate| rate.rate.is_some()
        && rate.mode.is_some_and(|mode| !form.fields[mode].is_computed && !form.conversion_field_locked(mode)))
    {
        lines.push(crate::tr!("record-change-manual"));
    }
    if preview.unlisted_records > 0 {
        lines.push(crate::tr!("record-change-more", "count" => preview.unlisted_records));
    }
    Ok(lines.join("\n"))
}

impl ConversionPreview {
    fn rows(&self, form: &FormState, conversion: &FormConversion) -> Vec<(String, String)> {
        let mut rows = form.waiting_rows(conversion);
        let Some(result) = &self.result else {
            if let Some(error) = &self.error {
                rows.push((crate::tr!("conversion-info-details"), error.clone()));
            }
            return rows;
        };
        rows.retain(|(label, _)| label != &crate::tr!("conversion-info-converted") && label != &crate::tr!("conversion-info-next"));
        if let Some(converted) = &result.converted {
            rows.push((crate::tr!("conversion-info-converted"), money_label(converted)));
        } else {
            rows.push((crate::tr!("conversion-info-converted"), crate::tr!("rate-waiting")));
        }
        if let Some(rate) = rate_label(result) {
            rows.push((crate::tr!("conversion-info-rate"), rate));
        }
        if let Some(date) = &result.rate_date {
            rows.push((crate::tr!("conversion-info-rate-date"), display_date(form, date)));
        }
        if !result.source_id.is_empty() {
            rows.push((crate::tr!("conversion-info-source"), result.source_id.clone()));
        }
        rows
    }
}

impl FormConversion {
    pub fn mode(&self, form: &FormState) -> Result<RateMode, &'static str> {
        match self.mode {
            Some(index) => RateMode::parse(form.values.get(index).map_or("", String::as_str)),
            None => Ok(RateMode::Automatic),
        }
    }

    fn accepted_id(&self, form: &FormState) -> Option<i64> {
        self.accepted_rate.and_then(|index| form.values.get(index))
            .or_else(|| form.stored_row_data.get(&self.rate_column))
            .and_then(|value| value.parse::<i64>().ok()).filter(|id| *id > 0)
    }

    fn later_rate_date(&self, form: &FormState) -> bool {
        if !matches!(self.mode(form), Ok(RateMode::EcbForDate | RateMode::Manual)) { return false; }
        let (Some(basis), Some(date)) = (self.date, self.rate_date) else { return false };
        let parse = |index| form.canonical_server_value(index, self.value(form, Some(index))).ok()
            .and_then(|value| value.parse::<jiff::civil::Date>().ok());
        matches!((parse(date), parse(basis)), (Some(date), Some(basis)) if date > basis)
    }

    fn rate_waiting(&self, form: &FormState) -> bool {
        !self.rate_column.is_empty() && self.accepted_id(form).is_none()
            && !self.currency(form).is_empty() && self.currency(form) != self.target
            && (self.inherited || !self.value(form, self.date).is_empty())
    }

    pub fn preview_request(&self, form: &FormState) -> Result<Option<PreviewDirectConversionRequest>, String> {
        if self.mode(form) == Ok(RateMode::Manual) && self.value(form, self.rate_date).is_empty() {
            return Ok(None);
        }
        if form.is_search || self.inherited || self.accepted_id(form).is_some() || form.proof_id(self).is_some() || self.status(form) != AmountStatus::WillConvert || self.target.is_empty() {
            return Ok(None);
        }
        let mode = self.mode(form).map_err(str::to_string)?;
        let date = || -> Result<String, String> {
            let index = self.rate_date.ok_or_else(|| "Missing rate date field".to_string())?;
            let date = form.canonical_server_value(index, self.value(form, self.rate_date))?;
            date.parse::<jiff::civil::Date>().map_err(|error| error.to_string())?;
            Ok(date)
        };
        let mut selection = ExchangeRateSelection::default();
        if matches!(mode, RateMode::EcbForDate | RateMode::Manual) {
            selection.specific_rate_date = Some(date()?);
        }
        selection.source = if mode == RateMode::EcbForDate { ExchangeRateSource::Official } else { ExchangeRateSource::SavedCustom } as i32;
        selection.date_rule = if matches!(mode, RateMode::EcbForDate | RateMode::Manual) {
            ExchangeRateDateRule::SpecificPublicationDate
        } else { ExchangeRateDateRule::PreviousPublication } as i32;
        let basis_date = match self.date {
            Some(index) => form.canonical_server_value(index, self.value(form, self.date))?,
            None => jiff::Zoned::now().date().to_string(),
        };
        Ok(Some(PreviewDirectConversionRequest {
            original: Some(Money { amount: self.value(form, self.amount).to_string(), currency: self.currency(form).to_string() }),
            conversion_basis_date: basis_date,
            profile_name: form.profile_name.clone(),
            target_currency: (!self.accounting).then(|| self.target.clone()),
            exchange_rate_selection: (mode != RateMode::Automatic).then_some(selection),
        }))
    }

    pub(crate) fn currency<'a>(&'a self, form: &'a FormState) -> &'a str {
        self.currency_field
            .and_then(|index| form.values.get(index))
            .map_or(self.fixed_currency.as_str(), |value| value.trim())
    }

    pub(crate) fn value<'a>(&self, form: &'a FormState, index: Option<usize>) -> &'a str {
        index
            .and_then(|index| form.values.get(index))
            .map_or("", |value| value.trim())
    }

    fn status(&self, form: &FormState) -> AmountStatus {
        let amount = self.value(form, self.amount);
        let currency = self.currency(form);
        if amount.is_empty() || currency.is_empty() {
            return AmountStatus::Waiting;
        }
        if self.accounting && amount.parse::<rust_decimal::Decimal>().is_ok_and(|amount| amount.is_zero()) {
            return AmountStatus::NothingToConvert(currency.to_string());
        }
        if !self.target.is_empty() && currency == self.target {
            return AmountStatus::NothingToConvert(self.target.clone());
        }
        if self.date.is_some() && self.value(form, self.date).is_empty() {
            return AmountStatus::Waiting;
        }
        AmountStatus::WillConvert
    }
}

impl FormState {
    fn reviewed_rates<'a>(
        &'a self,
        preview: &'a common::proto::kompress::tables_data::RecordChangePreview,
    ) -> impl Iterator<Item = &'a FormConversion> {
        self.conversions.iter().filter(move |rate| preview.conversions.iter().any(|change|
            change.table_name == self.table_name && change.id == self.id && change.rate_column == rate.rate_column
        ))
    }

    pub(super) fn reviewed_dates(
        &self,
        preview: &common::proto::kompress::tables_data::RecordChangePreview,
    ) -> Vec<(usize, String)> {
        // A line's custom rate can depend on a date on the edited header.
        // Follow only the changes that actually led to reviewed rates.
        let mut inputs = HashMap::new();
        for edge in &preview.dependencies {
            let key = (&edge.table_name, edge.id, &edge.column);
            inputs.entry(key).or_insert_with(Vec::new).push((&edge.input_table, edge.input_id, &edge.input_column));
        }
        let mut pending = preview.conversions.iter().map(|rate|
            (&rate.table_name, rate.id, &rate.rate_column)
        ).collect::<Vec<_>>();
        let mut seen = std::collections::HashSet::new();
        while let Some(key) = pending.pop() {
            if seen.insert(key) && let Some(sources) = inputs.get(&key) {
                pending.extend(sources.iter().copied());
            }
        }
        self.fields.iter().enumerate().filter(|(index, field)| {
            field.field_type == FieldType::Date && !field.is_computed && !self.conversion_field_locked(*index)
                && !self.is_overridable_field(&field.data_key)
                && self.values.get(*index) != self.baseline_values.get(*index)
                && seen.contains(&(&self.table_name, self.id, &field.data_key))
        }).map(|(index, field)| (index, field.original_display_name.clone())).collect()
    }

    /// Keep unrelated edits and explicit refreshes. The old approval and
    /// calculated values cannot authorize a different draft.
    pub(crate) fn revert_reviewed_date(
        &mut self,
        index: usize,
        review: common::proto::kompress::tables_data::RecordChangeReview,
    ) -> bool {
        use tui_pages::canvas::DataProvider;
        let Some(date) = self.baseline_values.get(index).cloned() else { return false };
        self.set_field_value(index, date);
        if self.values.get(index) != self.baseline_values.get(index) { return false }
        self.confirm_versioned_update = false;
        self.confirmed_affected_profiles.clear();
        if !self.has_unsaved_changes && review.refresh_rate_columns.is_empty() { return false }
        self.change_review = Some(common::proto::kompress::tables_data::RecordChangeReview {
            refresh_rate_columns: review.refresh_rate_columns,
            ..Default::default()
        });
        true
    }

    pub(crate) fn require_conversion_preview(&mut self) -> Result<(), String> {
        if self.id > 0 && !self.has_unsaved_changes && self.has_waiting_conversion() { return Ok(()); }
        for conversion in &self.conversions {
            let Some(request) = conversion.preview_request(self)? else { continue; };
            let ready = conversion.amount.or(conversion.mode).and_then(|index| self.conversion_previews.get(&index))
                .is_some_and(|preview| preview.request == request && (preview.result.is_some() || preview.error.is_some()));
            if !ready {
                self.conversion_preview_pending = true;
                return Err(crate::tr!("rate-preview-review"));
            }
        }
        Ok(())
    }

    pub(super) fn manual_date_request(&self, index: usize) -> Option<PreviewDirectConversionRequest> {
        if self.is_search || self.conversion_field_locked(index) || self.read_only_fields.contains(&index)
            || self.fields[index].is_computed || !self.values[index].is_empty() { return None; }
        let rate = self.conversions.iter().find(|rate| rate.rate_date == Some(index))?;
        if rate.inherited || rate.mode(self) != Ok(RateMode::Manual) { return None; }
        let basis = self.canonical_server_value(rate.date?, rate.value(self, rate.date)).ok()?;
        basis.parse::<jiff::civil::Date>().ok()?;
        Some(PreviewDirectConversionRequest {
            profile_name: self.profile_name.clone(), conversion_basis_date: basis, ..Default::default()
        })
    }

    pub(super) fn apply_manual_date(&mut self, index: usize, request: &PreviewDirectConversionRequest,
        result: Result<PreviewDirectConversionResponse, String>) -> Result<(), String>
    {
        use tui_pages::canvas::DataProvider;
        if self.manual_date_request(index).as_ref() != Some(request) { return Ok(()); }
        let date = result?.rate_date.filter(|value| value.parse::<jiff::civil::Date>().is_ok())
            .ok_or_else(|| crate::tr!("conversion-info-unavailable"))?;
        self.set_field_value(index, display_date(self, &date));
        self.conversion_preview_pending = true;
        Ok(())
    }

    pub(crate) fn conversion_input_changed(&mut self, field: usize) {
        self.pending_manual_dates.remove(&field);
        let owner = self.owner_link_column.as_deref().and_then(|name| field_index(self, name));
        let affected = self.conversions.iter().filter(|conversion| {
            (conversion.inherited && owner == Some(field)) ||
                [conversion.amount, conversion.currency_field, conversion.date, conversion.mode, conversion.rate_date, conversion.rate].contains(&Some(field))
        }).cloned().collect::<Vec<_>>();
        if affected.is_empty() { return; }
        self.conversion_previews.clear();
        self.conversion_preview_display.clear();
        for conversion in affected {
            if conversion.mode == Some(field) {
                let mode = conversion.mode(self);
                if let Some(index) = conversion.rate_date {
                    self.pending_manual_dates.remove(&index);
                    if mode != Ok(RateMode::EcbForDate) && !conversion.inherited && !self.read_only_fields.contains(&index) {
                        self.values[index].clear();
                    }
                    if mode == Ok(RateMode::Manual) && self.manual_date_request(index).is_some() {
                        self.pending_manual_dates.insert(index);
                        self.conversion_preview_pending = true;
                    }
                }
            }
        }
        // Keep the accepted proof available for inspection, but do not show
        // its old result as the value of an edited draft.
        self.draft_conversion_labels.clear();
        if self.id <= 0 || self.is_search { return; }
        let mut pending = Vec::new();
        for conversion in &self.conversions {
            let Some(output) = conversion.converted else { continue };
            if conversion.accounting || self.baseline_values.get(output).is_none_or(String::is_empty) { continue; }
            let changed = [conversion.amount, conversion.currency_field, conversion.date,
                conversion.mode, conversion.rate_date, conversion.rate, owner.filter(|_| conversion.inherited)]
                .into_iter().flatten().any(|index| self.values.get(index) != self.baseline_values.get(index)
                    || self.override_mode_changed(&self.fields[index].data_key));
            if changed { pending.push(self.fields[output].data_key.clone()); }
        }
        while let Some(column) = pending.pop() {
            if self.draft_conversion_labels.contains_key(&column) { continue; }
            for script in self.applicable_scripts() {
                if super::scripts::script_depends_on_field(script, &self.table_name, &column)
                    && !self.value_overrides.get(&script.target_column).is_some_and(|entry| entry.is_manual())
                {
                    pending.push(script.target_column.clone());
                }
            }
            self.draft_conversion_labels.insert(column, crate::tr!("record-change-review"));
        }
    }

    fn dated_rate_label(&self, conversion: &FormConversion, mut label: String, used: Option<&str>) -> String {
        if let Some(date) = used.filter(|date| !date.is_empty()) {
            if !label.is_empty() { label.push_str(" · "); }
            label.push_str(&crate::tr!("fx-rate-from", "date" => display_date(self, date)));
        }
        if conversion.later_rate_date(self) {
            label.push_str(&format!(" · {}", crate::tr!("fx-later-date")));
        }
        label
    }

    pub(crate) fn rebuild_conversion_preview_display(&mut self) {
        self.conversion_preview_display.clear();
        for conversion in &self.conversions {
            if let Some(id) = self.proof_id(conversion) {
                if let Some(index) = conversion.rate.or(conversion.accepted_rate) {
                    let proof = self.conversion_proofs.get(&id);
                    let date = proof.and_then(|proof| proof.evidence.as_ref()?.get("rate_date")).map(String::as_str);
                    let rate = proof.and_then(proof_rate_label)
                        .unwrap_or_else(|| crate::tr!("conversion-info-unavailable"));
                    let label = self.dated_rate_label(conversion, rate, date);
                    self.conversion_preview_display.insert(index, label);
                }
                continue;
            }
            if let Some(id) = conversion.accepted_id(self) {
                if let Some(index) = conversion.rate.or(conversion.accepted_rate)
                    && let Some(date) = self.accepted_rate_dates.get(&id)
                {
                    let label = self.dated_rate_label(conversion, String::new(), Some(date));
                    self.conversion_preview_display.entry(index).or_insert(label);
                }
                continue;
            }
            if conversion.status(self) != AmountStatus::WillConvert { continue; }
            let preview = conversion.amount.and_then(|index| self.conversion_previews.get(&index)).and_then(|preview| preview.result.as_ref());
            let waiting = crate::tr!("rate-waiting");
            if let Some(index) = conversion.converted {
                if conversion.status(self) == AmountStatus::WillConvert {
                    self.conversion_preview_display.insert(index, preview.and_then(|preview| preview.converted.as_ref()).map(money_label).unwrap_or_else(|| waiting.clone()));
                }
            }
            if !matches!(conversion.mode(self), Ok(RateMode::EcbForDate | RateMode::Manual)) {
                if let Some(index) = conversion.rate_date {
                    self.conversion_preview_display.insert(index, preview.and_then(|preview| preview.rate_date.as_deref()).map(|date| display_date(self, date)).unwrap_or_else(|| waiting.clone()));
                }
            }
            if let Some(index) = conversion.rate {
                let label = self.dated_rate_label(conversion, preview.and_then(rate_label).unwrap_or(waiting),
                    preview.and_then(|result| result.rate_date.as_deref()));
                self.conversion_preview_display.insert(index, label);
            }
        }
    }

    /// The amounts this row would convert if saved now.
    pub fn pending_conversions(&self, accounting_currency: &str) -> Vec<PendingConversion> {
        self.conversions
            .iter()
            .filter(|conversion| conversion.amount.is_some() && self.proof_id(conversion).is_none())
            .filter(|conversion| conversion.status(self) == AmountStatus::WillConvert)
            .filter_map(|conversion| {
                let target = if conversion.target.is_empty() {
                    accounting_currency
                } else {
                    conversion.target.as_str()
                };
                let currency = conversion.currency(self);
                if currency == target {
                    return None;
                }
                let basis_date = match (conversion.date, conversion.value(self, conversion.date)) {
                    (Some(index), date) if !date.is_empty() => {
                        self.canonical_server_value(index, date).ok()?
                    }
                    _ => jiff::Zoned::now().date().to_string(),
                };
                Some(PendingConversion {
                    label: conversion.amount_name.clone(),
                    original: Money {
                        amount: conversion.value(self, conversion.amount).to_string(),
                        currency: currency.to_string(),
                    },
                    target_currency: target.to_string(),
                    basis_date,
                })
            })
            .collect()
    }

    pub fn proof_id(&self, conversion: &FormConversion) -> Option<i64> {
        conversion
            .value(self, conversion.proof)
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
    }

    pub fn conversion_field_locked(&self, field: usize) -> bool {
        !self.is_search && self.conversions.iter().any(|conversion| {
            let written = (conversion.accounting || self.journal_id.is_some()) && self.proof_id(conversion).is_some();
            conversion.accepted_rate == Some(field)
                || (written && [conversion.amount, conversion.currency_field, conversion.date, conversion.mode, conversion.rate_date, conversion.rate].contains(&Some(field)))
                || (conversion.rate_date == Some(field) && !matches!(conversion.mode(self), Ok(RateMode::EcbForDate | RateMode::Manual)))
                || conversion.rate == Some(field)
        })
    }

    pub fn has_waiting_conversion(&self) -> bool {
        self.conversions.iter().any(|conversion| {
            conversion.rate_waiting(self) || conversion.amount.is_some_and(|field| self.waiting_conversion(field))
        })
    }

    pub(crate) fn needs_change_review(&self) -> bool {
        if self.change_review.is_some() || self.applicable_scripts().next().is_some()
            || self.owner_destination().map_or(true, |owner| owner.is_some())
        {
            return true;
        }
        let changed = |index: usize| {
            self.values.get(index) != self.baseline_values.get(index)
                || self.accepted_company(index).is_some()
                || self.fields.get(index).is_some_and(|field| self.override_mode_changed(&field.data_key))
        };
        let mut has_draft_rate = false;
        for conversion in self.conversions.iter().filter(|conversion| !conversion.accounting) {
            has_draft_rate = true;
            // Hidden inputs and copied values can change during server-side calculation.
            let header_only = conversion.amount_name.is_empty() && !conversion.rate_column.is_empty();
            if (!header_only && (conversion.amount.is_none() || conversion.proof.is_none()))
                || (!conversion.inherited && conversion.date.is_none())
                || conversion.rate_waiting(self)
                || (conversion.fixed_currency.is_empty() && conversion.currency_field.is_none())
                || (self.proof_id(conversion).is_none() && conversion.status(self) == AmountStatus::WillConvert)
                || [conversion.amount, conversion.currency_field, conversion.date,
                    conversion.mode, conversion.rate_date, conversion.rate].into_iter().flatten().any(|index| {
                        changed(index) || self.fields.get(index).is_some_and(|field| {
                            (field.is_computed && !self.read_only_fields.contains(&index))
                                || self.applicable_scripts().any(|script| script.target_column == field.data_key)
                        })
                    })
            {
                return true;
            }
        }
        self.fields.iter().enumerate().any(|(index, field)| {
            field.is_link && changed(index) && (has_draft_rate || self.accepted_company(index).is_some()
                || self.linked_value_sources.iter().any(|source| source.link_column == field.data_key))
        })
    }

    /// Only a saved record with its own accepted rate is asked about.
    fn may_have_changed_rates(&self) -> bool {
        self.id > 0 && !self.is_search && self.conversions.iter().any(|entry| {
            !entry.rate_column.is_empty() && !entry.inherited && entry.accepted_id(self).is_some()
        })
    }

    /// Whether a review can give this record the current rate of its column.
    pub(crate) fn can_refresh_rate(&self, rate_column: &str) -> bool {
        self.id > 0 && !self.is_search && self.journal_id.is_none()
            && self.conversions.iter().any(|entry| entry.rate_column == rate_column && !entry.accounting && !entry.inherited)
    }

    /// Data menu rows for rates corrected after this record used them. The
    /// record keeps its rate until the change is reviewed and accepted.
    pub(crate) fn changed_rate_rows(&self) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        for change in &self.changed_rates {
            let (Some(used), Some(current)) = (&change.used, &change.current) else { continue };
            let label = |rate: &AcceptedRate| {
                let label = accepted_rate_label(rate);
                if used.rate_date == current.rate_date { return label; }
                format!("{label} ({})", display_date(self, &rate.rate_date))
            };
            rows.push((change.rate_column.clone(), crate::tr!("conversion-rate-changed",
                "date" => display_date(self, &used.conversion_basis_date),
                "used" => label(used), "current" => label(current))));
            rows.push(if change.refreshable && self.can_refresh_rate(&change.rate_column) {
                (crate::tr!("conversion-info-next"),
                    crate::tr!("conversion-rate-changed-review", "column" => change.rate_column.clone()))
            } else {
                (crate::tr!("conversion-info-status"), crate::tr!("conversion-rate-changed-kept"))
            });
        }
        rows
    }

    /// Saved proofs not read yet; loaded with the row, never while drawing.
    pub fn pending_proof_ids(&self) -> Vec<i64> {
        self.conversions
            .iter()
            .filter_map(|conversion| self.proof_id(conversion))
            .filter(|id| !self.conversion_proofs.contains_key(id))
            .collect()
    }

    /// Data menu rows for a field that takes part in a conversion.
    pub fn conversion_data_menu(
        &self,
        field_index: usize,
    ) -> Option<(String, Vec<(String, String)>)> {
        let field = self.fields.get(field_index)?;
        let conversion = self.conversions.iter().filter(|conversion| {
            conversion.amount == Some(field_index)
                || conversion.converted == Some(field_index)
                || conversion.proof == Some(field_index)
                || conversion.accepted_rate == Some(field_index)
                || conversion.mode == Some(field_index)
                || conversion.rate_date == Some(field_index)
                || conversion.rate == Some(field_index)
        }).min_by_key(|conversion| (self.proof_id(conversion).is_none(), conversion.status(self) != AmountStatus::WillConvert))?;
        let mut rows = if conversion.accepted_rate == Some(field_index) || conversion.amount.is_none() {
            let mut rows = vec![(crate::tr!("conversion-info-converts-to"), self.target_label(conversion))];
            if let Some(id) = conversion.accepted_id(self) {
                rows.push((crate::tr!("conversion-info-rate"), format!("#{id}")));
                if let Some(date) = self.accepted_rate_dates.get(&id) {
                    rows.push((crate::tr!("conversion-info-rate-date"), display_date(self, date)));
                }
            } else if conversion.rate_waiting(self) {
                rows.push((crate::tr!("conversion-info-status"), crate::tr!("rate-waiting")));
            }
            if !conversion.date_name.is_empty() {
                rows.push((crate::tr!("conversion-info-date-from"), conversion.date_name.clone()));
            }
            rows
        } else if self.proof_id(conversion).is_some() {
            self.proof_rows(conversion)
        } else if self.id > 0 && !self.has_unsaved_changes && conversion.amount.is_some_and(|index| self.waiting_conversion(index)) {
            self.waiting_rows(conversion)
        } else if let Some(preview) = conversion.amount.and_then(|index| self.conversion_previews.get(&index)) {
            preview.rows(self, conversion)
        } else if conversion.amount.is_some_and(|index| self.waiting_conversion(index)) {
            self.waiting_rows(conversion)
        } else if conversion.amount == Some(field_index) {
            self.amount_rows(conversion)
        } else {
            self.proof_rows(conversion)
        };
        if conversion.later_rate_date(self) {
            rows.insert(0, (crate::tr!("conversion-info-status"), crate::tr!("fx-later-date")));
        }
        if !conversion.rate_column.is_empty() {
            let label = if conversion.inherited { crate::tr!("conversion-group-inherited") } else { crate::tr!("conversion-group") };
            rows.insert(0, (label, conversion.rate_column.clone()));
        }
        Some((field.display_name.clone(), rows))
    }

    pub fn waiting_conversion(&self, field: usize) -> bool {
        self.conversions.iter().any(|conversion| {
            (conversion.amount == Some(field) || conversion.converted == Some(field))
                && self.proof_id(conversion).is_none()
                && conversion.value(self, conversion.converted).is_empty()
                && conversion.status(self) == AmountStatus::WillConvert
        })
    }

    /// What a saved amount without a rate is waiting for.
    fn waiting_rows(&self, conversion: &FormConversion) -> Vec<(String, String)> {
        let mut rows = vec![
            (
                crate::tr!("conversion-info-original"),
                format!("{} {}", conversion.value(self, conversion.amount), conversion.currency(self)),
            ),
            (crate::tr!("conversion-info-converts-to"), self.target_label(conversion)),
        ];
        if let Some(index) = conversion.date {
            let date = conversion.value(self, Some(index));
            let date = self.canonical_server_value(index, date).unwrap_or_else(|_| date.to_string());
            rows.push((crate::tr!("conversion-info-basis-date"), display_date(self, &date)));
        }
        rows.push((crate::tr!("conversion-info-converted"), crate::tr!("rate-waiting")));
        rows.push((crate::tr!("conversion-info-next"), crate::tr!("rate-waiting-next")));
        rows
    }

    fn target_label(&self, conversion: &FormConversion) -> String {
        if conversion.target.is_empty() {
            crate::tr!("conversion-info-accounting-currency")
        } else {
            conversion.target.clone()
        }
    }

    fn amount_rows(&self, conversion: &FormConversion) -> Vec<(String, String)> {
        let mut rows = vec![(crate::tr!("conversion-info-converts-to"), self.target_label(conversion))];
        if !conversion.date_name.is_empty() {
            rows.push((
                crate::tr!("conversion-info-date-from"),
                conversion.date_name.clone(),
            ));
        }
        let status = match conversion.status(self) {
            AmountStatus::Waiting => crate::tr!("conversion-info-waiting"),
            AmountStatus::NothingToConvert(currency) => {
                crate::tr!("conversion-info-nothing", "currency" => currency)
            }
            AmountStatus::WillConvert => crate::tr!("conversion-info-will-convert"),
        };
        rows.push((crate::tr!("conversion-info-status"), status));
        rows
    }

    fn proof_rows(&self, conversion: &FormConversion) -> Vec<(String, String)> {
        let Some(id) = self.proof_id(conversion) else {
            return vec![(
                crate::tr!("conversion-info-status"),
                crate::tr!("conversion-nothing-used"),
            )];
        };
        let Some(proof) = self.conversion_proofs.get(&id) else {
            return vec![(
                crate::tr!("conversion-info-details"),
                crate::tr!("conversion-info-unavailable"),
            )];
        };
        proof_rows(id, proof).into_iter().map(|(label, value)| {
            let value = if label == crate::tr!("conversion-info-basis-date") || label == crate::tr!("conversion-info-rate-date") {
                display_date(self, &value)
            } else { value };
            (label, value)
        }).collect()
    }
}

fn amount_with_currency(
    row: &HashMap<String, String>,
    amount: &str,
    currency: &str,
) -> Option<String> {
    let amount = row.get(amount).filter(|value| !value.is_empty())?;
    let currency = row.get(currency).map_or("", String::as_str);
    Some(format!("{amount} {currency}"))
}

fn proof_rate_label(proof: &ProofDetails) -> Option<String> {
    let evidence = proof.evidence.as_ref()?;
    Some(format!("{} {} = {} {}",
        evidence.get("source_units")?, proof.conversion.get("original_currency")?,
        evidence.get("target_units")?, proof.conversion.get("converted_currency")?))
}

fn proof_rows(id: i64, proof: &ProofDetails) -> Vec<(String, String)> {
    let row = &proof.conversion;
    let from_evidence = |key: &str| {
        proof
            .evidence
            .as_ref()
            .and_then(|evidence| evidence.get(key))
            .filter(|value| !value.is_empty())
            .cloned()
    };
    let rate = proof_rate_label(proof);
    let candidates = [
        (
            crate::tr!("conversion-info-original"),
            amount_with_currency(row, "original_amount", "original_currency"),
        ),
        (
            crate::tr!("conversion-info-converted"),
            amount_with_currency(row, "converted_amount", "converted_currency"),
        ),
        (crate::tr!("conversion-info-rate"), rate),
        (
            crate::tr!("conversion-info-source"),
            row.get("rate_source").cloned(),
        ),
        (
            crate::tr!("conversion-info-method"),
            from_evidence("method"),
        ),
        (
            crate::tr!("conversion-info-basis-date"),
            from_evidence("basis_date"),
        ),
        (
            crate::tr!("conversion-info-rate-date"),
            from_evidence("rate_date"),
        ),
        (
            crate::tr!("conversion-info-reason"),
            from_evidence("reason"),
        ),
        (
            crate::tr!("conversion-info-by"),
            row.get("selected_by_user_id").cloned(),
        ),
        (
            crate::tr!("conversion-info-at"),
            row.get("created_at").cloned(),
        ),
        (crate::tr!("conversion-info-proof"), Some(format!("#{id}"))),
    ];
    candidates
        .into_iter()
        .filter_map(|(label, value)| value.filter(|value| !value.is_empty()).map(|v| (label, v)))
        .collect()
}

fn proof_conversion(
    response: common::proto::kompress::tables_data::GetTableDataResponse,
) -> HashMap<String, String> {
    let mut conversion = response.data;
    if let Some((_, name)) = response.row_display_columns.iter()
        .zip(&response.row_display_values)
        .find(|(column, name)| column.as_str() == "selected_by_user_id" && !name.is_empty())
    {
        conversion.insert("selected_by_user_id".to_string(), name.clone());
    }
    conversion
}

/// Read the proof rows of the current record. A proof the user may not read
/// simply stays out of the cache and shows as unavailable.
pub async fn hydrate_proofs(
    grpc: &mut crate::services::grpc_client::GrpcClient,
    form: &mut FormState,
) {
    let profile = form.profile_name.clone();
    for id in form.pending_proof_ids() {
        let Ok(response) = grpc
            .get_table_data(profile.clone(), CONVERSIONS.to_string(), id)
            .await
        else {
            continue;
        };
        let conversion = proof_conversion(response);
        let evidence_id = conversion
            .get("metadata_id")
            .and_then(|value| value.parse::<i64>().ok());
        let evidence = match evidence_id {
            Some(evidence_id) => grpc
                .get_table_data(profile.clone(), EVIDENCE.to_string(), evidence_id)
                .await
                .ok()
                .map(|response| response.data),
            None => None,
        };
        if let Some(date) = evidence.as_ref().and_then(|row| row.get("rate_date"))
            && let Some(key) = form.conversions.iter().find(|rate| form.proof_id(rate) == Some(id))
                .and_then(|rate| rate.accepted_id(form))
        {
            form.accepted_rate_dates.insert(key, date.clone());
        }
        form.conversion_proofs.insert(
            id,
            ProofDetails {
                conversion,
                evidence,
            },
        );
    }
    for id in form.conversions.iter().filter_map(|rate| rate.accepted_id(form)).collect::<std::collections::BTreeSet<_>>() {
        if !form.accepted_rate_dates.contains_key(&id)
            && let Ok(response) = grpc.get_table_data(profile.clone(), EVIDENCE.to_string(), id).await
            && let Some(date) = response.data.get("rate_date")
        {
            form.accepted_rate_dates.insert(id, date.clone());
        }
    }
}

/// Read which rates were corrected after the saved record used them. Like a
/// proof, a refused or failed read shows nothing and never stops the form.
pub async fn hydrate_changed_rates(
    grpc: &mut crate::services::grpc_client::GrpcClient,
    form: &mut FormState,
) {
    form.changed_rates.clear();
    if !form.may_have_changed_rates() { return; }
    let request = common::proto::kompress::exchange_rates::ListChangedRatesRequest {
        profile_name: form.profile_name.clone(), table_name: form.table_name.clone(), record_id: form.id,
    };
    match grpc.list_changed_rates(request).await {
        Ok(response) => form.changed_rates = response.rates,
        Err(error) => tracing::debug!("Could not load changed rates of {} #{}: {error:#}", form.table_name, form.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::forms::FieldDefinition;

    fn field(name: &str) -> FieldDefinition {
        FieldDefinition {
            original_display_name: name.to_string(),
            display_name: name.to_string(),
            data_key: name.to_string(),
            field_type: FieldType::Text,
            is_link: false,
            is_computed: false,
            link_target_table: None,
        }
    }

    fn form() -> FormState {
        let mut form = FormState::new(
            "books".to_string(),
            "quotes".to_string(),
            [
                "Price",
                "Price in EUR",
                "Price conversion",
                "Quote date",
                "currency",
            ]
            .map(field)
            .to_vec(),
        );
        form.conversions = vec![FormConversion {
            amount: Some(0),
            amount_name: "Price".to_string(),
            converted: Some(1),
            proof: Some(2),
            date: Some(3),
            date_name: "Quote date".to_string(),
            target: "EUR".to_string(),
            fixed_currency: String::new(),
            currency_field: Some(4),
            ..Default::default()
        }];
        form
    }

    fn status_row(form: &FormState, field: usize) -> String {
        let (_, rows) = form.conversion_data_menu(field).unwrap();
        rows.iter()
            .find(|(label, _)| *label == crate::tr!("conversion-info-status") || *label == crate::tr!("conversion-info-converted"))
            .map(|(_, value)| value.clone())
            .unwrap()
    }

    #[test]
    fn posted_conversion_is_excluded_and_its_inputs_are_locked() {
        use tui_pages::canvas::DataProvider;
        let mut form = form();
        form.journal_id = Some(7);
        form.values = ["100", "", "123", "2026-11-02", "CZK"].map(str::to_string).to_vec();
        assert!(form.pending_conversions("EUR").is_empty());
        assert!(!form.has_waiting_conversion());
        for index in [0, 3, 4] {
            assert!(form.is_computed_field(index));
            let before = form.values[index].clone();
            form.set_field_value(index, "changed".into());
            assert_eq!(form.values[index], before);
            form.set_field_value_with_mode(index, "changed".into(), true);
            assert_eq!(form.values[index], before);
        }
        let rows = form.conversion_data_menu(0).unwrap().1;
        assert!(!rows.iter().any(|(label, _)| label == &crate::tr!("conversion-info-next")));
        form.values[2].clear();
        assert!(!form.is_computed_field(0));
        assert!(form.has_waiting_conversion());
    }

    #[test]
    fn accounting_companions_use_types_and_proof_provenance_including_credit_only() {
        let columns = [
            ("Earlier date", "date", ""),
            ("Renamed description", "text", ""),
            ("Renamed tax date", "date", ""),
            ("Renamed credit", "money", ""),
            ("Renamed account", "link(ledger_accounts)", ""),
            ("Renamed debit", "money", ""),
            ("Renamed proof", "link(conversions)", "Renamed debit"),
            ("Other amount", "money", ""),
            ("Choice", "exchange_rate_mode", "Renamed debit"),
            ("Publication", "date", "Renamed debit"),
            ("Saved quote", "link(custom_rates)", "Renamed debit"),
        ].map(|(name, kind, source)| TableColumn {
            name: name.into(), field_type: kind.into(), generated_from: if source.is_empty() && name.starts_with("Renamed") && name != "Renamed proof" { "accounting".into() } else { source.into() },
            generated_role: match name {
                "Renamed proof" => CompanionRole::Conversion, "Choice" => CompanionRole::RateMode,
                "Publication" => CompanionRole::RateDate, "Saved quote" => CompanionRole::Rate,
                _ => CompanionRole::Unspecified,
            } as i32,
            currency_column: if kind == "money" { "currency".into() } else { String::new() },
            currency_fill: if kind == "money" { common::proto::kompress::common::CurrencyFill::LockedToSource as i32 } else { 0 },
            currency_source_link: if kind == "money" { "Renamed account".into() } else { String::new() },
            ..Default::default()
        });
        let mut form = FormState::new("books".into(), "journal".into(),
            columns.iter().map(|column| field(&column.name)).chain([field("currency")]).collect());
        form.conversions = from_schema(&form, &columns, &[]).unwrap();
        assert_eq!(form.conversions.len(), 2);
        form.values[2] = "2026-11-02".into();
        form.values[11] = "CZK".into();
        form.values[8] = "automatic".into();
        for conversion in &mut form.conversions {
            assert_eq!((conversion.mode, conversion.rate_date, conversion.rate), (Some(8), Some(9), Some(10)));
            assert!(conversion.accounting);
            conversion.target = "EUR".into();
        }
        for amount in [3, 5] {
            form.values[3].clear();
            form.values[5].clear();
            form.values[amount] = "100".into();
            form.values[if amount == 3 { 5 } else { 3 }] = "0".into();
            let conversion = form.conversions.iter().find(|conversion| conversion.amount == Some(amount)).unwrap();
            assert!(conversion.preview_request(&form).unwrap().unwrap().target_currency.is_none());
            let pending = form.pending_conversions("EUR");
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].label, columns[amount].name);
            assert_eq!(pending[0].basis_date, "2026-11-02");
            assert!(form.has_waiting_conversion());
            let rows = form.conversion_data_menu(8).unwrap().1;
            assert!(rows.contains(&(crate::tr!("conversion-info-original"), "100 CZK".into())));
        }
        form.values[6] = "123".into();
        assert!(form.pending_conversions("EUR").is_empty());
        assert!(form.conversion_field_locked(3));
        assert!(form.conversion_field_locked(5));
        for index in [2, 8, 9, 10, 11] { assert!(form.conversion_field_locked(index)); }
    }

    #[test]
    fn a_date_typed_in_the_users_order_reaches_the_server_as_iso() {
        let mut form = form();
        form.fields[3].field_type = common::field_type::FieldType::Date;
        form.set_jiff_date_order(tui_pages::canvas::JiffDateOrder::DayMonthYear);
        form.values[0] = "100".to_string();
        form.values[3] = "02112026".to_string();
        form.values[4] = "CZK".to_string();
        assert_eq!(form.pending_conversions("EUR")[0].basis_date, "2026-11-02");
    }

    #[test]
    fn amount_menu_says_what_will_happen() {
        let mut form = form();
        assert_eq!(status_row(&form, 0), crate::tr!("conversion-info-waiting"));
        form.values[0] = "100".to_string();
        form.values[4] = "EUR".to_string();
        assert!(status_row(&form, 0).contains("EUR"));
        assert!(form.pending_conversions("EUR").is_empty());
        form.values[4] = "CZK".to_string();
        assert_eq!(status_row(&form, 0), crate::tr!("conversion-info-waiting"));
        form.values[3] = "2026-11-02".to_string();
        assert_eq!(
            status_row(&form, 0),
            crate::tr!("rate-waiting")
        );
        let (_, rows) = form.conversion_data_menu(0).unwrap();
        assert!(rows.contains(&(crate::tr!("conversion-info-original"), "100 CZK".to_string())));
        assert!(rows.contains(&(crate::tr!("conversion-info-basis-date"), "2026-11-02".to_string())));
        let pending = form.pending_conversions("EUR");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].original.currency, "CZK");
        assert_eq!(pending[0].target_currency, "EUR");
        assert_eq!(pending[0].basis_date, "2026-11-02");
    }

    #[test]
    fn conversion_info_waiting_is_shown_on_both_amount_columns() {
        let mut form = form();
        form.id = 42;
        form.has_unsaved_changes = false;
        form.values[0] = "110.00".into();
        form.values[4] = "USD".into();
        form.values[3] = "2026-11-02".into();
        for field in [0, 1] {
            assert!(form.waiting_conversion(field));
            assert!(form.conversion_data_menu(field).unwrap().1.contains(&(
                crate::tr!("conversion-info-converted"), crate::tr!("rate-waiting"),
            )));
        }
        assert_eq!(form.pending_conversions("EUR").len(), 1);
        form.values[1] = "100.00".into();
        assert!(!form.waiting_conversion(0));
        assert!(!form.waiting_conversion(1));
        form.values[1].clear();
        form.values[3].clear();
        assert!(!form.waiting_conversion(0));
        form.values[3] = "2026-11-02".into();
        form.values[4] = "EUR".into();
        assert!(!form.waiting_conversion(0));
    }

    #[test]
    fn target_currency_money_without_proof_stays_visible_and_complete() {
        use common::proto::kompress::common::{CellValue, cell_value::Kind};
        use common::proto::kompress::tables_data::{ConversionChange, DuplicateValueChange, RecordChangePreview};
        let mut form = form();
        form.id = 7;
        form.values = ["25.00", "25.00", "", "2026-11-02", "EUR"].map(str::to_string).to_vec();
        form.sync_baseline();
        form.rebuild_conversion_preview_display();
        assert!(!form.has_waiting_conversion());
        assert!(!form.conversion_preview_display.contains_key(&1));
        assert_eq!(status_row(&form, 1), crate::tr!("conversion-nothing-used"));
        let message = review_message(&form, &RecordChangePreview {
            conversions: vec![ConversionChange {
                table_name: "quotes".into(), id: 7, amount_column: "Price".into(),
                before_waiting: true, ..Default::default()
            }],
            changes: vec![DuplicateValueChange {
                column: "Price in EUR".into(),
                after: Some(CellValue { kind: Some(Kind::Money(Money { amount: "25.00".into(), currency: "EUR".into() })) }),
                ..Default::default()
            }],
            ..Default::default()
        }).unwrap();
        assert!(message.contains("25.00 EUR"));
        assert!(message.contains(crate::tr!("conversion-nothing-used").as_str()));
    }

    #[test]
    fn empty_proof_means_nothing_was_converted() {
        let form = form();
        assert_eq!(status_row(&form, 2), crate::tr!("conversion-nothing-used"));
    }

    #[test]
    fn unread_proof_is_reported_as_unavailable_and_queued() {
        let mut form = form();
        form.values[2] = "42".to_string();
        assert_eq!(form.pending_proof_ids(), [42]);
        let (_, rows) = form.conversion_data_menu(2).unwrap();
        assert_eq!(rows[0].1, crate::tr!("conversion-info-unavailable"));
    }

    #[test]
    fn conversion_selector_menu_shows_name_or_missing_users_id() {
        let id = "bd3a22cf-e055-4d88-8bf6-a34e29dc96dc";
        for name in [Some("alice"), None] {
            let response = common::proto::kompress::tables_data::GetTableDataResponse {
                data: HashMap::from([("selected_by_user_id".into(), id.into())]),
                row_display_columns: name.map(|_| vec!["selected_by_user_id".into()]).unwrap_or_default(),
                row_display_values: name.map(|name| vec![name.into()]).unwrap_or_default(),
                ..Default::default()
            };
            let proof = ProofDetails { conversion: proof_conversion(response), evidence: None };
            let rows = proof_rows(42, &proof);
            assert!(rows.contains(&(crate::tr!("conversion-info-by"), name.unwrap_or(id).into())));
            if name.is_some() {
                assert!(!rows.iter().any(|(_, value)| value.contains(id)));
            }
        }
    }

    #[test]
    fn saved_proof_lists_the_details_an_accountant_checks() {
        let mut form = form();
        form.values[2] = "42".to_string();
        let row = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect::<HashMap<_, _>>()
        };
        form.conversion_proofs.insert(
            42,
            ProofDetails {
                conversion: row(&[
                    ("original_amount", "2500"),
                    ("original_currency", "CZK"),
                    ("converted_amount", "100"),
                    ("converted_currency", "EUR"),
                    ("rate_source", "ecb"),
                ]),
                evidence: Some(row(&[
                    ("source_units", "25"),
                    ("target_units", "1"),
                    ("rate_date", "2026-11-01"),
                ])),
            },
        );
        let (_, rows) = form.conversion_data_menu(1).unwrap();
        assert_eq!(form.conversion_data_menu(0).unwrap().1, rows);
        let value = |key: &str| {
            let label = crate::tr!(key);
            rows.iter()
                .find(|(row_label, _)| *row_label == label)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(
            value("conversion-info-original").as_deref(),
            Some("2500 CZK")
        );
        assert_eq!(
            value("conversion-info-converted").as_deref(),
            Some("100 EUR")
        );
        assert_eq!(
            value("conversion-info-rate").as_deref(),
            Some("25 CZK = 1 EUR")
        );
        assert_eq!(value("conversion-info-source").as_deref(), Some("ecb"));
        assert_eq!(value("conversion-info-proof").as_deref(), Some("#42"));
        assert_eq!(value("conversion-info-reason"), None);
    }

    fn choice_form() -> FormState {
        let mut fields = ["amount", "converted", "proof", "basis", "currency", "mode", "rate date", "rate"].map(field);
        fields[5].field_type = FieldType::ExchangeRates(common::field_type::ExchangeRatesField::RateMode);
        fields[6].field_type = FieldType::Date;
        fields[7].field_type = FieldType::Link("custom_rates".into());
        fields[7].is_link = true;
        fields[7].link_target_table = Some("custom_rates".into());
        let mut form = FormState::new("books".into(), "quotes".into(), fields.to_vec());
        form.conversions = vec![FormConversion {
            amount: Some(0), converted: Some(1), proof: Some(2), date: Some(3), currency_field: Some(4),
            mode: Some(5), rate_date: Some(6), rate: Some(7), target: "EUR".into(),
            ..Default::default()
        }];
        form.values[0] = "100".into();
        form.values[3] = "2026-11-02".into();
        form.values[4] = "CZK".into();
        form.set_read_only_fields(vec![1, 2]);
        form
    }

    #[test]
    fn editing_saved_money_defers_its_converted_value_until_review_or_undo() {
        let mut form = choice_form();
        form.id = 7;
        form.values[1] = "4.00".into();
        form.values[2] = "123".into();
        form.sync_baseline();
        form.set_field_value_with_mode(0, "200".into(), true);
        assert_eq!(form.get_display_value_for_field(1), crate::tr!("record-change-review"));
        assert_eq!(form.values[2], "123");
        form.set_field_value_with_mode(0, "100".into(), true);
        assert_eq!(form.get_display_value_for_field(1), "4.00");
        assert!(!form.has_unsaved_changes);
    }

    #[test]
    fn undoing_a_shared_rate_date_keeps_other_edits_and_requires_a_new_preview() {
        use common::proto::kompress::tables_data::{ChangeDependency, ConversionChange, RecordChangePreview, RecordChangeReview};
        let mut form = choice_form();
        form.fields.push(field("Memo"));
        form.values.push(String::new());
        form.fields[3].field_type = FieldType::Date;
        form.id = 7;
        form.values[2] = "123".into();
        form.sync_baseline();
        form.set_field_value_with_mode(8, "edited".into(), true);
        form.set_field_value_with_mode(3, "2026-11-06".into(), true);
        let preview = RecordChangePreview {
            conversions: vec![ConversionChange {
                table_name: "items".into(), id: 19, rate_column: "Sale".into(), ..Default::default()
            }],
            dependencies: vec![ChangeDependency {
                table_name: "items".into(), id: 19, column: "Sale".into(),
                input_table: "items".into(), input_id: 19, input_column: "Choice".into(),
            }, ChangeDependency {
                table_name: "items".into(), id: 19, column: "Choice".into(),
                input_table: "quotes".into(), input_id: 7, input_column: "basis".into(),
            }],
            ..Default::default()
        };
        assert!(review_message(&form, &preview).unwrap().contains("Choice ← quotes #7 · basis"));
        let dates = form.reviewed_dates(&preview);
        assert_eq!(dates.len(), 1);
        assert!(form.revert_reviewed_date(dates[0].0, RecordChangeReview {
            preview_token: "must not be reused".into(), ..Default::default()
        }));
        assert_eq!(form.values[3], "2026-11-02");
        assert_eq!(form.values[8], "edited");
        assert!(form.has_unsaved_changes);
        assert!(form.reviewed_dates(&preview).is_empty());
        assert!(form.change_review.unwrap().preview_token.is_empty());
    }

    #[test]
    fn unrelated_edits_keep_the_draft_proof_without_a_rate_dialog() {
        let mut form = choice_form();
        form.fields.push(field("Memo"));
        form.values.push(String::new());
        form.values[2] = "123".into();
        form.sync_baseline();
        form.values[8] = "note".into();
        assert!(!form.needs_change_review());
        for index in [0, 3, 4, 5, 6, 7] {
            form.values[index].push('x');
            assert!(form.needs_change_review());
            form.values[index].pop();
        }
        form.change_review = Some(common::proto::kompress::tables_data::RecordChangeReview {
            refresh_rate_columns: vec!["Invoice".into()], ..Default::default()
        });
        assert!(form.needs_change_review());
        form.values[2].clear();
        form.sync_baseline();
        assert!(form.needs_change_review());
    }

    #[test]
    fn equal_amount_override_and_reset_still_need_change_review() {
        use crate::pages::forms::scripts::{mark_value_override, reset_value_override};
        use kompress_app::scripts::{CopiedColumn, LinkedValueSource, OverrideWrite};
        let mut form = choice_form();
        form.id = 1;
        form.values[2] = "123".into();
        form.linked_value_sources.push(LinkedValueSource {
            link_column: "Product".into(), target_table: "Products".into(),
            columns: vec![CopiedColumn { output: "amount".into(), source: "Price".into(), overridable: true }],
        });
        form.sync_baseline();
        mark_value_override(&mut form, 0);
        assert!(form.needs_change_review());
        form.value_overrides.get_mut("amount").unwrap().expected = Some("100".into());
        form.sync_baseline();
        assert!(!form.needs_change_review());
        assert!(reset_value_override(&mut form, 0));
        assert_eq!(form.values, form.baseline_values);
        assert!(form.needs_change_review());
        assert_eq!(form.override_writes().unwrap()["amount"], OverrideWrite::Automatic);
    }

    #[test]
    fn accepting_a_new_company_version_reviews_the_link_even_with_the_same_id() {
        use crate::pages::forms::scripts::{mark_value_override, reset_value_override};
        use common::company_registry::DIRECTORY_TABLE;
        use common::proto::kompress::common::{CellKind, CellWrite};
        use common::proto::kompress::table_structure::TableStructureResponse;
        use kompress_app::scripts::{CopiedColumn, LinkedValueSource};
        let mut form = choice_form();
        form.id = 1;
        form.values[2] = "123".into();
        let mut company = field("Company");
        company.is_link = true;
        company.field_type = FieldType::Link(DIRECTORY_TABLE.into());
        company.link_target_table = Some(DIRECTORY_TABLE.into());
        form.fields.push(company);
        form.values.push("42".into());
        form.sync_baseline();
        assert!(!form.needs_change_review());
        form.company_autocomplete.selected.insert(8, (42, 3));
        assert!(form.needs_change_review());
        assert!(form.accepted_company_links().contains("Company"));
        let schema = TableStructureResponse {
            columns: vec![TableColumn {
                name: "Company".into(), field_type: format!("link({DIRECTORY_TABLE})"),
                cell_kind: CellKind::Link.into(), ..Default::default()
            }],
        };
        let data = HashMap::from([("Company".into(), "42".into())]);
        let writes = form.convert_save_data(&data, &schema).unwrap();
        assert_eq!(writes["Company"], CellWrite::from(common::cell_input::accepted_link_value(42, 3).unwrap()));

        form.linked_value_sources.push(LinkedValueSource {
            link_column: "Order".into(), target_table: "Orders".into(),
            columns: vec![CopiedColumn { output: "Company".into(), source: "Customer".into(), overridable: true }],
        });
        mark_value_override(&mut form, 8);
        form.value_overrides.get_mut("Company").unwrap().expected = Some("42".into());
        form.sync_baseline();
        assert!(form.accepted_company_links().is_empty());
        assert!(form.convert_save_data(&data, &schema).unwrap().is_empty());
        form.company_autocomplete.selected.insert(8, (42, 4));
        let writes = form.convert_save_data(&data, &schema).unwrap();
        let accepted = common::cell_input::accepted_link_value(42, 4).unwrap();
        assert_eq!(writes["Company"], CellWrite::manual(accepted));
        assert!(form.accepted_company_links().contains("Company"));
        assert!(reset_value_override(&mut form, 8));
        assert!(form.company_autocomplete.selected.is_empty());
        assert!(form.accepted_company_links().is_empty());
        let writes = form.convert_save_data(&data, &schema).unwrap();
        assert_eq!(writes["Company"], CellWrite::automatic());
    }

    #[test]
    fn script_targets_are_reviewed_even_when_not_calculated_by_the_editor() {
        let mut form = choice_form();
        form.values[2] = "123".into();
        form.sync_baseline();
        form.table_scripts.push(crate::pages::forms::FormTableScript {
            applies_after_id: 0,
            id: 1, enforcement: Default::default(), target_column: "amount".into(),
            target_column_type: FieldType::Money, script: String::new(),
            description: String::new(), display_equation: String::new(),
            dependencies: Vec::new(), client_evaluable: false,
        });
        for index in [0, 3, 4, 5, 6, 7] {
            form.table_scripts[0].target_column = form.fields[index].data_key.clone();
            assert!(form.needs_change_review());
        }
        form.table_scripts[0].target_column = "unrelated".into();
        assert!(form.needs_change_review());
    }

    #[test]
    fn roles_find_aliased_companions_among_unrelated_money_and_links() {
        use common::proto::kompress::table_definition::{ConversionDefinition, ExchangeRateDefinition};
        let columns = [
            ("amount", "money", "", CompanionRole::Unspecified),
            ("unrelated money", "money", "amount", CompanionRole::Unspecified),
            ("unrelated proof", "link(conversions)", "amount", CompanionRole::Unspecified),
            ("picked", "link(custom_rates)", "Supplier", CompanionRole::Rate),
            ("choice", "exchange_rate_mode", "Supplier", CompanionRole::RateMode),
            ("evidence", "link(conversions)", "amount", CompanionRole::Conversion),
            ("publication", "date", "Supplier", CompanionRole::RateDate),
            ("result", "money", "amount", CompanionRole::Converted),
            ("basis", "date", "", CompanionRole::Unspecified),
        ].map(|(name, kind, source, role)| TableColumn {
            name: name.into(), field_type: kind.into(), generated_from: source.into(), generated_role: role as i32,
            ..Default::default()
        });
        let form = FormState::new("books".into(), "quotes".into(), columns.iter().map(|column| field(&column.name)).collect());
        let definitions = [ColumnDefinition { name: "amount".into(), conversion: Some(ConversionDefinition {
            rate_column: "Supplier".into(), ..Default::default()
        }), ..Default::default() }, ColumnDefinition {
            name: "Supplier".into(), field_type: "exchange_rate".into(), exchange_rate: Some(ExchangeRateDefinition {
                source_currency: "USD".into(), target_currency: "EUR".into(), date_column: "basis".into(),
                ..Default::default()
            }), ..Default::default()
        }];
        let conversions = from_schema(&form, &columns, &definitions).unwrap();
        assert_eq!(conversions.len(), 1);
        let conversion = &conversions[0];
        assert_eq!((conversion.amount, conversion.converted, conversion.proof), (Some(0), Some(7), Some(5)));
        assert_eq!((conversion.mode, conversion.rate_date, conversion.rate), (Some(4), Some(6), Some(3)));
        assert_eq!(conversion.date, Some(8));
        assert!(!conversion.accounting);
    }

    #[test]
    fn inherited_rate_has_no_selectors_and_preserves_each_amount_and_proof() {
        use common::proto::kompress::table_definition::{ConversionDefinition, ExchangeRateDefinition};
        let columns = [
            ("VAT", "money", "", CompanionRole::Unspecified),
            ("VAT local", "money", "VAT", CompanionRole::Converted),
            ("VAT proof", "link(conversions)", "VAT", CompanionRole::Conversion),
            ("Net", "money", "", CompanionRole::Unspecified),
            ("Net local", "money", "Net", CompanionRole::Converted),
            ("Net proof", "link(conversions)", "Net", CompanionRole::Conversion),
            ("Supplier", "exchange_rate", "", CompanionRole::Unspecified),
        ].map(|(name, kind, source, role)| TableColumn {
            name: name.into(), field_type: kind.into(), generated_from: source.into(), generated_role: role as i32,
            ..Default::default()
        });
        let mut form = FormState::new("books".into(), "quotes".into(), columns.iter().map(|column| field(&column.name)).collect());
        let mut definitions = ["VAT", "Net"].map(|name| ColumnDefinition {
            name: name.into(), conversion: Some(ConversionDefinition {
                rate_column: "Supplier".into(), ..Default::default()
            }), ..Default::default()
        }).to_vec();
        definitions.push(ColumnDefinition {
            name: "Supplier".into(), field_type: "exchange_rate".into(), exchange_rate: Some(ExchangeRateDefinition {
                source_currency: "USD".into(), target_currency: "EUR".into(), owner_rate_column: "Invoice".into(),
                ..Default::default()
            }), ..Default::default()
        });
        form.conversions = from_schema(&form, &columns, &definitions).unwrap();
        for (c, amount) in form.conversions.iter().zip([0, 3]) {
            assert_eq!((c.amount, c.converted, c.proof), (Some(amount), Some(amount+1), Some(amount+2)));
            assert_eq!((c.mode, c.rate, c.rate_date), (None, None, None));
            assert_eq!(c.accepted_rate, Some(6));
        }
        assert_eq!(form.conversions.len(), 2);
        assert!(form.conversions.iter().all(|entry| entry.inherited && entry.date.is_none()));
        assert!(form.conversion_field_locked(6));
        let mut invalid = columns.to_vec();
        invalid.push(TableColumn {
            name: "Picked".into(), field_type: "link(custom_rates)".into(),
            generated_from: "Supplier".into(), generated_role: CompanionRole::Rate.into(),
            ..Default::default()
        });
        assert!(from_schema(&form, &invalid, &definitions).is_err());
    }

    #[test]
    fn header_only_quote_can_wait_and_be_reviewed_without_a_synthetic_amount() {
        use common::proto::kompress::table_definition::ExchangeRateDefinition;
        use common::proto::kompress::tables_data::{ConversionChange, RecordChangePreview};
        let definitions = [ColumnDefinition {
            name: "Invoice".into(), field_type: "exchange_rate".into(), exchange_rate: Some(ExchangeRateDefinition {
                source_currency: "CZK".into(), target_currency: "EUR".into(), date_column: "Issued".into(),
                ..Default::default()
            }), ..Default::default()
        }];
        let mut form = FormState::new("books".into(), "invoices".into(), vec![field("Issued"), field("Invoice")]);
        form.id = 7;
        form.values[0] = "2026-11-03".into();
        form.conversions = from_schema(&form, &[], &definitions).unwrap();
        assert!(form.has_waiting_conversion());
        assert!(form.conversion_field_locked(1));
        assert!(form.conversions[0].preview_request(&form).unwrap().is_none());
        let preview = RecordChangePreview {
            conversions: vec![ConversionChange {
                table_name: "invoices".into(), id: 7, rate_column: "Invoice".into(),
                before_waiting: true,
                after_rate: Some(AcceptedRate {
                    source_units: "25".into(), original_currency: "CZK".into(),
                    target_units: "1".into(), target_currency: "EUR".into(),
                    custom_rate_record_id: Some(12), custom_rate_version: Some(3),
                    ..Default::default()
                }), ..Default::default()
            }], ..Default::default()
        };
        let message = review_message(&form, &preview).unwrap();
        assert!(message.contains("Invoice"));
        assert!(message.contains("25 CZK = 1 EUR"));
        assert!(message.contains("custom_rates #12 v3"));
        form.values[1] = "114".into();
        form.accepted_rate_dates.insert(114, "2026-10-30".into());
        form.rebuild_conversion_preview_display();
        let date = display_date(&form, "2026-10-30");
        assert!(form.conversion_preview_display[&1].contains(&date));
        assert!(form.conversion_data_menu(1).unwrap().1.iter().any(|(_, value)| value == &date));
        form.sync_baseline();
        assert!(!form.has_waiting_conversion());
        assert!(!form.needs_change_review());
        assert!(!form.canonical_row_data().unwrap().contains_key("Invoice"));
    }

    #[test]
    fn review_shows_owned_conversions_with_source_versions_and_script_values() {
        use common::proto::kompress::common::{CellValue, cell_value::Kind};
        use common::proto::kompress::exchange_rates::ConversionEvidence;
        use common::proto::kompress::tables_data::{ConversionChange, DuplicateValueChange, RecordChangePreview};
        let preview = RecordChangePreview {
            conversions: vec![ConversionChange {
                table_name: "Items".into(), id: 21, amount_column: "Net".into(),
                after: Some(ConversionEvidence {
                    converted: Some(Money { amount: "12.5".into(), currency: "EUR".into() }),
                    custom_rate_record_id: Some(32), custom_rate_version: Some(4),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            changes: vec![DuplicateValueChange {
                column: "Units".into(),
                after: Some(CellValue { kind: Some(Kind::Integer(8)) }),
                ..Default::default()
            }],
            ..Default::default()
        };
        let text = review_message(&form(), &preview).unwrap();
        for expected in ["Items #21", "12.50 EUR", "custom_rates #32 v4", "Units  ∅ → 8"] {
            assert!(text.contains(expected));
        }
    }

    #[test]
    fn change_review_shows_dependent_revisions_and_unresolved_source() {
        use common::proto::kompress::tables_data::{AffectedRecord, FieldState, RecordChangePreview, ValueState};
        let preview = RecordChangePreview {
            affected_records: vec![AffectedRecord {
                table_name: "Invoice".into(),
                id: 21,
                row_revision: 4,
                field_states: [("Total".to_owned(), FieldState {
                    state: ValueState::Waiting.into(),
                    reason: "Missing quote".into(),
                    source_table: "Lines".into(),
                    source_id: 53,
                    source_column: "Converted".into(),
                    basis_date: None,
                })].into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let text = review_message(&form(), &preview).unwrap();
        for label in ["Invoice #21 · r4", "Total", "Missing quote", "Lines #53", "Converted"] {
            assert!(text.contains(label));
        }
    }

    #[test]
    fn change_review_counts_records_that_only_read_the_changed_value() {
        use common::proto::kompress::tables_data::RecordChangePreview;
        let mut preview = RecordChangePreview::default();
        let more = |count: u32| crate::tr!("record-change-more", "count" => count);
        assert!(!review_message(&form(), &preview).unwrap().contains(&more(0)));
        preview.unlisted_records = 7;
        assert!(more(7).contains('7'));
        assert!(review_message(&form(), &preview).unwrap().ends_with(&more(7)));
    }

    fn form_with_changed_rate(refreshable: bool) -> FormState {
        use common::proto::kompress::exchange_rates::ChangedRate;
        let rate = |units: &str| AcceptedRate {
            source_units: units.into(), original_currency: "CZK".into(),
            target_units: "1".into(), target_currency: "EUR".into(),
            conversion_basis_date: "2026-03-05".into(), rate_date: "2026-03-05".into(),
            ..Default::default()
        };
        let mut form = form();
        form.id = 7;
        form.conversions[0].rate_column = "Invoice".into();
        form.stored_row_data.insert("Invoice".into(), "114".into());
        form.changed_rates = vec![ChangedRate {
            rate_column: "Invoice".into(), used: Some(rate("25")), current: Some(rate("24")), refreshable,
        }];
        form
    }

    #[test]
    fn a_changed_rate_is_told_on_every_field_with_what_can_be_done() {
        let mut form = form_with_changed_rate(true);
        let date = display_date(&form, "2026-03-05");
        let notice = ("Invoice".to_string(), crate::tr!("conversion-rate-changed",
            "date" => date, "used" => "25 CZK = 1 EUR", "current" => "24 CZK = 1 EUR"));
        let review = crate::tr!("conversion-rate-changed-review", "column" => "Invoice");
        let kept = crate::tr!("conversion-rate-changed-kept");
        assert!(review.contains(":exchange-rates refresh Invoice"));
        for field in 0..form.fields.len() {
            let (_, rows) = form.semantic_data_menu(field).unwrap();
            assert_eq!(rows[0], notice);
            assert_eq!(rows[1].1, review);
        }
        // A posted record keeps its amounts whatever the server allows.
        form.journal_id = Some(3);
        assert_eq!(form.changed_rate_rows()[1].1, kept);
        assert_eq!(form_with_changed_rate(false).changed_rate_rows()[1].1, kept);
        // The dates are told only when another day's rate applies now.
        let mut form = form_with_changed_rate(true);
        form.changed_rates[0].current.as_mut().unwrap().rate_date = "2026-03-04".into();
        let day = display_date(&form, "2026-03-04");
        assert!(form.changed_rate_rows()[0].1.contains(&format!("24 CZK = 1 EUR ({day})")));
    }

    #[test]
    fn changed_rates_are_asked_only_for_saved_records_with_their_own_rate() {
        assert!(form_with_changed_rate(true).may_have_changed_rates());
        let mut new = form_with_changed_rate(true);
        new.id = 0;
        let mut search = form_with_changed_rate(true);
        search.is_search = true;
        let mut inherited = form_with_changed_rate(true);
        inherited.conversions[0].inherited = true;
        let mut waiting = form_with_changed_rate(true);
        waiting.stored_row_data.clear();
        for form in [new, search, inherited, waiting] {
            assert!(!form.may_have_changed_rates());
        }
    }

    #[test]
    fn another_record_does_not_keep_the_changed_rates_of_the_last_one() {
        let mut form = form_with_changed_rate(true);
        form.update_from_response(super::super::LoadedFormRecord::from_position_response(
            HashMap::from([("id".to_string(), "8".to_string())]), 1,
        )).unwrap();
        assert!(form.changed_rates.is_empty());
        let mut form = form_with_changed_rate(true);
        form.reset_to_empty();
        assert!(form.changed_rates.is_empty());
    }

    #[test]
    fn review_distinguishes_equal_manual_and_automatic_values_and_source_versions() {
        use common::proto::kompress::common::{CellValue, cell_value::Kind};
        use common::proto::kompress::tables_data::{DuplicateValueChange, RecordChangePreview, RecordValueMode, RefreshedSource};
        let mut preview = RecordChangePreview {
            changes: vec![DuplicateValueChange {
                column: "Units".into(),
                before: Some(CellValue { kind: Some(Kind::Integer(8)) }),
                after: Some(CellValue { kind: Some(Kind::Integer(8)) }),
                mode_before: RecordValueMode::Manual.into(),
                mode_after: RecordValueMode::Copied.into(),
                ..Default::default()
            }],
            refreshed_sources: vec![RefreshedSource {
                column: "Company".into(), source_id: 42, before_version: 2, after_version: 3,
                ..Default::default()
            }],
            ..Default::default()
        };
        let text = review_message(&form(), &preview).unwrap();
        assert!(text.contains("Company #42  v2 → v3"));
        let manual = crate::tr!("forms-stale-manual");
        let automatic = crate::tr!("forms-stale-automatic");
        assert!(text.contains(&format!("8 ({manual}) → 8 ({automatic})")));
        preview.changes[0].mode_after = -1;
        assert!(review_message(&form(), &preview).is_err());
    }

    #[test]
    fn all_three_modes_lock_only_their_noneditable_inputs_and_clear_on_switch() {
        use tui_pages::canvas::DataProvider;
        for (mode, date_editable, rate_editable) in [
            (RateMode::Automatic, false, false), (RateMode::EcbForDate, true, false),
            (RateMode::Manual, true, false),
        ] {
            let mut form = choice_form();
            form.values[5] = RateMode::Manual.as_str().into();
            form.values[6] = "2026-10-30".into();
            form.values[7] = "42".into();
            form.set_field_value(5, mode.as_str().into());
            assert_eq!(!form.is_computed_field(6), date_editable);
            assert_eq!(!form.is_computed_field(7), rate_editable);
            if !date_editable { assert!(form.values[6].is_empty()); }
            for index in [0, 3, 4, 5] { assert!(!form.is_computed_field(index)); }
            form.values[2] = "123".into();
            for index in [0, 3, 4, 5] { assert!(!form.is_computed_field(index)); }
            form.journal_id = Some(7);
            for index in [0, 3, 4, 5, 6, 7] {
                assert!(form.is_computed_field(index));
                let before = form.values.clone();
                form.set_field_value(index, "changed".into());
                form.set_field_value_with_mode(index, "changed".into(), true);
                assert_eq!(form.values, before);
            }
        }
    }

    #[test]
    fn mode_maps_to_preview_selection_and_accounting_keeps_posting_precision() {
        let mut form = choice_form();
        for mode in [RateMode::Automatic, RateMode::EcbForDate, RateMode::Manual] {
            form.values[5] = mode.as_str().into();
            form.values[6] = "2026-10-30".into();
            form.values[7] = "42".into();
            let request = form.conversions[0].preview_request(&form).unwrap().unwrap();
            assert_eq!(request.target_currency.as_deref(), Some("EUR"));
            if mode == RateMode::Automatic {
                assert!(request.exchange_rate_selection.is_none());
                continue;
            }
            let selection = request.exchange_rate_selection.unwrap();
            assert_eq!(selection.source, if mode == RateMode::EcbForDate { ExchangeRateSource::Official } else { ExchangeRateSource::SavedCustom } as i32);
            assert_eq!(selection.date_rule, ExchangeRateDateRule::SpecificPublicationDate as i32);
            assert_eq!(selection.custom_rate_record_id, None);
            assert_eq!(selection.specific_rate_date.as_deref(), Some("2026-10-30"));
            assert!(selection.reason.is_empty());
        }
        form.conversions[0].accounting = true;
        assert!(form.conversions[0].preview_request(&form).unwrap().unwrap().target_currency.is_none());
        form.values[5] = "invalid".into();
        assert!(form.conversions[0].preview_request(&form).is_err());
    }

    #[test]
    fn preview_labels_both_directions_without_relabelling_the_units() {
        for (original, target, source_units, target_units) in [("CZK", "EUR", "25", "1"), ("EUR", "CZK", "1", "25")] {
            let result = PreviewDirectConversionResponse {
                original: Some(Money { amount: "100".into(), currency: original.into() }),
                converted: Some(Money { amount: "100".into(), currency: target.into() }),
                foreign_currency: Some(original.into()), foreign_units: Some(source_units.into()), accounting_units: Some(target_units.into()),
                ..Default::default()
            };
            assert_eq!(rate_label(&result).as_deref(), Some(if original == "CZK" { "1 EUR = 25 CZK" } else { "25 CZK = 1 EUR" }));
        }
    }

    #[test]
    fn preview_displays_never_enter_row_saves_and_reset_clears_them() {
        use tui_pages::canvas::DataProvider;
        let mut form = choice_form();
        let request = form.conversions[0].preview_request(&form).unwrap().unwrap();
        assert!(form.require_conversion_preview().is_err());
        form.conversion_previews.insert(0, ConversionPreview {
            request, edit_version: form.edit_version, error: None,
            result: Some(PreviewDirectConversionResponse {
                original: Some(Money { amount: "100".into(), currency: "CZK".into() }),
                converted: Some(Money { amount: "4".into(), currency: "EUR".into() }),
                foreign_currency: Some("CZK".into()), foreign_units: Some("25".into()), accounting_units: Some("1".into()),
                rate_date: Some("2026-10-30".into()), ..Default::default()
            }),
        });
        form.rebuild_conversion_preview_display();
        assert_eq!(form.display_value(1), Some("4.00 EUR"));
        assert!(form.display_value(7).unwrap().starts_with("1 EUR = 25 CZK"));
        assert!(form.display_value(7).unwrap().contains(&display_date(&form, "2026-10-30")));
        assert!(form.require_conversion_preview().is_ok());
        let data = form.canonical_row_data().unwrap();
        assert!(!data.contains_key("converted"));
        assert!(!data.contains_key("proof"));
        assert!(!data.contains_key("rate date"));
        assert!(!data.contains_key("rate"));
        assert_eq!(data["mode"], "automatic");
        form.reset_to_empty();
        assert!(form.conversion_previews.is_empty());
        assert!(form.conversion_preview_display.is_empty());
        assert_eq!(form.values[5], "automatic");
        assert_eq!(form.fetch_suggestions_sync(5, "").len(), 3);
    }


    #[test]
    fn localized_rate_date_is_canonical_for_preview() {
        use tui_pages::canvas::{DataProvider, JiffDateOrder};
        let mut form = choice_form();
        form.set_jiff_date_order(JiffDateOrder::DayMonthYear);
        form.set_field_value(5, "manual".into());
        assert!(form.pending_manual_dates.remove(&6));
        let prefill = form.manual_date_request(6).unwrap();
        assert!(prefill.original.is_none());
        assert!(prefill.exchange_rate_selection.is_none());
        form.set_field_value(6, "30102026".into());
        let request = form.conversions[0].preview_request(&form).unwrap().unwrap();
        assert_eq!(request.exchange_rate_selection.unwrap().specific_rate_date.as_deref(), Some("2026-10-30"));
        assert_eq!(display_date(&form, "2026-10-30"), "30-10-2026");
    }

    #[test]
    fn manual_prefill_on_an_accepted_draft_survives_an_amount_edit() {
        use tui_pages::canvas::DataProvider;
        let mut form = choice_form();
        form.id = 7;
        form.values[2] = "42".into();
        form.values[6] = "2026-10-29".into();
        form.sync_baseline();
        form.set_field_value(5, "manual".into());
        assert!(form.pending_manual_dates.remove(&6));
        let request = form.manual_date_request(6).unwrap();
        form.set_field_value(0, "200".into());
        form.apply_manual_date(6, &request, Ok(PreviewDirectConversionResponse {
            rate_date: Some("2026-10-30".into()), ..Default::default()
        })).unwrap();
        assert_eq!(form.canonical_server_value(6, &form.values[6]).unwrap(), "2026-10-30");
        assert_eq!(form.values[0], "200");
        assert_eq!(form.values[2], "42");
    }

    #[test]
    fn manual_prefill_runs_once_per_shared_date_and_never_gates_save() {
        use tui_pages::canvas::DataProvider;
        let mut form = choice_form();
        form.conversions.push(form.conversions[0].clone());
        form.set_field_value(5, "manual".into());
        assert_eq!(std::mem::take(&mut form.pending_manual_dates).into_iter().collect::<Vec<_>>(), [6]);
        let request = form.manual_date_request(6).unwrap();
        assert_eq!(form.apply_manual_date(6, &request, Err("offline".into())).unwrap_err(), "offline");
        assert!(form.require_conversion_preview().is_ok());
        assert!(form.apply_manual_date(6, &request, Ok(Default::default())).is_err());
        form.apply_manual_date(6, &request, Ok(PreviewDirectConversionResponse {
            rate_date: Some("2026-10-30".into()), ..Default::default()
        })).unwrap();
        assert!(!form.values[6].is_empty());
        form.set_field_value(6, String::new());
        assert!(form.values[6].is_empty() && form.pending_manual_dates.is_empty());
        assert!(form.require_conversion_preview().is_ok());
        for case in 0..3 {
            let mut form = choice_form();
            match case {
                0 => form.conversions[0].inherited = true,
                1 => { form.read_only_fields.insert(6); }
                _ => { form.values[2] = "42".into(); form.journal_id = Some(1); }
            }
            form.set_field_value(5, "manual".into());
            assert!(form.pending_manual_dates.is_empty());
        }
    }

    #[test]
    fn only_entered_dates_show_the_later_date_note() {
        let mut form = choice_form();
        form.values[6] = display_date(&form, "2026-11-03");
        for mode in ["automatic", "manual", "ecb_for_date"] {
            form.values[5] = mode.into();
            assert_eq!(form.conversions[0].later_rate_date(&form), mode != "automatic");
        }
    }

    #[test]
    fn mode_suggestions_store_domain_values_and_loading_discards_preview_state() {
        use tui_pages::canvas::{DataProvider, SuggestionQuery};
        let mut form = choice_form();
        let choices = form.fetch_suggestions_sync(5, "");
        assert_eq!(choices.iter().map(|choice| choice.value_to_store.as_str()).collect::<Vec<_>>(), ["automatic", "ecb_for_date", "manual"]);
        assert_eq!(choices[0].display_text, crate::tr!("rate-mode-automatic"));
        form.accept_suggestion(5, 0, &choices[1], &SuggestionQuery::whole_field(""));
        assert_eq!(form.values[5], "ecb_for_date");
        form.conversion_preview_display.insert(1, "old preview".into());
        form.update_from_response(super::super::LoadedFormRecord::from_position_response(
            HashMap::from([("id".into(), "42".into()), ("mode".into(), "automatic".into())]),
            1,
        )).unwrap();
        assert!(form.conversion_preview_display.is_empty());
        assert!(form.conversion_previews.is_empty());
        assert!(form.conversion_preview_pending);
        form.values[5] = "invalid".into();
        assert!(form.canonical_row_data().is_err());
    }

}
