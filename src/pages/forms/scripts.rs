use crate::pages::forms::FormState;
use crate::pages::forms::runtime::{
    AsyncComputedFieldUpdate, ComputedFieldApplication, ComputedFieldUpdateKind,
};
use crate::services::grpc_client::GrpcClient;
use anyhow::Result;
use common::proto::komp_ac::table_definition::MoneyRounding;
use common::proto::komp_ac::table_script::{
    GetTableScriptsResponse, ScriptDependency as PbScriptDependency, StoredTableScript,
};
use common::script_operations::{AggregateOperation, LedgerEffectOperation};
use std::collections::{HashMap, HashSet, VecDeque};
use tui_pages::canvas::{ComputedContext, ComputedProvider};

include!("scripts/model.rs");
include!("scripts/provider.rs");
include!("scripts/recompute.rs");
#[cfg(test)]
include!("scripts_tests.rs");
