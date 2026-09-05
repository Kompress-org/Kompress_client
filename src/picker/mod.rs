// src/picker/mod.rs
//
// The picker is a consumer of `tui_pages::picker`. The generic search engine,
// data model, input provider, and renderer live in the library; this module
// only adds the client's domain pieces: the mode payloads ([`ClientPickerMode`]
// and friends), the typed accessor trait ([`ClientPickerExt`]), theme-adapting
// render shims, and the client's field-weight table.

mod ext;
pub mod logic;
mod modes;
pub mod object;
mod ui;

pub mod query {
    pub use tui_pages::picker::{
        PickerCommandArgument, PickerCommandClause, PickerCommandQuery, PickerCommandSpec,
        parse_picker_command_query, parse_picker_command_query_with_specs,
    };
}

pub use tui_pages::picker::{
    PickerEntry, PickerField, PickerFieldWeights, PickerHead, PickerHeadColumn,
    PickerHeadColumnBuilder, PickerLayout, PickerScope, PickerTheme, centered_picker_area,
};

pub use ext::ClientPickerExt;
pub use modes::{
    AddLogicPickerState, AdminObjectPickerState, ClientPickerMode, DocumentPickerState,
    FormPickerSearchScope, FormPickerState,
};
pub use ui::{render_picker, render_picker_with_custom_preview};

/// The client's picker: a [`tui_pages::picker::PickerData`] specialized to the
/// client's [`ClientPickerMode`] payload.
pub type PickerData = tui_pages::picker::PickerData<ClientPickerMode>;

/// Field-scoring weights tuned for the client's entry vocabulary. Higher
/// weights make matches in that field outrank matches elsewhere; apply via
/// [`tui_pages::picker::PickerData::with_field_weights`].
pub fn client_field_weights() -> PickerFieldWeights {
    PickerFieldWeights::default()
        .with_default(10)
        .with_override("form_preview", 0)
        .with_override("label", 16)
        .with_override("table", 15)
        .with_override("profile", 14)
        .with_override("column", 13)
        .with_override("dependency", 13)
        .with_override("script", 12)
        .with_override("description", 11)
        .with_override("kind", 10)
        .with_override("code", 8)
}
