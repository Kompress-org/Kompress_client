use anyhow::{Context, Result, bail, ensure};
use common::iso_money::{IsoMoney, money_from_strings};
use common::proto::kompress::accounting::{
    AccountingPeriod, AccountingPeriodStatus, AccountingPeriodType,
    ConfigureAccountingPeriodRequest, ReportStatementClass,
};
use jiff::{Span, civil::Date};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub id: i64,
    pub profile: String,
    pub start: Date,
    pub end: Date,
    pub status: AccountingPeriodStatus,
    pub kind: AccountingPeriodType,
    pub previous_id: Option<i64>,
    pub closed_at: String,
    pub closed_by: String,
}

impl TryFrom<AccountingPeriod> for Period {
    type Error = anyhow::Error;

    fn try_from(value: AccountingPeriod) -> Result<Self> {
        ensure!(value.id > 0, "Invalid accounting period ID");
        let status = AccountingPeriodStatus::try_from(value.status)?;
        ensure!(
            status != AccountingPeriodStatus::Unspecified,
            "Missing period status"
        );
        let kind = AccountingPeriodType::try_from(value.period_type)?;
        ensure!(
            kind != AccountingPeriodType::Unspecified,
            "Missing period type"
        );
        let start = value
            .period_start
            .parse::<Date>()
            .context("Invalid period start")?;
        let end = value
            .period_end
            .parse::<Date>()
            .context("Invalid period end")?;
        ensure!(end >= start, "Period ends before it starts");
        ensure!(value.previous_period_id >= 0, "Invalid predecessor ID");
        Ok(Self {
            id: value.id,
            profile: value.profile_name,
            start,
            end,
            status,
            kind,
            previous_id: (value.previous_period_id > 0).then_some(value.previous_period_id),
            closed_at: value.closed_at,
            closed_by: value.closed_by_user_id,
        })
    }
}

impl Period {
    pub fn label(&self) -> String {
        format!("{} / {} – {}", self.profile, self.start, self.end)
    }

    pub fn is_open(&self) -> bool {
        self.status == AccountingPeriodStatus::Open
    }
}

pub fn kind_label(kind: AccountingPeriodType) -> &'static str {
    match kind {
        AccountingPeriodType::Month => "Monthly",
        AccountingPeriodType::Year => "Yearly",
        AccountingPeriodType::Partial => "Partial",
        AccountingPeriodType::Unspecified => "Unspecified",
    }
}

pub fn period_end(kind: AccountingPeriodType, start: Date, end: &str) -> Result<Date> {
    match kind {
        AccountingPeriodType::Partial => {
            let end = end
                .parse::<Date>()
                .context("Enter an end date as YYYY-MM-DD")?;
            ensure!(end >= start, "End date must not precede the start date");
            Ok(end)
        }
        AccountingPeriodType::Month | AccountingPeriodType::Year => {
            ensure!(
                start.day() == 1,
                "Monthly and yearly periods start on the first day of a month"
            );
            let months = if kind == AccountingPeriodType::Month {
                1
            } else {
                12
            };
            Ok(start
                .checked_add(Span::new().months(months))?
                .checked_sub(Span::new().days(1))?)
        }
        AccountingPeriodType::Unspecified => bail!("Choose a period type"),
    }
}

pub fn create_request(
    profile: &str,
    kind: AccountingPeriodType,
    start: &str,
    end: &str,
    previous: Option<&Period>,
) -> Result<ConfigureAccountingPeriodRequest> {
    let start = start
        .parse::<Date>()
        .context("Enter a start date as YYYY-MM-DD")?;
    let end = period_end(kind, start, end)?;
    if let Some(previous) = previous {
        ensure!(
            start == previous.end.checked_add(Span::new().days(1))?,
            "The period must start on the day after its predecessor ends"
        );
    }
    Ok(ConfigureAccountingPeriodRequest {
        profile_name: profile.to_string(),
        period_start: start.to_string(),
        period_end: if kind == AccountingPeriodType::Partial {
            end.to_string()
        } else {
            String::new()
        },
        previous_period_id: previous.map(|period| period.id),
        period_type: kind as i32,
    })
}

pub fn check_close(period: &Period, previous: Option<&Period>, approved: bool) -> Result<()> {
    ensure!(!approved, "This profile is approved and final");
    ensure!(period.is_open(), "This period is already closed");
    if let Some(id) = period.previous_id {
        let previous = previous
            .filter(|previous| previous.id == id)
            .context("Load the predecessor before closing")?;
        ensure!(!previous.is_open(), "Close the predecessor first");
    }
    Ok(())
}

