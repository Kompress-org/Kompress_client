# Changelog

All notable changes to the **kompress client** — a terminal-based (TUI) accounting and
bookkeeping application — are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

### Changed

- **Large-table data loading** — concurrent fetches, non-blocking counts,
  batched filtered navigation and counts, and removal of duplicate table
  resolution reduce repeated work during navigation.
- **Carry and workspace behavior** — carry rules can follow rows across tables,
  profile reloads preserve the relevant state, and search and picker results
  support improved filtering and navigation.
- **Accounting closing behavior** — closing a period can apply automatic
  currency differences between the configured account denominations.
- **Typed boundary contracts** — protobuf and domain values are handled through
  typed enums instead of internal string labels.

## [v0.8.53] — 2026-09-04

### Added

- **Workspace navigation redesign** — opening a replacement route can reuse the
  current buffer, while the intro page, sidebar, and profile state preserve the
  active workspace more consistently.
- **Linked-value references** — form logic can reference values from another
  linked table, and the client follows the server's corrected global-schema
  behavior.

## [v0.8.51] — 2026-08-31

### Changed

- **Application organization** — the client was reorganized around the shared
  execution and UI abstractions used by the form and navigation layers.

## [v0.8.50] — 2026-08-30

### Added

- **Position-based navigation for large tables** — rows can be loaded by their
  position, allowing form navigation over very large tables without loading
  the complete result set. Table revisions are carried through imports and
  writes so stale definitions are detected.
- **Optional grid/form view** — tables can be edited in a grid with cursor
  persistence, movement, and position-aware loading, while the existing form
  view remains available.
- **Database-backed document templates** — Typst templates are stored and
  loaded by database identity, scoped to profiles, and selected by exact
  template identity. The legacy JSON template path is no longer used for
  invoice handling.

### Changed

- **Shared application abstractions** — gRPC, import, navigation, keybinding,
  value, and form logic were organized around `kompress-app`.
- **Decimal configuration** — precision and decimal-count settings were
  removed or constrained to match server-supported behavior.

### Removed

- **Steel SQL access** — the client no longer exposes the Steel SQL access
  surface.

## [v0.8.48] — 2026-08-23

### Added

- **Bulk import** — large imports are staged, report progress, and propagate
  chunk failures with their context.
- **Direct row opening** — a form page can open a row by its stored identifier.
- **Empty-table definition updates** — the gRPC client exposes
  `PutTableDefinition` for atomic column changes before data is posted.

## [v0.8.47] — 2026-08-18

### Added

- **Server-provided profile and authentication context** — table requests use
  the active profile supplied by the server, and role changes and revocations
  are reflected in the client.
- **System accounting and custom-rate tables** — ledger accounts and custom ECB
  rates follow the server's system-table model.

### Fixed

- **Chunked table errors** — failures during table-data operations are surfaced
  to the user instead of being swallowed.

## [v0.8.46] — 2026-08-16

### Added

- **`carry` command** — choose what a form field is filled with when a new row
  appears, per table. A rule can copy the value from the last saved row this
  form stood on (`copy`), keep the value you last typed on any row (`sticky`),
  raise a trailing number (`+1`), write today's date in the field's display
  format (`today`), force an empty field (`clear`), or leave the new row's
  default alone (`unset`). `:carry <field> <rule>` sets a rule, `:carry <field>
  default` removes it, `:carry-reset` drops every override, and `:carry-save`
  writes the current rules into `form_navigation.toml` — all with
  completions for field names and rules.
- **Form behaviour configuration** — `form_navigation.toml` now
  describes what a form page does when the row changes, with per-table
  overrides keyed by `profile/table`: where the cursor lands (`[cursor]` —
  `preserve`, `start`, `end` or a named field, plus a column placement) and the
  per-field carry rules above. A rule never overwrites a value a filter locked
  or a new row installed.
- **Script permissions respected** — table-script actions are only offered and
  executed when the server's permission check passes, instead of being gated by
  a role name.

### Changed

- **Cursor behaviour and data movement between rows** — the cursor-preservation
  work from 0.8.45 grew into a full behaviour model wired through the form
  state: when the row changes, the engine decides where the cursor lands and
  what each field is filled with. `:cursor` and `:cursor-column` adjust the
  active table's policy at runtime, and the runtime commands and the config
  file share one engine.
- **Redundant form logic removed** — the forms page state and UI service were
  deduplicated, folding repeated loader and picker paths into one.
- **CSV import no longer trims cells** — a cell is sent exactly as the file
  supplied it, so an imported value cannot differ from what the file visibly
  contains or slip past a check the form path would reject.

## [v0.8.45] — 2026-08-16

### Added

- **Dynamic themes with live preview** — the theme command gained a preview
  mode that renders the chosen theme before it is applied, so the current theme
  stays until the switch is accepted.
- **Cursor preservation, saved to the config** — where the cursor lands after a
  form row changes is configurable per table and persisted to
  `default_form_navigation.toml`; preservation is tracked separately for the
  row and the character column.

### Changed

- **Aliasing also moves column position** — column pickers and the
  import/export schema follow the alias order, so a column moved in the
  definition workspace appears moved everywhere else.

## [v0.8.44] — 2026-08-14

### Added

- **Config can disable the automatic preview** — a new option turns off the
  preview that opens automatically; the preview stays available on demand.
- **Preview generalized** — the preview pane was generalized beyond the ledger
  into a reusable buffer feature, and the preview command moved into the
  command bar.

## [v0.8.43] — 2026-08-14

### Added

- **Preview pane in the client** — a dedicated pane previews the resolved row
  for the highlighted entry — in the ledger first — showing how the data reads
  after aliases, links and formatting are applied. The pane is a first-class
  buffer with its own state and tests.
- **Command bar scalable and redesigned** — the command bar was rewritten into
  per-command modules with shared helpers, and a profile picker now runs from
  the command bar, replacing the previous profile-switching flow.

## [v0.8.42] — 2026-08-13

### Added

- **Form catalog** — forms and pickers are driven by the server's new
  `GetTableCatalog` instead of locally assembled lists, so the menu of tables
  matches exactly what the caller may work with.
- **Global tables** — global (profile-independent) tables are selectable and
  behave as global from the client, including inside the pickers.
