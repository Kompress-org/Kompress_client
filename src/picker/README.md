# Picker Notes

## Add Logic via references

The Add Logic picker supports dynamic foreign-row references through current-table id columns:

- `%table <table> <column>` selects a foreign table column through the normal FK convention.
- `%via` can be used after a foreign table column to search/complete a current-table id column.
- Selecting a via column inserts a script reference like `@table.column[@product_lookup_id]`.

Add Logic does not fetch or select concrete row ids. Scripts should resolve the related row at execution time from the posted current-row data.
