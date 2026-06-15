# Picker Notes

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