pub fn check_reopen(period: &Period, periods: &[Period], approved: bool) -> Result<()> {
    ensure!(!approved, "Approved periods cannot be reopened");
    ensure!(!period.is_open(), "This period is already open");
    ensure!(
        !periods
            .iter()
            .any(|other| other.start > period.start && !other.is_open()),
        "Reopen later closed periods first"
    );
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
pub struct RevaluationRule {
    pub account: String,
    pub currency: String,
    pub adjustment_account: String,
    pub gain_account: String,
    pub loss_account: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Revaluation {
    pub rule: RevaluationRule,
    pub quantity: String,
    pub book_currency: String,
    pub previous_book_value: String,
    pub closing_value: String,
    pub difference: String,
    pub basis_date: String,
    pub rate_date: String,
    pub rate_source: String,
}

impl Revaluation {
    pub fn entries(&self) -> Result<Option<(&str, &str, IsoMoney)>> {
        let amount = money_from_strings(&self.book_currency, &self.difference)
            .map_err(anyhow::Error::msg)
            .context("Invalid revaluation amount")?;
        if amount.is_zero() {
            return Ok(None);
        }
        let (debit, credit) = if amount.is_negative() {
            (
                self.rule.loss_account.as_str(),
                self.rule.adjustment_account.as_str(),
            )
        } else {
            (
                self.rule.adjustment_account.as_str(),
                self.rule.gain_account.as_str(),
            )
        };
        ensure!(
            !debit.is_empty() && !credit.is_empty(),
            "Missing revaluation posting account"
        );
        Ok(Some((debit, credit, amount.abs())))
    }
}

pub fn parse_revaluation(raw: &str) -> Result<Vec<Revaluation>> {
    let rows: Vec<Revaluation> =
        serde_json::from_str(raw).context("Invalid revaluation preview")?;
    for row in &rows {
        row.entries()?;
    }
    Ok(rows)
}

pub fn statement_class_code(value: i32) -> Result<&'static str> {
    Ok(match ReportStatementClass::try_from(value)? {
        ReportStatementClass::Assets => "A",
        ReportStatementClass::EquityAndLiabilities => "P",
        ReportStatementClass::Expenses => "N",
        ReportStatementClass::Revenue => "V",
        ReportStatementClass::Unspecified => bail!("Missing statement class"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statement_classes_read_as_letters() {
        assert_eq!(
            statement_class_code(i32::from(ReportStatementClass::Revenue)).unwrap(),
            "V"
        );
        assert!(statement_class_code(i32::from(ReportStatementClass::Unspecified)).is_err());
    }

    fn period(id: i64, month: i8, status: AccountingPeriodStatus) -> Period {
        Period {
            id,
            profile: "a".into(),
            start: Date::new(2026, month, 1).unwrap(),
            end: Date::new(2026, month, 28).unwrap(),
            status,
            kind: AccountingPeriodType::Month,
            previous_id: None,
            closed_at: String::new(),
            closed_by: String::new(),
        }
    }

    #[test]
    fn lifecycle_requires_closed_predecessor_and_reverse_reopening_order() {
        let mut current = period(2, 2, AccountingPeriodStatus::Open);
        let mut previous = period(1, 1, AccountingPeriodStatus::Open);
        current.previous_id = Some(previous.id);
        assert!(check_close(&current, None, false).is_err());
        assert!(check_close(&current, Some(&previous), false).is_err());
        previous.status = AccountingPeriodStatus::Closed;
        assert!(check_close(&current, Some(&previous), false).is_ok());
        assert!(check_close(&current, Some(&previous), true).is_err());
        current.status = AccountingPeriodStatus::Closed;
        assert!(check_reopen(&previous, &[previous.clone(), current.clone()], false).is_err());
        assert!(check_reopen(&current, &[previous, current.clone()], false).is_ok());
        assert!(check_reopen(&current, &[current.clone()], true).is_err());
    }

    #[test]
    fn creation_preserves_cross_profile_predecessor_and_rejects_a_gap() {
        let previous = period(4, 2, AccountingPeriodStatus::Closed);
        let request = create_request(
            "b",
            AccountingPeriodType::Month,
            "2026-03-01",
            "",
            Some(&previous),
        )
        .unwrap();
        assert_eq!(request.previous_period_id, Some(4));
        assert_eq!(request.profile_name, "b");
        assert!(request.period_end.is_empty());
        assert!(
            create_request(
                "b",
                AccountingPeriodType::Month,
                "2026-04-01",
                "",
                Some(&previous)
            )
            .is_err()
        );
    }

    #[test]
    fn business_year_and_leap_month_have_exact_ends() {
        assert_eq!(
            period_end(
                AccountingPeriodType::Year,
                "2025-04-01".parse().unwrap(),
                ""
            )
            .unwrap()
            .to_string(),
            "2026-03-31"
        );
        assert_eq!(
            period_end(
                AccountingPeriodType::Month,
                "2024-02-01".parse().unwrap(),
                ""
            )
            .unwrap()
            .to_string(),
            "2024-02-29"
        );
        assert!(
            period_end(
                AccountingPeriodType::Month,
                "2026-01-02".parse().unwrap(),
                ""
            )
            .is_err()
        );
        assert!(
            period_end(
                AccountingPeriodType::Partial,
                "2026-01-02".parse().unwrap(),
                "2026-01-01"
            )
            .is_err()
        );
    }

    #[test]
    fn unknown_server_period_states_are_rejected() {
        let period = AccountingPeriod {
            id: 1,
            status: 7,
            ..Default::default()
        };
        assert!(Period::try_from(period).is_err());
    }

    #[test]
    fn revaluation_loss_reverses_the_posting_sides() {
        let row = Revaluation {
            rule: RevaluationRule {
                account: "221".into(),
                currency: "USD".into(),
                adjustment_account: "221".into(),
                gain_account: "663".into(),
                loss_account: "563".into(),
            },
            quantity: "100".into(),
            book_currency: "EUR".into(),
            previous_book_value: "90".into(),
            closing_value: "80".into(),
            difference: "-10.25".into(),
            basis_date: "2026-01-31".into(),
            rate_date: "2026-01-30".into(),
            rate_source: "ECB".into(),
        };
        assert_eq!(
            row.entries().unwrap(),
            Some(("563", "221", money_from_strings("EUR", "10.25").unwrap()))
        );
        assert!(parse_revaluation("null").is_err());
    }
}
