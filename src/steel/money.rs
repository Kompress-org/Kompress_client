use common::decimal::parse_decimal_exact;
use common::money::require_iso_currency_code;
use rust_decimal::Decimal;
use rusty_money::{Money, iso};
use steel::rvals::Custom;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteelMoney {
    amount: Decimal,
    currency: &'static iso::Currency,
}

impl Custom for SteelMoney {}

impl SteelMoney {
    pub fn new(amount: Decimal, currency_code: &str) -> Result<Self, String> {
        let currency = require_iso_currency_code(currency_code)?;
        Ok(Self { amount, currency })
    }

    pub fn amount(&self) -> Decimal {
        self.amount
    }

    pub fn currency_code(&self) -> &'static str {
        self.currency.iso_alpha_code
    }

    fn as_money(&self) -> Money<'static, iso::Currency> {
        Money::from_decimal(self.amount, self.currency)
    }
}

fn parse_scalar(value: String) -> Result<Decimal, String> {
    parse_decimal_exact(&value).map_err(|_| format!("Invalid decimal scalar: {}", value))
}

pub fn money_new(currency: String, amount: String) -> Result<SteelMoney, String> {
    SteelMoney::new(parse_scalar(amount)?, &currency)
}

pub fn money_add(left: SteelMoney, right: SteelMoney) -> Result<SteelMoney, String> {
    if left.currency == right.currency && left.amount.checked_add(right.amount).is_none() {
        return Err("Money addition overflow".to_string());
    }
    let value = left
        .as_money()
        .add(right.as_money())
        .map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_sub(left: SteelMoney, right: SteelMoney) -> Result<SteelMoney, String> {
    if left.currency == right.currency && left.amount.checked_sub(right.amount).is_none() {
        return Err("Money subtraction overflow".to_string());
    }
    let value = left
        .as_money()
        .sub(right.as_money())
        .map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_mul(money: SteelMoney, scalar: String) -> Result<SteelMoney, String> {
    let value = money
        .as_money()
        .mul(parse_scalar(scalar)?)
        .map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_div(money: SteelMoney, scalar: String) -> Result<SteelMoney, String> {
    let scalar = parse_scalar(scalar)?;
    if scalar.is_zero() {
        return Err("Money division by zero".to_string());
    }
    if money.amount.checked_div(scalar).is_none() {
        return Err("Money division overflow".to_string());
    }
    let value = money
        .as_money()
        .div(scalar)
        .map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_abs(money: SteelMoney) -> SteelMoney {
    let value = money.as_money().abs();
    SteelMoney {
        amount: *value.amount(),
        currency: value.currency(),
    }
}

pub fn money_amount(money: SteelMoney, expected_currency: String) -> Result<String, String> {
    let expected = require_iso_currency_code(&expected_currency)?;
    let value = money.as_money();
    if value.currency() != expected {
        return Err(format!(
            "Currency mismatch: expected {}, got {}",
            expected.iso_alpha_code,
            value.currency().iso_alpha_code
        ));
    }
    Ok(value.amount().to_string())
}

pub fn money_eq(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money()
        .eq(&right.as_money())
        .map_err(|error| error.to_string())
}

pub fn money_gt(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money()
        .gt(&right.as_money())
        .map_err(|error| error.to_string())
}

pub fn money_gte(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money()
        .gte(&right.as_money())
        .map_err(|error| error.to_string())
}

pub fn money_lt(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money()
        .lt(&right.as_money())
        .map_err(|error| error.to_string())
}

pub fn money_lte(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money()
        .lte(&right.as_money())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money(amount: Decimal, currency: &str) -> SteelMoney {
        SteelMoney::new(amount, currency).unwrap()
    }

    #[test]
    fn client_money_uses_the_shared_exact_decimal_syntax() {
        for value in ["1e2", "+1", "NaN", " 1"] {
            assert!(money_new("EUR".to_string(), value.to_string()).is_err());
        }
        assert_eq!(
            money_new("EUR".to_string(), "12.50".to_string())
                .unwrap()
                .amount(),
            Decimal::new(1_250, 2)
        );
    }

    #[test]
    fn client_money_requires_the_same_currency_spelling_as_the_server() {
        for currency in ["eur", " EUR", "EUR ", "AAA"] {
            assert!(SteelMoney::new(Decimal::new(10, 0), currency).is_err());
        }
    }

    #[test]
    fn client_money_arithmetic_reports_invalid_results() {
        assert!(money_add(money(Decimal::MAX, "EUR"), money(Decimal::ONE, "EUR")).is_err());
        assert!(money_sub(money(Decimal::MIN, "EUR"), money(Decimal::ONE, "EUR")).is_err());
        assert!(money_div(money(Decimal::new(10, 0), "EUR"), "0".to_string()).is_err());
        assert!(money_div(money(Decimal::MAX, "EUR"), "0.1".to_string()).is_err());
    }
}
