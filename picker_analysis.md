
• Main Smells

  1. src/pages/forms/picker.rs:148 is doing too much.
     schedule_active_form_picker_search parses query
     syntax, mutates picker scopes, triggers schema
     hydration, dispatches async search, and manages
     loading state. That makes the picker behavior hard to
     reason about and hard to change safely.

  2. The form picker has an implicit mini language, but the
     contract is not crystal clear. %target, %table,
     %column, %col, %data, and dynamic %<column> are parsed
     by hand in src/pages/forms/picker.rs:656. The
     placeholder text only mentions part of that syntax, so
     the real UX/API is hidden in implementation and tests.

  3. The %column behavior changes based on whether
     table_filter is already set. In target/table mode,
     %column city bratislava means “column city has value
     bratislava”; outside table mode, %column name %data
     acme is required. That branch at src/pages/forms/
     picker.rs:744 feels like accidental syntax drift.

  4. Physical column mapping looks fragile. src/pages/
     forms/picker.rs:949 maps non-*_id columns to "1", "2",
     etc. based on filtered schema order. That is a strong
     backend-storage assumption living in UI picker code.
     If backend ordering or hidden columns change, searches
     silently target the wrong physical column.

  5. Selection handling is centralized in generic picker
     logic, but it knows about form rows, form target rows,
     admin rows, admin tables, and add-logic references.
     See src/picker/logic.rs:185. That is a dispatcher
     smell: the generic picker layer is becoming page-
     specific application logic.

  6. Input routing invokes every picker refresh hook on
     every picker keystroke: add-logic, forms, and admin
     all get called from src/executor/logic.rs:792. Each
     function early-returns if the mode does not match, but
     the model is still ad-hoc. A mode-driven
     picker.on_query_changed(...) would make ownership
     clearer.

  7. target_id_query is effectively dead for behavior. It
     is passed into build_picker_entry but named
     _target_id_query and not used at src/pages/forms/
     picker.rs:506. Tests assert the same compact label for
     both ID and text target queries, so the field either
     should be removed or the intended distinction
     restored.

  8. Current-table picker starts by querying immediately
     because effective_table_filter is always
     Some(current_table_name), making should_query true
     even with empty query at src/pages/forms/
     picker.rs:214. That may be intended as “latest rows”,
     but it is not obvious from the scheduler logic and
     differs from profile-wide behavior.

  9. Target selection mutates form state directly inside
     picker selection logic: src/picker/logic.rs:247. It
     sets the field value, display map, clears dependent
     script fields, schedules computed refresh, and sets a
     message. That belongs closer to form domain logic, not
     the generic picker selection path.

  Most Suspicious Decision

  The wrong-feeling decision is treating “forms page
  picker” as a generic picker plus scattered mode checks,
  instead of a form-owned picker controller. The behavior
  is domain-heavy: schema hydration, linked-record targets,
  form edits, computed refreshes, and navigation. Keeping
  that behind generic picker callbacks/fields makes
  everything depend on stringly-typed PickerFields like
  "kind", "target", "table", "record_id".

  I did not run tests; this was a code-read/design review
  only.
