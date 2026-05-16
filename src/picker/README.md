# Picker Notes

## Add Logic row references

The Add Logic picker currently supports row references after a column is chosen:

- `%table <table> <column> ` switches to row choices for that column.
- `%row` can be used to search/complete a row id explicitly.
- Selecting a row inserts a script reference like `@table.column[row_id]`.

This may belong outside the Add Logic page. Revisit whether row selection should stay in Add Logic, move to a more general picker flow, or be removed from logic creation.