- **FK columns can be referenced directly** — pickers can jump straight to a
  foreign-key column and resolve its target.
- **`account` as a string** — account fields are sent and displayed as the
  slash-delimited account path; the ledger and form scripts use the alias
  instead of `account_id`.
- **Automatic account creation** — when a posted account path does not exist,
  the client asks whether to create the account and does so on confirmation
  instead of failing the row.
- **Search on the alias architecture** — full-text and structured search were
  moved to the server's new alias-based lookup.

## [v0.8.40] — 2026-08-12

### Added

- **Dynamic roles come from the server** — the client no longer decides roles:
  it caches the login role returned by the server and renders pages from it,
  and the register page dropped its client-side role picker.
- **Permissions-driven display** — what the client shows and allows is based on
  the server's permission response, with the server as the single source of
  truth.
- **Archiving in the data menu** — rows are versioned for archiving; the data
  menu displays archived and versioned rows, and a new `:archive` command
  archives the current row version after a confirmation dialog.
- **Password reset** — the client implements the reset-password flow.

## [v0.8.39] — 2026-08-08

### Added

- **Go-to-definition (`gd`)** — a binding jumps from a foreign-key field to the
  referenced row — now resolved through the child FK — with a picker for the
  target.
- **Filtering in pickers** — form pickers filter choices by column constraints
  on the server side, and the filter UI was reworked.
- **Display masks as data** — a mask can now be part of the stored value, and
  the add-validation screen exposes the choice.
- **Accounts as strings** — accounts are displayed and submitted as path
  strings, aligning the client with the server's account field.
- **Table-definition column types** — the add-table screen consumes the
  server's column-type vocabulary (types, per-column currency, predefined
  order) instead of its own list.
- **Keybindings unified** — keybindings are generated from the same macro as
  tui-pages, and key sequences no longer expire on a timeout.

## [v0.8.37] — 2026-08-03

### Added

- **Aliases are macros** — the alias system became macros: reusable command
  sequences defined in `default_macros.toml`, with a better macro design and
  polish.
- **Bubbling architecture** — page choices and events register and bubble
  through a unified executor instead of per-page handlers, and the choice
  surfaces (suggestions, pickers, menus) were generalized behind the new
  interaction vocabulary.
- **Idempotent form requests** — form write requests carry an idempotency key,
  so a retried submission cannot duplicate a row.

### Changed

- **Picker, suggestions and command bar redesigned** — the three surfaces were
  rebuilt on the generalized choice architecture.
- **Runtime theme state** — a theme state was introduced (finished in 0.8.45),
  plus ESC and focus fixes across the pickers.

## [v0.8.35] — 2026-07-29

### Added

- **Multirow references** — a field can reference several rows at once; the
  link display renders multi-row targets and the add-table screen configures
  them.
- **Quantity ledger in table definition** — the add-table screen exposes the
  quantity-ledger choice for a column.
- **Account tables are automatic** — the account table and its data are
  maintained automatically; the client stopped recomputing account data
  locally, and `account` is always a foreign key from now on.

## [v0.8.34] — 2026-07-27

### Added

- **Automatic accounting** — accounting setup in the add-table screen became
  automatic, and the manual accounting handlers, scripts and page loaders were
  removed as legacy.
- **Accounting period** — the add-table screen configures the accounting
  period.
- **Local timezone display** — values render in the user's local timezone,
  separate from how they are stored, with a config toggle; the forms state was
  reworked around it.
- **Currency for profile** — the add-table screen handles the profile currency.

## [v0.8.31] — 2026-07-21

### Added

- **Data menu** — a new data menu system providing structured access to table data,
  enabling per-entry data inspection, navigation, and actions directly from within
  table views. Includes data map visualization and row-level data display.
- **Print page pogressed** — the print page received three rounds of improvements:
  comprehensive layout refinements, better content rendering, and UI polish for
  document preview workflows.
- **Bottom panel redesign** — the bottom panel subsystem was significantly reworked:
  improved command line layout, status line more compact with better information
  hierarchy, and refined display for loading states and position indicators.
- **Accounting search (Tantivy)** — full-text search now includes accounting data,
  enabling search across journal entries directly from the client.
- **Ledger preview page** — a dedicated ledger preview page (`src/pages/ledger.rs`)
  for browsing journal entries and account balances with formatted display.
- **Ledger journal ID integration** — the journal ID is now part of the database
  schema and displayed in the ledger preview, providing audit trail visibility.
- **Add table rich data mapping** — the Add Table page now features a rich data
  mapping interface for configuring column data sources and relationships, with
  improved field type handling.
- **Picker fixes and defaults** — the picker overlay now correctly sets default
  selections and handles edge cases in fuzzy-search results.
- **Max-width validation** — known input types now have max-width validation
  enforced at the UI level, preventing data entry that exceeds backend limits.
- **Store login country code & timezone** — user login now persists country code
  and timezone selection, improving multi-region support.
- **Phone number display in forms** — a dedicated phone number display module
  (`src/pages/forms/phone.rs`) formats and validates phone numbers within form
  fields.

### Changed

- **Helix styling fixes** — various styling inconsistencies in the UI when using
  Helix keybinding mode were resolved, aligning appearance with user expectations.
- **Forms state extended** — the forms page state was substantially expanded to
  support the new data menu and phone display features.

---

## [v0.8.30] — 2026-07-20

### Added

- **Helix-compatible theme system** — the client now uses a runtime theme directory
  (`runtime/themes/`) compatible with Helix editor theme files. Over **200 themes**
  were ported from the Helix ecosystem, providing a vast selection of color schemes
  for the TUI. Key highlights:
  - Themes are stored as TOML files in `runtime/themes/` and loaded at startup.
  - Theme discovery and loading via `build.rs` generation.
  - Default themes: Catppuccin (all 4 variants), Gruvbox (all variants),
    Tokyo Night (4 variants), Dracula, Solarized (dark/light), Nord, Rose Pine
    (3 variants), Everforest (dark/light), and hundreds more.
- **Command bar palette** — a searchable command palette (`:`) for discovering and
  executing available commands by name, with fuzzy matching via nucleo.
- **Keymenu** — a dedicated keybinding reference menu (`src/key_menu.rs`) showing
  all registered keybindings grouped by category, accessible via a key chord.
