use common::proto::komp_ac::table_definition::MoneyRounding;
use common::script_operations::AggregateOperation;
use common::steel::{decimal_transform, whitelist};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};
use steel::rvals::{FromSteelVal, IntoSteelVal, SteelVal};
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::registry::FunctionRegistry;
use steel_decimal::set_execution_precision;

use super::money::{ScriptMoney, money_from_decimal};

const PROHIBITED_TYPES: &[&str] = &["BIGINT"];
type SharedClientSteelContext = Arc<RwLock<ClientSteelContext>>;

#[derive(Debug, Clone, Default)]
pub(crate) struct ClientSteelContext {
    column_values: HashMap<(String, String), ScriptValue>,
    aggregate_values: HashMap<(AggregateOperation, String, String, String), ScriptValue>,
    present_variables: HashSet<String>,
    target_money_currency: Option<String>,
    target_money_rounding: MoneyRounding,
}

#[derive(Debug, Clone)]
pub(crate) enum ScriptValue {
    Plain(String),
    Boolean(bool),
    Money(ScriptMoney),
}

struct ClientSteelRuntime {
    vm: Engine,
    context: SharedClientSteelContext,
    baseline: GlobalCheckpoint,
}

pub fn warm_client_runtime() {
    static WARM_CLIENT_RUNTIME: Once = Once::new();

    WARM_CLIENT_RUNTIME.call_once(|| {
        let builder = std::thread::Builder::new().name("client-steel-warmup".to_string());
        if builder
            .spawn(|| {
                let _ = shared_runtime();
            })
            .is_err()
        {
            let _ = shared_runtime();
        }
    });
}

pub(crate) fn execute_client_script_typed(
    script: &str,
    current_table: &str,
    context: ClientSteelContext,
) -> Result<Option<String>, String> {
    let runtime = shared_runtime();
    let mut runtime = match runtime.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            let mut runtime = poisoned.into_inner();
            *runtime = ClientSteelRuntime::new();
            runtime
        }
    };
    runtime.execute(script, current_table, context)
}

pub use komp_app::logic::expand_script_reference_shorthand;

impl ClientSteelContext {
    pub(crate) fn new(
        column_values: HashMap<(String, String), ScriptValue>,
        aggregate_values: HashMap<(AggregateOperation, String, String, String), ScriptValue>,
        present_variables: HashSet<String>,
        target_money_currency: Option<String>,
    ) -> Self {
        Self {
            column_values,
            aggregate_values,
            present_variables,
            target_money_currency,
            target_money_rounding: MoneyRounding::None,
        }
    }

    pub(crate) fn with_money_rounding(mut self, rounding: MoneyRounding) -> Self {
        self.target_money_rounding = rounding;
        self
    }

    fn steel_get_column(&self, table: &str, column: &str) -> Result<SteelVal, SteelVal> {
        self.column_values
            .get(&(table.to_string(), column.to_string()))
            .cloned()
            .ok_or_else(|| {
                SteelVal::StringV(
                    format!("Script requested undeclared column '{table}.{column}'").into(),
                )
            })?
            .into_steel_value()
    }

    fn has_var(&self, var_name: &str) -> bool {
        self.present_variables.contains(var_name)
    }

    fn aggregate_value(
        &self,
        operation: AggregateOperation,
        table: &str,
        column: &str,
        anchor: &str,
    ) -> Result<ScriptValue, String> {
        self.aggregate_values
            .get(&(
                operation,
                table.to_string(),
                column.to_string(),
                anchor.to_string(),
            ))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "Script requested undeclared aggregate '{}' on '{}' via '{}'",
                    operation, table, anchor
                )
            })
    }

    fn target_money_currency(&self) -> Option<&str> {
        self.target_money_currency.as_deref()
    }
}

impl ScriptValue {
    fn into_steel_value(self) -> Result<SteelVal, SteelVal> {
        match self {
            Self::Plain(value) => Ok(SteelVal::StringV(value.into())),
            Self::Boolean(value) => Ok(SteelVal::BoolV(value)),
            Self::Money(value) => value
                .into_steelval()
                .map_err(|error| SteelVal::StringV(error.to_string().into())),
        }
    }
}

