# Picker Notes

The picker is a **consumer of `tui_pages::picker`**. The generic fuzzy-search
engine, scope parsing, data model (`PickerEntry`/`PickerField`/`PickerScope`/
`PickerHead`), the canvas text-input provider, and the ratatui renderer all live
in the library. This module only adds the client's domain pieces:

- `modes.rs` — the mode payloads (`AdminObjectPickerState`, `FormPickerState`,
  `AddLogicPickerState`) wrapped in `ClientPickerMode`. The library stores this
  opaquely as its `M` parameter; `PickerData` here is the alias
  `tui_pages::picker::PickerData<ClientPickerMode>`.
- `ext.rs` — `ClientPickerExt`, the typed `*_mode_ref/mut` / `set_*_mode`
  accessors over the library's opaque `mode`. Bring it into scope where you read
  or set a mode.
- `ui.rs` — thin render shims that map the client `Theme` onto the library's
  `PickerTheme` and delegate.
- `client_field_weights()` — the client's field-scoring table; apply it with
  `PickerData::with_field_weights(...)` when constructing a picker.

## Layout

Pickers default to responsive layout: wide areas show results and preview panes,
while narrow areas show only the results pane. Use `PickerData::single_pane()`
or `picker.set_layout(PickerLayout::SinglePane)` to force that compact results
pane layout even when the available area is wide.

## Add Logic via references

The Add Logic picker supports dynamic foreign-row references through current-table id columns:

- `%table <table> <column>` selects a foreign table column through the normal FK convention.
- `%via` can be used after a foreign table column to search/complete a current-table id column.
- Selecting a via column inserts a script reference like `@table.column[@product_lookup_id]`.

Add Logic does not fetch or select concrete row ids. Scripts should resolve the related row at execution time from the posted current-row data.

## Free-form scope values

The form picker's `%target` scope is free-form (a row search), so it is created
with `PickerScope::with_suppressed_value_completion()`. This replaces the old
`PickerMode::FormRows`-specific suffix suppression: the library now suppresses
the inline completion suffix generically whenever the cursor edits a scope
flagged that way.