- **Default config with timeout** — the default configuration now includes both
  timeout settings and Helix-style keybinding presets via the `keymap` option.
- **XML template support** — XML-based document template processing
  (`src/pages/print/xml.rs`) added for generating structured document output.
- **Dual visibility/non-visibility lists** — a new list system enabling dynamic
  show/hide toggling for UI elements (BREAKING CHANGE). This provides granular
  control over which fields, columns, and UI components are visible to users.
- **Mouse support** — basic mouse click support (select, scroll) added to the
  terminal UI, configurable via `config.toml`.
- **Jiff TUI updates** — continued integration of Jiff temporal types in the user
  interface, with improved datetime display and editing.
- **Add table hidden fields** — table columns of type `money` now auto-hide
  irrelevant secondary fields, reducing UI clutter.
- **Overlay paste support** — clipboard paste operations now work in overlay
  inputs (command bar, find-file palette).
- **DX improvements** — debug logger utility (`src/utils/debug_logger.rs`) for
  development-time diagnostics.
- **Registration fixes** — various fixes to the registration flow for better
  timezone and phone number handling.

### Changed

- **Project directory structure** — the `themes/` directory was moved to
  `runtime/themes/` and the config file was renamed from `config.toml` to
  `default_config.toml` to distinguish user config from default config.
- **Config storage paths** — the config storage module (`src/config/storage/`) was
  refactored to use the new `runtime/` directory layout with proper path resolution.
- **Print page extended** — XML template integration and additional state management
  for the print page.
- **Import/Export logic reworked** — the import and export page logic was
  significantly reworked for better data mapping and CSV handling.
- **Forms state expanded** — added support for visibility list integration in form
  field display.
- **Keybinding configuration** — the keybinding config system was expanded for
  better key grouping and custom binding support.
- **UI rendering updates** — numerous rendering improvements across pages, picker,
  and dialog components.

---

## [v0.8.29] — 2026-07-19

### Added

- **Jiff TUI integration** — Jiff-based temporal types are now fully integrated
  into the UI layer, providing timezone-aware datetime, date, and time editing:
  - `UserDateTime` input handling in forms with timezone conversion.
  - SQLx-Jiff interoperability via `jiff_sqlx` for database round-trips.
  - Timezone-aware display and editing in the forms page.
- **Phone number at registration** — the registration page now includes phone
  number input fields with international format validation and suggestions
  (`src/pages/register/suggestions.rs`).
- **Timezone-aware registration** — user registration captures and persists the
  user's preferred timezone, automatically populated from the client locale.
- **Currency exchange rate display** — the client now displays currency exchange
  rates from the ECB, enabling multi-currency visibility in forms and pickers.

### Changed

- **Old exchange rate system removed** — the previous exchange currencies
  implementation was fully removed, replaced by the new ECB-based system with
  improved data fetching and display.
- **Registration flow optimized** — the registration page was reworked for
  smoother timezone and phone number integration, with better state management
  and validation feedback.
- **Form runtime improved** — the forms page runtime was optimized for better
  script execution and data synchronization with the updated backend temporal
  types.
- **Picker logic updated** — picker module logic was refined for better
  cross-table reference resolution with the new temporal types.
- **i18n updates** — locale files updated with new strings for timezone, phone
  number, and exchange rate features (cs, en, sk).
- **Test suite adapted** — contract tests and integration tests updated to match
  the new temporal and registration flows.

---

## [0.8.27] — 2026-07-18

### Added

- **Currency exchange rate system** — live exchange rate data is now fetched and applied
  to monetary fields, enabling multi-currency calculations within the application.
- **Type-safe currency in scripts** — Steel scripts now enforce currency type safety,
  preventing arithmetic between mismatched currency types at the script level.

### Changed

- **Steel runtime optimized** — the embedded Steel Scheme runtime underwent significant
  optimization: the Datafusion dependency was removed from Steel's dependency tree,
  reducing compile time and binary size. Steel VM no longer manages database operations
  directly; all DB interaction is now handled on the client side and passed to scripts
  as data.
- **Money type migrated to decimal** — the `money` type was replaced with `decimal` for
  precise financial arithmetic, ensuring correct rounding behavior in all monetary
  calculations.
- **Currency system overhauled** — the previous exchange currencies implementation was
  replaced with a new currency architecture built on the decimal type, improving
  accuracy and maintainability.

---

## [0.8.26] — 2026-07-17

### Added

- **Cross-table indirect foreign key references** — the relationship system now supports
  navigating through multiple FK hops (e.g., Table A → Table B → Table C), enabling
  computed fields and pickers to reference data from indirectly related tables.
- **Multi-client setup** — the client architecture now supports multiple concurrent
  client instances, enabling side-by-side workflows and multi-profile management.
- **Picker order-by support** — picker results can now be ordered by specified columns,
  improving navigation in large datasets.
- **Client-side cache clearing for cross-table references** — when cross-table FK
  references change, the client cache is automatically invalidated to prevent stale
  data from appearing in pickers and computed fields.

### Changed

- **Currency field positioning** — in the Add Table page, currency type selection was
  moved to a more logical position in the column configuration flow.
- **Error propagation in cross-table references** — errors from indirect FK resolution
  are now properly propagated to the UI, with clear diagnostic messages.

---

## [0.8.25] — 2026-07-16

### Added

- **Picker display column selection** — the Add Table page now lets users select which
  column is used as the display label when the picker previews related rows.

### Changed

- **`get-var` removed** — the legacy `get-var` function was removed entirely, as its
  functionality is fully superseded by the `@` syntax in logic page definitions.
- **Picker entry format restored** — the picker entry display format reverted from
  `{} | ID: {}` back to the original `{}:{}` format for cleaner readability.

---

## [0.8.24] — 2026-07-16

### Added

- **Auto-recomputation fields** — fields can now be marked for automatic
  recomputation. When any of a field's dependencies change, the field's script
  automatically re-executes, keeping computed values up to date without manual
  intervention.
- **Row display column** — table definitions now include a designated display column
  used by pickers and cross-references to show human-readable row labels.

### Removed

- **Steel SQL removed** — the embedded SQL integration within Steel scripts was removed,
  simplifying the scripting layer. All data access now goes through the client's gRPC
  services and is passed to scripts as structured data.

---

## [0.8.23] — 2026-07-15

### Added