impl ClientSteelRuntime {
    fn new() -> Self {
        let context = Arc::new(RwLock::new(ClientSteelContext::default()));
        let mut vm = Engine::new();
        register_steel_functions(&mut vm, Arc::clone(&context));
        register_decimal_math_functions(&mut vm);
        register_money_functions(&mut vm);
        let baseline = vm.environment_offset();

        Self {
            vm,
            context,
            baseline,
        }
    }

    fn execute(
        &mut self,
        script: &str,
        current_table: &str,
        context: ClientSteelContext,
    ) -> Result<Option<String>, String> {
        let script = prepare_runtime_script(script, current_table)?;
        whitelist::validate_script_against_whitelist(&mut self.vm, &script)
            .map_err(|error| format!("Unsafe Steel script rejected: {error}"))?;
        let _precision_guard = PrecisionGuard::enter();
        let target_money_rounding = context.target_money_rounding;
        let target_money_currency = context.target_money_currency().map(str::to_string);

        self.reset_runtime_state();
        *write_context(&self.context) = context;

        let results = self.vm.compile_and_run_raw_program(script);

        self.reset_runtime_state();
        *write_context(&self.context) = ClientSteelContext::default();

        let results = results.map_err(|error| error.to_string())?;
        Ok(
            process_string_results(results, target_money_currency.as_deref(), target_money_rounding)?
                .pop(),
        )
    }

    fn reset_runtime_state(&mut self) {
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
    }
}

fn shared_runtime() -> &'static Mutex<ClientSteelRuntime> {
    static CLIENT_STEEL_RUNTIME: OnceLock<Mutex<ClientSteelRuntime>> = OnceLock::new();

    CLIENT_STEEL_RUNTIME.get_or_init(|| Mutex::new(ClientSteelRuntime::new()))
}

fn read_context(
    context: &SharedClientSteelContext,
) -> std::sync::RwLockReadGuard<'_, ClientSteelContext> {
    match context.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_context(
    context: &SharedClientSteelContext,
) -> std::sync::RwLockWriteGuard<'_, ClientSteelContext> {
    match context.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

struct PrecisionGuard;

impl PrecisionGuard {
    fn enter() -> Self {
        set_execution_precision(None);
        Self
    }
}

impl Drop for PrecisionGuard {
    fn drop(&mut self) {
        set_execution_precision(None);
    }
}

fn prepare_runtime_script(script: &str, current_table: &str) -> Result<String, String> {
    decimal_transform::transform(&expand_script_reference_shorthand(script, current_table))
}

fn register_steel_functions(vm: &mut Engine, context: SharedClientSteelContext) {
    vm.register_fn("steel_get_column", {
        let ctx = Arc::clone(&context);
        move |table: String, column: String| {
            read_context(&ctx)
                .steel_get_column(&table, &column)
                .map_err(|e| e.to_string())
        }
    });

    vm.register_fn("steel_related_aggregate", {
        let ctx = Arc::clone(&context);
        move |operation: String,
              table: String,
              column: String,
              anchor: String|
              -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let operation = operation
                .parse::<AggregateOperation>()
                .map_err(|error| error.to_string())?;
            let value = context.aggregate_value(operation, &table, &column, &anchor)?;
            if matches!(operation, AggregateOperation::Any | AggregateOperation::All) {
                let ScriptValue::Plain(value) = value else {
                    return Err("Boolean aggregate unexpectedly returned money".to_string());
                };
                Ok(SteelVal::BoolV(matches!(
                    value.as_str(),
                    "true" | "t" | "1"
                )))
            } else {
                value.into_steel_value().map_err(|error| error.to_string())
            }
        }
    });
    vm.register_fn("steel_related_count_rows", {
        let ctx = Arc::clone(&context);
        move |table: String, anchor: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value =
                context.aggregate_value(AggregateOperation::CountRows, &table, "", &anchor)?;
            value.into_steel_value().map_err(|error| error.to_string())
        }
    });
    vm.register_fn("steel_related_exists", {
        let ctx = Arc::clone(&context);
        move |table: String, anchor: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value = context.aggregate_value(AggregateOperation::Exists, &table, "", &anchor)?;
            let ScriptValue::Plain(value) = value else {
                return Err("Exists aggregate unexpectedly returned money".to_string());
            };
            Ok(SteelVal::BoolV(matches!(
                value.as_str(),
                "true" | "t" | "1"
            )))
        }
    });
    vm.register_fn(
        "quantity-add",
        |_table: String, _column: String, amount: SteelVal| preview_quantity_effect(amount),
    );
    vm.register_fn(
        "quantity-subtract",
        |_table: String, _column: String, amount: SteelVal| preview_quantity_effect(amount),
    );

    vm.register_fn(
        "boolean-contribute",
        |_table: String, _column: String, value: bool| value,
    );

    vm.register_fn("has-var?", {
        let ctx = Arc::clone(&context);
        move |var_name: String| read_context(&ctx).has_var(&var_name)
    });
}

