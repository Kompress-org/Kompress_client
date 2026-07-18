use rust_decimal::Decimal;
use rusty_money::{iso, ExchangeRate, Money};
use std::str::FromStr;
use steel::rvals::Custom;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteelMoney {
    amount: Decimal,
    currency: &'static iso::Currency,
}

impl Custom for SteelMoney {}

impl SteelMoney {
    pub fn new(amount: Decimal, currency_code: &str) -> Result<Self, String> {
        let normalized = currency_code.to_ascii_uppercase();
        let currency = iso::find(&normalized)
            .ok_or_else(|| format!("Unknown ISO-4217 currency: {}", currency_code))?;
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
    Decimal::from_str(&value).map_err(|_| format!("Invalid decimal scalar: {}", value))
}

pub fn money_new(currency: String, amount: String) -> Result<SteelMoney, String> {
    SteelMoney::new(parse_scalar(amount)?, &currency)
}

pub fn money_add(left: SteelMoney, right: SteelMoney) -> Result<SteelMoney, String> {
    let value = left.as_money().add(right.as_money()).map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_sub(left: SteelMoney, right: SteelMoney) -> Result<SteelMoney, String> {
    let value = left.as_money().sub(right.as_money()).map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_mul(money: SteelMoney, scalar: String) -> Result<SteelMoney, String> {
    let value = money.as_money().mul(parse_scalar(scalar)?).map_err(|error| error.to_string())?;
    SteelMoney::new(*value.amount(), value.currency().iso_alpha_code)
}

pub fn money_div(money: SteelMoney, scalar: String) -> Result<SteelMoney, String> {
    let scalar = parse_scalar(scalar)?;
    let value = money.as_money().div(scalar).map_err(|error| error.to_string())?;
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
    let normalized = expected_currency.to_ascii_uppercase();
    let expected = iso::find(&normalized)
        .ok_or_else(|| format!("Unknown ISO-4217 currency: {}", expected_currency))?;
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

pub(crate) fn convert_money(
    money: SteelMoney,
    target_currency: &str,
    rate: Decimal,
) -> Result<SteelMoney, String> {
    let normalized = target_currency.to_ascii_uppercase();
    let target = iso::find(&normalized)
        .ok_or_else(|| format!("Unknown ISO-4217 currency: {}", target_currency))?;
    if money.currency == target {
        if rate != Decimal::ONE {
            return Err(format!(
                "Identity conversion {} to {} requires rate 1, got {}",
                money.currency.iso_alpha_code,
                target.iso_alpha_code,
                rate
            ));
        }
        return Ok(money);
    }
    let converted = ExchangeRate::new(money.currency, target, rate)
        .map_err(|error| error.to_string())?
        .convert(&money.as_money())
        .map_err(|error| error.to_string())?;
    SteelMoney::new(*converted.amount(), converted.currency().iso_alpha_code)
}

pub fn money_eq(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money().eq(&right.as_money()).map_err(|error| error.to_string())
}

pub fn money_gt(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money().gt(&right.as_money()).map_err(|error| error.to_string())
}

pub fn money_gte(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money().gte(&right.as_money()).map_err(|error| error.to_string())
}

pub fn money_lt(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money().lt(&right.as_money()).map_err(|error| error.to_string())
}

pub fn money_lte(left: SteelMoney, right: SteelMoney) -> Result<bool, String> {
    left.as_money().lte(&right.as_money()).map_err(|error| error.to_string())
}