- **Mutable/immutable field mode** — table columns can now be marked as mutable
  (automatically updated by changes in other tables) or immutable (only changeable via
  direct POST/PUT operations), giving administrators fine-grained control over data
  integrity.
- **Automatic `get_var` via `@` syntax** — the logic page now automatically resolves
  `@variable` references to their corresponding values, eliminating the need for
  explicit `get_var` calls in scripts.
- **Index-based column dependency system** — column dependencies in scripts are now
  tracked by index rather than by name, improving performance and reducing ambiguity.

### Changed

- **Pane compatibility layer removed** — the backward-compatibility layer for the pane
  system was removed following the pane centralization in v0.8.22.

---

## [0.8.22] — 2026-07-13

### Added

- **Money type system** — a dedicated `money` data type was introduced for table
  columns, with proper formatting, parsing, and arithmetic support throughout the UI.
- **Money parameters in Add Table** — the Add Table page now supports configuring money
  parameters (currency, precision) per column.
- **Currency dropdown expanded** — the currency selection dropdown now includes a
  broader set of world currencies.
- **Diagnostics system** — form validation errors now display inline diagnostics,
  showing the specific field and nature of the error directly in the form editor.
- **Dynamic text wrapping** — text input fields now support configurable word wrapping,
  improving readability for long-form data entry.
- **Max-width accounting for masks** — input field width calculations now account for
  mask characters, ensuring the full masked value fits within the visible area.

### Changed

- **Pane system unified** — the pane/window-split system was centralized into a single
  component hierarchy, replacing the previous fragmented implementation. All pane types
  now share a common rendering and event-handling pipeline.
- **Top bar redesigned** — the top bar layout was updated for better information
  hierarchy, showing the active profile, table, and buffer state more clearly.
- **Border cleanup** — unnecessary borders removed from various UI elements for a
  cleaner appearance.
- **Empty-value clearing policy** — required input fields now properly clear empty
  values on blur, preventing submission of blank required fields.

### Fixed

- **Form error display** — errors in form fields are now properly rendered with visual
  indicators (border color changes, inline messages) instead of only appearing in logs.
- **Wrapping behavior** — text wrapping now correctly handles edge cases with
  multi-byte characters and narrow terminal widths.

---

## [0.8.21] — 2026-07-09

### Added

- **Form field masks** — input masks are now available for form fields, enforcing
  input format constraints (e.g., phone numbers, tax IDs) at the UI level with visual
  feedback.
- **Form entry deletion** — entries/rows can now be deleted from the forms page with
  proper confirmation and undo support.
- **Validation rule/set deletion** — validation rules and rule sets can now be deleted
  from the Add Validation page, with cascade handling for rules assigned to columns.
- **Server-side RBAC integration** — the client now uses server-enforced
  role-based access control (RBAC) to determine available actions and page access,
  rather than relying solely on client-side role checks.
- **Picker fetch cap** — the picker overlay now caps the number of fetched results,
  preventing performance degradation when browsing large tables.
- **Picker pagination** — picker results can now load more entries on demand when
  reaching the end of the current result set.

### Changed

- **Text wrapping in forms** — form text inputs now wrap text correctly within their
  allocated width, improving editing experience for long content.
- **Picker vim-style navigation** — the picker overlay now supports Vim-style `j`/`k`
  navigation for row selection in addition to arrow keys.

### Fixed

- **Picker command bar escape** — pressing `:` in the picker no longer escapes to the
  command bar; it correctly inserts the colon character into the search query.

---

## [0.8.20] — 2026-07-08

### Added

- **Documents page** — a dedicated Documents page for managing document templates and
  generated documents, fully integrated with the backend via gRPC.
- **Editable document preview** — document previews are now interactive, allowing
  in-line edits before final generation.
- **Page renaming** — print preview and document pages can be renamed within the buffer
  tab system.

### Changed

- **Backend integration for documents** — the Documents page now communicates
  correctly with the backend for template fetching, data merging, and document
  storage.
- **Preview page split** — the generic preview page was split into distinct Print
  Preview and Document Preview pages with appropriate UIs.

---

## [0.8.19] — 2026-07-06

### Added

- **Print preview page** — a dedicated print preview page shows a rendered preview of
  how the document will appear when printed or exported, with navigation controls.
- **Template-based document export** — text templates can now be populated with live
  data and exported as filled-in text files.
- **Snapshot system for documents** — document snapshots capture the state of form
  data at the time of generation, ensuring printed documents remain consistent even
  if the underlying data changes.

### Changed

- **Preview page improved** — the print preview UI was refined with proper scrolling,
  zoom indicators, and page-break visualization.

---

## [0.8.18] — 2026-07-05

### Added

- **Print page** — a new Print page for generating formatted document output, with
  support for Typst templates and configurable layouts.
- **Print page buffer integration** — the Print page is now part of the forms buffer
  system, allowing users to switch between form editing and print preview within the
  same tab group.
- **Pane movement in print pages** — pane-split navigation works within the print
  workflow, enabling comparison views.

### Changed

- **Typst template discovery** — finding Typst template files is now behind a feature
  flag, making the feature opt-in until the template system is fully stabilized.

---

## [0.8.17] — 2026-07-05

### Added

- **Buffer tab system redesigned** — the buffer/tab system was rewritten to properly
  track unsaved changes per buffer, with visual indicators (modified dot, changed
  tab color).
- **Discard-changes dialog** — navigating away from a buffer with unsaved changes now
  prompts a confirmation dialog with options to save, discard, or cancel.
- **Unsaved change highlighting** — the buffer tab and dialog buttons highlight when
  there are unsaved changes, making it clear which buffers need attention.

### Changed

- **Recalculation engine** — the automatic recalculation system now works correctly,
  updating computed fields when their dependencies change.

---

## [0.8.16] — 2026-07-03

### Added

- **Unsaved buffer tracking** — the buffer system now tracks which buffers have
  unsaved changes, with visual indicators in the tab bar.

### Changed

- **Picker navigation improved** — picker rows can now be navigated using Vim-style
  `j`/`k` bindings, and the picker no longer captures `:` for command-bar escape,
  improving the search UX.
- **Default mode for Import/Export** — the Import and Export pages now start in
  normal mode by default instead of insert mode.