fn register_decimal_math_functions(vm: &mut Engine) {
    FunctionRegistry::register_all(vm);
}

fn register_money_functions(vm: &mut Engine) {
    super::money::register(vm);
}

fn preview_quantity_effect(value: SteelVal) -> Result<SteelVal, String> {
    let amount = if let Ok(money) = ScriptMoney::from_steelval(&value) {
        *money.inner().finish(MoneyRounding::None)?.amount()
    } else {
        let amount = match &value {
            SteelVal::StringV(value) => value.to_string(),
            SteelVal::IntV(value) => value.to_string(),
            _ => return Err("Quantity ledger amount must be numeric or money".to_string()),
        };
        common::decimal::parse_decimal_exact(&amount)?
    };
    if amount <= rust_decimal::Decimal::ZERO {
        return Err("Quantity ledger amount must be greater than zero".to_string());
    }
    Ok(value)
}

fn process_string_results(
    results: Vec<SteelVal>,
    target_money_currency: Option<&str>,
    target_money_rounding: MoneyRounding,
) -> Result<Vec<String>, String> {
    let mut strings = Vec::new();
    for result in results {
        let value = if let Some(expected_currency) = target_money_currency {
            let money = ScriptMoney::from_steelval(&result)
                .map_err(|_| format!("Money target requires a money result, got {result:?}"))?;
            if money.inner().currency().iso_alpha_code != expected_currency {
                return Err(format!(
                    "Money target uses {}, but script returned {}",
                    expected_currency,
                    money.inner().currency().iso_alpha_code
                ));
            }
            money.inner().finish(target_money_rounding)?.amount().to_string()
        } else {
            match result {
                SteelVal::StringV(s) => s.to_string(),
                SteelVal::NumV(n) => return Err(format!("Inexact numeric script result: {n:?}")),
                SteelVal::IntV(i) => i.to_string(),
                SteelVal::BoolV(b) => b.to_string(),
                value => return Err(format!("Unsupported Steel script result: {value:?}")),
            }
        };
        strings.push(value);
    }
    Ok(strings)
}

pub(crate) fn normalize_data_type(data_type: &str) -> String {
    data_type
        .to_uppercase()
        .split('(')
        .next()
        .unwrap_or(data_type)
        .trim()
        .to_string()
}

pub(crate) fn is_prohibited_type(data_type: &str) -> bool {
    let normalized_type = normalize_data_type(data_type);
    PROHIBITED_TYPES
        .iter()
        .any(|prohibited| normalized_type.starts_with(prohibited))
}

pub(crate) fn script_value(
    value: &str,
    field_type: Option<&str>,
    currency: Option<&str>,
) -> Result<ScriptValue, String> {
    if field_type.is_some_and(|field_type| normalize_data_type(field_type) == "MONEY") {
        let currency = currency.ok_or_else(|| "Money script input has no currency".to_string())?;
        let amount = common::decimal::parse_decimal_exact(value)
            .map_err(|_| format!("Invalid stored money amount: {value}"))?;
        return money_from_decimal(amount, currency)
            .map(common::iso_money::MoneyCalculation::from)
            .map(super::money::SteelValue::new)
            .map(ScriptValue::Money);
    }

    let value = match field_type.map(normalize_data_type).as_deref() {
        Some("BOOLEAN" | "BOOL") => match value.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" | "on" => return Ok(ScriptValue::Boolean(true)),
            "false" | "f" | "0" | "no" | "off" => return Ok(ScriptValue::Boolean(false)),
            _ => value.to_string(),
        },
        _ => value.to_string(),
    };
    Ok(ScriptValue::Plain(value))
}

#[cfg(test)]
include!("runtime_tests.rs");
