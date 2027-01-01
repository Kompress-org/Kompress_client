use crate::pages::accounting::report::ReportDocument;
use anyhow::{Context, Result, ensure};
use common::iso_money::{money_from_proto_in as read_money_proto_in, money_text};
use common::proto::kompress::posting_templates::{
    self as api, PostingSide, PostingTemplateInputKind,
};

#[derive(Debug)]
pub struct Input {
    pub key: String,
    pub label: String,
    pub kind: PostingTemplateInputKind,
    pub required: bool,
    pub linked_table_id: Option<i64>,
}

#[derive(Debug)]
pub struct Description {
    pub raw: api::PostingTemplateDescription,
    pub inputs: Vec<Input>,
}

pub fn input_kind(value: i32) -> Result<PostingTemplateInputKind> {
    let kind = PostingTemplateInputKind::try_from(value)?;
    ensure!(
        kind != PostingTemplateInputKind::Unspecified,
        "{}",
        crate::tr!("posting-template-invalid-kind")
    );
    Ok(kind)
}

pub fn side(value: i32) -> Result<PostingSide> {
    let side = PostingSide::try_from(value)?;
    ensure!(
        side != PostingSide::Unspecified,
        "{}",
        crate::tr!("posting-template-invalid-side")
    );
    Ok(side)
}

impl TryFrom<api::PostingTemplateDescription> for Description {
    type Error = anyhow::Error;
    fn try_from(raw: api::PostingTemplateDescription) -> Result<Self> {
        let inputs = raw
            .inputs
            .iter()
            .map(|input| {
                Ok(Input {
                    key: input.key.clone(),
                    label: input.label.clone(),
                    kind: input_kind(input.kind)?,
                    required: input.required,
                    linked_table_id: input.linked_table_id,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self { raw, inputs })
    }
}

pub fn validate(
    request: &api::PreviewPostingTemplateRequest,
    description: &Description,
) -> Result<()> {
    ensure!(
        !request.document.is_empty(),
        "{}",
        crate::tr!("posting-template-document-required")
    );
    request
        .date
        .parse::<jiff::civil::Date>()
        .context(crate::tr!("posting-template-invalid-date"))?;
    for input in &description.inputs {
        let value = request
            .inputs
            .get(&input.key)
            .map(String::as_str)
            .unwrap_or("");
        ensure!(
            !input.required || !value.is_empty(),
            "{}: {}",
            input.label,
            crate::tr!("posting-template-required")
        );
        if value.is_empty() {
            continue;
        }
        match input.kind {
            PostingTemplateInputKind::Date => {
                value.parse::<jiff::civil::Date>().with_context(|| {
                    format!(
                        "{}: {}",
                        input.label,
                        crate::tr!("posting-template-invalid-date")
                    )
                })?;
            }
            PostingTemplateInputKind::Record => ensure!(
                value.parse::<i64>().is_ok_and(|id| id > 0),
                "{}: {}",
                input.label,
                crate::tr!("posting-template-invalid-record")
            ),
            _ => {}
        }
    }
    Ok(())
}

pub struct Preview {
    pub document: ReportDocument,
    pub debit: String,
    pub credit: String,
    pub currency: String,
}

pub fn preview(raw: api::PostingTemplatePreview) -> Result<Preview> {
    let amount = |value: Option<&common::proto::kompress::common::Money>| -> Result<String> {
        let money = read_money_proto_in(
            value.context(crate::tr!("posting-template-missing-money"))?,
            &raw.currency,
        )
        .map_err(anyhow::Error::msg)?;
        Ok(money_text(&money))
    };
    let debit = amount(raw.total_debit.as_ref())?;
    let credit = amount(raw.total_credit.as_ref())?;
    let rows = raw
        .rows
        .iter()
        .map(|row| {
            let side = match side(row.side)? {
                PostingSide::Debit => crate::tr!("posting-template-debit"),
                PostingSide::Credit => crate::tr!("posting-template-credit"),
                PostingSide::Unspecified => unreachable!(),
            };
            let mut values: Vec<_> = row.values.iter().collect();
            values.sort_by_key(|(key, _)| *key);
            Ok(vec![
                row.account.clone(),
                side,
                amount(row.amount.as_ref())?,
                values
                    .into_iter()
                    .map(|(key, value)| format!("{key}: {value}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            ])
        })
        .collect::<Result<Vec<_>>>()?;
    let mut document = ReportDocument::new(
        crate::tr!("posting-template-preview"),
        raw.currency.clone(),
        &[
            &crate::tr!("posting-template-account"),
            &crate::tr!("posting-template-side"),
            &crate::tr!("posting-template-amount"),
            &crate::tr!("posting-template-values"),
        ],
        rows,
        vec![2],
    );
    document.totals = Some(vec![
        crate::tr!("posting-template-totals"),
        format!(
            "{} / {}",
            crate::tr!("posting-template-debit"),
            crate::tr!("posting-template-credit")
        ),
        format!("{debit} / {credit}"),
        raw.currency.clone(),
    ]);
    Ok(Preview {
        document,
        debit,
        credit,
        currency: raw.currency,
    })
}

pub fn active(value: &serde_json::Value) -> bool {
    value == &serde_json::Value::Bool(true) || matches!(value.as_str(), Some("true" | "t"))
}