- **Ctrl+C binding removed** — the default Ctrl+C keybinding was removed to prevent
  conflicts with terminal copy operations.

---

## [0.8.15] — 2026-06-29

### Added

- **Form save and revert actions** — new navigation actions for saving or reverting
  changes to the current form entry.
- **Unsaved-changes dialog** — a confirmation dialog appears when attempting to
  navigate away from a form with unsaved edits, preventing accidental data loss.
- **Forms-page-only dialog guard** — the unsaved-changes dialog is now only triggered
  on the forms page, avoiding unnecessary prompts on other pages.

---

## [0.8.14] — 2026-06-27

### Added

- **Localization system (i18n)** — a full internationalization framework was integrated
  using the Fluent localization system (`fluent-rs`). All user-facing strings are
  externalized into `.ftl` files in the `locales/` directory.
- **Multi-language translations** — initial translations were added covering the entire
  UI surface, with support for runtime locale switching.

### Changed

- **Fluent integration** — the translation pipeline uses Fluent's message formatting
  with support for plurals, gender, and variable interpolation.

---

## [0.8.13] — 2026-06-22

### Changed

- **Canvas cursor rendering simplified** — all form pages use explicit
  `render_canvas()` / `render_canvas_without_cursor()` calls branched on
  `focus_query.is_on_canvas()`, aligning with upstream `tui-canvas` cursor API changes.

---

## [v0.8.2] — 2026-06-10

### Changed

- **`steel-decimal` updated to v1.0.3** — the embedded Scheme runtime now uses the
  latest decimal arithmetic library for precise financial calculations.
- **Dependency version bumps** — upgraded several transitive dependencies to resolve
  compatibility issues; `tui-pages` dependency aligned with the latest local branch.

---

## [v0.8.1] — 2026-06-10

### Added

- **Clipboard paste support** — paste operations from the system clipboard now work
  inside the canvas form editor.
- **Export/Import page** — a dedicated page for CSV import/export of table data, with
  a preview of the parsed data before committing.

### Changed

- **Keybinding registration** — all keybindings now registered through `tui-pages`'
  central keymap schema at startup, keeping the client's in-memory keymap in sync with
  `config.toml`.
- **Add Logic workflow** — the "Add Logic" page now uses `tui-pages`' high-level API
  for form state management.
- **Form entry ordering** — add-logic entry insertion now preserves proper positional
  ordering relative to existing entries.

---

## [v0.7.5] — 2026-06-07

### Added

- **Configuration-driven keybinding registration** — `config.toml` keybindings are now
  dynamically registered with `tui-pages` at application startup, enabling user-defined
  key mappings without recompilation.
- **Mermaid architecture documentation** — the `docs/` directory now contains Mermaid
  diagram files documenting the current architecture and the planned migration roadmap.

### Changed

