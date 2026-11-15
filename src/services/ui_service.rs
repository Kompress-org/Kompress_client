// src/services/ui_service.rs

use crate::pages::add_logic::data::AddLogicState;
use crate::pages::forms::logic::SaveOutcome;
use crate::pages::forms::scripts::{FormTableScript, form_scripts_from_response};
#[cfg(feature = "validation")]
use crate::pages::forms::validation::build_form_validation_set;
use crate::pages::forms::{
    ChildReferenceField, FieldDefinition, FormFilter, FormState, LoadedFormRecord,
    ReferenceDisplayFields,
};
use crate::services::grpc_client::GrpcClient;
use crate::state::app::state::AppState;
use crate::utils::columns::is_system_column;
use anyhow::{Context, Result, bail};
use std::sync::Arc;

use common::proto::komp_ac::tables_data::{
    RowNavigation, RowNavigationMode as ProtoRowNavigationMode,
};

pub struct UiService;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFilterInitialPosition {
    Selected { record_id: i64, offset: u64 },
    /// The first match; a filter without matches is refused.
    First,
    NewEntry,
}

include!("ui_service/table_view.rs");
include!("ui_service/add_logic.rs");
include!("ui_service/metadata.rs");
include!("ui_service/navigation.rs");
include!("ui_service/save.rs");

fn proto_navigation_mode(form_state: &FormState) -> ProtoRowNavigationMode {
    form_state.unfiltered_navigation.into()
}

fn apply_navigation(form_state: &mut FormState, navigation: Option<RowNavigation>) -> Result<()> {
    let navigation = navigation.context("Server omitted form navigation metadata")?;
    let expected = proto_navigation_mode(form_state);
    let actual = ProtoRowNavigationMode::try_from(navigation.mode)
        .map_err(|_| anyhow::anyhow!("Server returned an unknown row navigation mode"))?;
    if actual != expected {
        bail!(
            "Server returned {:?} navigation for a {:?} form",
            actual,
            expected
        );
    }
    form_state.current_position = navigation.current;
    form_state.total_count = navigation.total;
    Ok(())
}