- **Major architectural shift: `tui-pages` adoption begins** — This release marks the
  start of a fundamental migration from the prior `tui-canvas`-centered architecture to
  the unified `tui-pages` framework. The migration encompasses:

  - **Focus management**: focus tracking and navigation now delegates to
    `tui-pages::FocusManager` via adapter types (`FocusTarget`, `FocusIntent`).
  - **Dialog system**: modal dialogs for confirmations, errors, and loading states use
    `tui-pages::DialogData`.
  - **Picker overlay**: the fuzzy-search picker is built on `tui_pages::picker` with
    `nucleo` for matching.
  - **Canvas editing**: the modal text editor (the form's core editing surface) now
    comes from `tui-pages::canvas::FormEditor`.
  - **Project restructure**: source tree reorganized — `src/navigation/router.rs`,
    `src/focus_manager/`, `src/interaction/` introduced to separate concerns.
  - **Movement & navigation**: cross-page movement routing (e.g., exiting a canvas
    field navigates to the next section) now goes through `ActionDecider` →
    `InputOrchestrator`.

### Fixed

- **Admin page focus wrap-around** — fixed a bug where the accountant role could
  tab-wrap-around into the profile selector when it should be gated.
- **Test suite updated** — existing contract tests (`tests/contracts.rs`) were adapted
  to the new `tui-pages`-based types before migration began.

---

## [v0.6.16] — 2026-06-06

### Added

- **Validation infrastructure** — three new pages for the validation subsystem:
  AddValidation, AddValidationRule, AddValidationSet, plus AddValidationRulePicker.
  Rules can be grouped into reusable sets and assigned to table columns.
- **Search/query integration** — client-side search query UI with gRPC-powered
  Tantivy-based full-text search on the backend.
- **Forms page picker** — cross-referencing picker in the form editor for linked-table
  field selection, with fuzzy matching and alias resolution.
- **Unsaved-changes indicator** — visual marker when a form has unsaved edits.
- **Picker page improvements** — table selection, column hydration, suggestion indenting
  and placement.
- **Add Logic picker** — fuzzy-search picker for selecting target columns when defining
  computed-field scripts.
- **Mask visibility** — field input masks are now continuously visible in the form UI.

### Changed

- **Picker infrastructure overhaul** — the picker system was rewritten to use `nucleo`
  v0.5.0 as the fuzzy-matching engine, replacing the prior search approach. Picker lines
  now have a single source of truth, with grayed-out suggestions and autocomplete handled
  by the canvas input.
- **Canvas crate API compatibility** — updated to work with the evolving `tui-canvas`
  library API in preparation for the `tui-pages` migration.
- **Project structure redesign** — source tree reorganized to align with the architecture
  documented in Mermaid diagrams. The `src/` layout was restructured to separate pages,
  navigation, and state concerns.
- **Add Table page redesigned** — table schema design now works with profile selection
  and a polished UI.
- **Forms data sync** — form position now auto-syncs with the underlying data on each
  navigation step.
- **Rule preview improved** — fixed preview visibility and layout for validation rules.

---

## [v0.6.7] — 2026-05-03

### Added

- **Window split support** — the workspace now supports vertical and horizontal pane
  splits (Vim-style `:sp`, `:vsp`). Each pane is a separate editor instance with
  independent cursor focus.
- **Pane abstraction** — `workspace/` module created as a standalone system managing
  `PaneId`, `PaneSession`, and `WorkspaceState`. Cursor focusing only applies to the
  active pane.
- **Validation connected to backend** — the validation system now communicates with the
  gRPC backend for rule/set storage and retrieval.
- **Picker in forms** — two picker types introduced for form fields: one for
  linked-table row selection and one for generic value suggestions.
- **Previous/next entry navigation** — proper positional navigation through table entries
  in the forms page.
- **Admin panel enhancements** — table editing and admin panel changes for broader
  profile management.
- **Terminal resize handling** — the UI now responds correctly to terminal resize events.

### Changed

- **Executor refactored** — `executor/logic.rs` restructured so the executor dispatches
  to page-specific functions rather than handling all logic inline.
- **Add Table and Add Logic pages moved** — these pages migrated into the `pages/`
  directory as standalone modules with their own state, handlers, and loaders.
- **Bottom panel and picker now use canvas input** — the bottom panel command bar and
  the picker overlay both adopted the canvas text-input engine for unified modal editing.
- **Search reimplemented** — the search system now uses `nucleo` for in-memory fuzzy
  matching instead of the prior backend-only approach.
- **Auth refactored** — authentication logic separated into dedicated module.
- **Buffer fixes** — buffer tab management now works correctly with renamed views.

---

## [v0.6.2] — 2026-04-25

### Added

- **Autocomplete suggestions** — inline suggestions in the form editor (powered by the
  canvas library) now work correctly for linked fields and script references.
- **Non-blocking save** — form save operations now run asynchronously with a visual
  progress indicator.
- **Persistent profile selection** — the selected profile is now persisted across
  sessions via the auth token storage.
- **Add Table and Add Logic separated** — distinct pages with separate logic, replacing
  the earlier combined implementation.

### Changed

- **Helix-inspired mode names** — renamed the old mode terminology to match Helix
  editor conventions (`nor`/`ins`/`sel` instead of custom names).
- **Canvas library takes over text input** — `tui-textarea` dependency removed; all text
  input is now handled by the `tui-canvas` library's modal editor.
- **Single Steel engine** — the application now uses one shared Scheme runtime instance
  instead of per-page engines, improving consistency and performance.
- **Bottom panel fixed** — command bar display and interaction fixed after the canvas
  migration.
- **Clippy linting** — the entire codebase was run through `cargo clippy` and all
  warnings resolved.

---

## [v0.6.0] — 2026-04-22

### Added

- **Steel Scheme runtime integrated into the UI** — the embedded Scheme/Lisp runtime
  (`steel-core`) now powers computed fields directly in the form editor frontend.
  Scripts attached to columns auto-execute on field value changes.
- **UI lag optimization for Steel** — script execution is now deferred and batched to
  prevent frame drops during editing.
- **Admin/NonAdmin page split** — separate page types for Admin (full profile, table,
  and column management) and NonAdmin (profile selection with limited table access)
  roles.
- **Admin admin page** — a dedicated full administrative panel within the admin flow,
  with profile/table/column browsing, picker integration, and navigation.
- **Find-file palette redesigned** — a redesigned file/table finder with better UI and
  keyboard-driven search.
- **Pane logic and focus manager enhancements** — pane-split focus management with
  proper focus tracking across split views.
- **Dialog system** — modal dialogs for confirmations, errors, and loading states,
  decoupled from page-specific logic and usable across all pages.
- **env-filter logging** — structured logging with environment-filterable output levels.

### Changed

- **Project structure obeying Mermaid architecture** — the source tree was reorganized
  to match the documented architecture: `navigation/router.rs`, `state/`, `executor/`,
  `pages/` as top-level modules. The deprecated monolithic structure was removed.
- **Decoupling of all pages** — each page type (Intro, Login, Register, Admin, Admin,
  Forms, AddTable, AddLogic) was extracted into its own directory with dedicated
  `state.rs`, `handler.rs`, `loader.rs`, and `ui.rs` modules.
- **Executor as central dispatch** — `executor/logic.rs` became the single routing point
  for all page actions, replacing ad-hoc dispatch in `ui.rs` and `event.rs`.
- **AddTable and AddLogic modernized** — both pages rebuilt with the new architecture,
  removing legacy dependency on the old monolithic system.
- **Config mode separation** — `config.toml` restructured into per-mode keybinding
  sections (`[keybindings.nor]`, `[keybindings.ins]`, `[keybindings.sel]`,
  `[keybindings.command]`) instead of a flat keymap.
- **Focus manager state mutation** — now forbidden to mutate focus state from multiple
  locations; all focus transitions go through the central `FocusManager`.

### Fixed

- **UI lag on form load** — reduced latency when loading large tables by deferring Steel
  script compilation to after the initial render.
- **Admin page navigation** — fixed return-to-intro flow, table selection, and profile
  switching.
- **Wrapping and movement** — fixed focus wrap-around issues in multi-section pages.

---

## [v0.5.16] — 2026-04-22

### Changed

- **"Amazing changes done"** — a major internal cleanup: deprecated code paths removed,
  architecture inconsistencies resolved, and the codebase prepared for the v0.6.0
  structured layout.

---

## [v0.5.15] — 2026-04-20

### Changed

- **`cargo fmt` applied project-wide** — consistent code formatting enforced across the
  entire source tree.
- **Logic extracted from executor** — page-specific logic moved out of the monolithic
  `executor/logic.rs` into dedicated page modules.

---

## [v0.5.14] — 2026-04-20

### Fixed

- **Find-file palette** — the find-file/search palette now works correctly with proper
  result rendering and selection.
- **Find-file palette redesigned** — complete UI redesign of the find-file overlay for
  better usability.

---

## [v0.5.13] — 2026-04-15

### Added

- **Inline suggestions** — autocomplete suggestions in the form editor are now working
  reliably, appearing contextually based on field type and linked-table relationships.
- **New canvas version adopted** — the form editor was migrated to use the latest
  `tui-canvas` library API, providing a more robust modal editing experience.

### Fixed

- **Suggestion stability** — fixed crashes and incorrect suggestions when navigating
  between fields.

---

## [v0.5.12] — 2026-04-12

### Changed

- **Focus manager single-source-of-truth** — focus state mutation from multiple
  locations is now strictly forbidden. All focus changes must go through the central
  `FocusManager`, eliminating a class of subtle focus-ordering bugs.

---

## [v0.5.11] — 2026-04-08

### Fixed

- **Button routing** — button actions now work correctly because the `Select` action
  routing properly resolves to the registered button handlers.

---

## [v0.5.10] — 2026-01-05

### Changed

- **Manual `fmt::Debug`/`Default` removed from `FormEditor`** — the canvas library now
  provides these implementations by default, eliminating boilerplate from the client.

---

## [v0.5.9] — 2026-01-03

### Fixed

- **Wrapping issues** — fixed focus wrap-around in multi-section pages where navigating
  past the last item would incorrectly wrap to the first item of a different section.

---

## [v0.5.8] — 2025-12-31

### Added

- **Next/previous buffer navigation** — buffer cycling (`:bn`, `:bp` equivalents) is
  now working correctly, enabling fluid tab switching.
- **Buffer GUI ported** — the buffer tab bar UI was migrated to the new system
  architecture.

---

## [v0.5.7] — 2025-12-29

### Added

- **Architecture documentation** — comprehensive documentation of the full system
  architecture, including module relationships, data flow, and focus management design.

---

## [v0.5.6c] — 2025-12-29

### Added

- **Command line fully working** — the `:` command bar now fully processes keyboard
  input, resolves commands against the registry, and dispatches the appropriate actions.

---

## [v0.5.6b] — 2025-12-28

### Added

- **Input pipeline tests** — test suite for the `InputPipeline` to verify key chord
  resolution and action dispatch.

---

## [v0.5.6] — 2025-12-28

### Changed

- **Focus manager architecture** — the application-level focus manager now holds
  overall focus state, while the canvas editor maintains its own independent focus.
  The canvas focus is reported to the focus manager rather than being managed by it.
  This two-tier focus model resolves conflicts between editor-internal movement and
  page-level navigation.

---

## [v0.5.5] — 2025-12-26

### Changed

- **Focus manager migration** — the application's focus system was rewritten around a
  dedicated `FocusManager` type. All pages now register their focusable elements with
  the manager, and navigation actions (`Next`, `Prev`, `EnterSection`) are translated
  through it.

---

## [v0.5.4] — 2025-12-25

### Changed

- **Full canvas library adoption** — the form editor now relies entirely on the
  `tui-canvas` library for rendering and input handling. The client no longer
  implements custom canvas rendering logic.
- **Mermaid diagrams added** — full visualization of the system architecture, focus
  management, and data flow using Mermaid diagrams in the `docs/` directory.

---

## [v0.5.3] — 2025-12-23

### Changed

- **Module restructuring** — code moved between modules to improve separation of
  concerns. `executor/`, `orchestrator/`, and `input_pipeline/` modules created to
  house the newly decoupled components.

---

## [v0.5.2] — 2025-12-22

### Added

- **Input DSL** — a declarative DSL for defining keybinding-to-action mappings, making
  it possible to express complex multi-key sequences and mode-dependent bindings in a
  readable format.
- **Dialog decoupling** — the dialog system was extracted from page-specific code into
  a reusable module that any page can invoke.

### Changed

- **Admin panel decoupled** — the admin page movement and rendering logic was separated
  from the main event loop.
- **Register page decoupled** — registration now uses the same decoupled architecture
  as login.

### Fixed

- **Admin panel table selection bug** — introduced and subsequently fixed: table
  selection in the admin panel was broken during the decoupling work.

---

## [v0.5.1] — 2025-11-22

### Added

- **Find-table palette restored** — the table-finding overlay was re-implemented and
  now correctly fetches and displays available tables from the backend.

---

## [v0.5.0 and earlier] — 2025-02-22 to 2025-11-22

Over 620 commits from initial project creation through v0.5.0. Key milestones:

### 2025-02 — Project Inception

- **Initial project scaffolding** — created from a monorepo workspace with a split
  client/server structure (`799e417`, `abd0251`).
- **First TUI rendering** — basic Ratatui-based terminal interface with Vim-like cursor
  movement in read-only mode (`672845c`, `ac5b2ec`).
- **Edit mode foundation** — `a` and `i` commands to enter insert/edit mode from
  read-only mode (`2249ddf`, `0cda317`).

### 2025-03 — Architecture Foundation

- **Project structure redesign** — `src/` reorganized into logical modules with state
  separated from UI (`1f7d83d`, `74bc87e`).
- **Config system by mode** — `config.toml` split into per-mode sections (read-only,
  edit, command) with proper TOML parsing (`f1f39f3`, `e6d4f90`).
- **Event handling split** — monolithic `event.rs` broken into mode-specific handlers
  (`c3200eb`, `877ad9a`, `9206120`).
- **Admin panel created** — first version of the admin dashboard with profile tree,
  sidebar, and centered form layout (`6c48aa0`, `4ff4f00`, `1b008b2`).
- **Sidebar introduced** — profile tree sidebar using Ratatui widgets (`698cb29`,
  `05576bd`).
- **Terminal abstraction** — `terminal.rs` module created to encapsulate raw-mode
  handling, cleanup, and cursor management (`3562ee8`, `cb5a2e5`).
- **Steel Scheme integration** — computed-field scripting via `steel-core` runtime
  introduced (`4fe67f6`).

### 2025-08 — Page Decoupling

- **Router implementation** — centralized routing system mapping page types to their
  handlers (`11ef456`, `ba1e123`, `32a7c9b`).
- **Forms page separated** — the core form editor extracted into its own module with
  dedicated state and event handling (`e5224e4`, `2e07df2`).
- **Pages directory created** — Login, Register, Intro, Admin all moved into `pages/`
  as self-contained modules (`d0ee275`, `f420dd2`, `21ab4c5`, `8529811`).
- **Search gRPC client** — dedicated search service client created (`12d4ee0`,
  `8d7bb0b`).
- **Bottom panel as module** — command bar, status line, and find-file palette
  consolidated into `bottom_panel/` (`599ec84`, `44a151e`).
- **Auth pages working** — login and register forms sending data to the backend
  successfully via gRPC (`77184e2`, `b6a409b`).
- **Buffer/tab system** — multi-form buffer management with tab bar (`04daa02`,
  `ca236a8`).
- **Role-based views** — Admin, Moderator, Accountant, Viewer roles with different
  page access (`bb013d8`).
- **Add Table and Add Logic pages** — table schema design and computed-field script
  authoring pages created (`0c95e90`, `ec59920`, `c09cb76`).
- **Canvas library adoption** — forms, login, and other pages migrated from raw
  Ratatui rendering to the `tui-canvas` modal editing library (`2184d6a`, `dcc7e70`,
  `b9dc105`).

### 2025-09 — Feature Completion

- **Space-key command sequences** — multi-key sequences using the space bar as a leader
  key (`52eb9b7`, `564c782`).
- **gRPC connection reuse** — persistent gRPC connections instead of recreating per
  request, fixing performance issues (`e014bfe`).
- **Button system improvements** — buttons in Intro, Add Table, Add Logic pages now
  properly wired to actions (`bd1d22c`, `b5d247f`).
- **Validation prototype** — first validation infrastructure for form fields
  (`a15f58b`).

### 2025-10 — Consolidation

- **Crate restructuring** — client crate flattened to repo root (`c1839bd`).

### 2025-11 — Release Preparation

- **Find palette restored** — table finding and search functionality fully operational
  (`c0acf0a`, `615c317`).

---

## About This Repository

**kompress/client** is a terminal-based (TUI) accounting and bookkeeping client written
in Rust. It connects to a gRPC backend server and provides a keyboard-driven, modal
editing interface for managing structured financial records.

### Domain Model

- **Profiles** — top-level organizational units (e.g., accounting years, company entities).
- **Tables** — data tables within a profile, each with a typed schema (columns, primary
  keys, foreign key relationships via `_id` convention).
- **Entries / Rows** — individual records navigated by positional index within a table.
- **Validation Rules** — field-level constraints organized into reusable sets, attached
  to table columns.
- **Logic / Scripts** — computed fields powered by **Steel** (an embedded Scheme/Lisp
  dialect via `steel-core` v0.8.2) that auto-calculate values based on other fields and
  cross-table references.
- **Users & Roles** — four access tiers: Admin, Moderator, Accountant, Viewer.

### Key Workflows

1. **Intro → Login/Register → Dashboard** (Admin or Non-Admin depending on role)
2. **Form-based data entry** — spreadsheet-like modal editor with Vim/Helix/Emacs
   keybinding presets
3. **Table schema designer** — define columns, types, and link relationships
4. **Script authoring** — attach Scheme scripts to columns for computed fields
5. **Validation management** — create and assign validation rules/sets
6. **Import/Export** — CSV data transfer with preview
7. **Picker-based cross-referencing** — fuzzy-search linked records via overlay

### Technology Stack

| Component | Technology |
|-----------|-----------|
| Language | Rust (edition 2021, workspace-managed) |
| TUI Framework | `ratatui` + `crossterm` |
| Custom UI Library | [`tui-pages`](https://crates.io/crates/tui-pages) (v0.8.5) |
| Backend Protocol | gRPC via `tonic` (0.14.6) with Protobuf types from sibling `common` crate |
| Scripting Runtime | `steel-core` (0.8.2) + `steel-decimal` (1.0.3) |
| Async Runtime | `tokio` (1.52.3, full features) |
| Configuration | TOML (`config.toml`) with unified keybinding schema |
| Fuzzy Matching | `nucleo` (0.5.0) |
| Logging | `tracing` / `tracing-subscriber` with `env-filter` |
| Testing | `rstest`, `tokio-test`, contract-testing pattern |

### Project Structure

```
├── src/
│   ├── main.rs              # Entry point, tracing, env loading
│   ├── lib.rs               # Library root, re-exports run_ui()
│   ├── ui/                  # Terminal init, event loop, rendering
│   ├── tui/                 # Low-level terminal abstraction (crossterm)
│   ├── state/               # Global state (AppState, AuthState, UiState)
│   ├── interaction/         # Input pipeline bridge to tui-pages
│   ├── executor/            # Action execution engine (~2000 lines)
│   ├── focus_manager/       # Focus adapter (app → tui-pages)
│   ├── navigation/          # Router & coordinator (Page enum, 14 variants)
│   ├── pages/               # Page definitions (intro, login, register, admin,
│   │                         forms, add_table, add_logic, add_validation, etc.)
│   ├── services/            # gRPC clients (6 service connections)
│   ├── config/              # TOML config parsing, theme definitions
│   ├── buffer/              # Vim-like buffer/tab management
│   ├── picker/              # Picker overlay specialization
│   ├── sidebar/             # Profile tree sidebar
│   ├── command_palette/     # Keybinding search overlay
│   ├── steel/               # Steel Scheme runtime adapter
│   ├── search/              # gRPC search integration
│   ├── dialog/              # Modal dialog system
│   ├── bottom_panel/        # Command bar, find-file palette, status line
│   ├── workspace/           # Pane/split management
│   ├── modes/               # Mode stack handler (General, Command, etc.)
│   └── components/          # Shared UI components
├── tests/
│   └── contracts.rs         # Contract tests (buffer, executor, focus,
│                             interaction, navigation, state)
├── docs/
│   └── *.mermaids           # Architecture diagrams (Mermaid format)
├── config.toml              # User-facing configuration
└── Cargo.toml               # Crate manifest
```

### Architecture Evolution

The project has undergone three major architectural phases:

1. **Monolithic phase** (Feb–Aug 2025) — everything lived in `main.rs`/`lib.rs` with
   ad-hoc event handling, a hand-rolled input pipeline, and direct Ratatui rendering.

2. **Decoupled page phase** (Aug 2025–May 2026) — pages were extracted into individual
   modules with dedicated state, handlers, and loaders. A `FocusManager`,
   `InputPipeline`, and `CommandResolver` were developed in-house. The `tui-canvas`
   library was adopted for modal editing.

3. **`tui-pages` unification** (May 2026–present) — all generic primitives (input
   pipeline, focus manager, dialog system, canvas editor) were consolidated into the
   `tui-pages` crate. The client now owns only domain-specific page state, app actions,
   and backend effects. See `docs/05-migration-roadmap.mermaids` for the ongoing
   strategy.

### Compile-time Features

- `validation` (default) — enables field validation in forms.
- `ui-debug` — enables an on-screen debug overlay with FPS and log messages, plus a
  file logger to `/tmp/kompress_debug.log`.

### Changelog maintanance

Up to v0.8.2 the changelog is fully AI generated(by DeepSeek)

### Credits

Developed by [Priec](mailto:priec@priec.net).
