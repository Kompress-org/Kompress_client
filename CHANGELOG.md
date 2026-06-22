# Changelog

All notable changes to the **komp_ac client** — a terminal-based (TUI) accounting and
bookkeeping application — are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.8.13] — 2026-06-22

### Changed

- **Canvas cursor rendering simplified** — all form pages (`add_logic`, `add_table`,
  `add_validation_rule`, `add_validation_set`, `import`, `export`, `login`, `register`)
  now use explicit `render_canvas()` / `render_canvas_without_cursor()` calls branched on
  `focus_query.is_on_canvas()` instead of `render_canvas_with_options()` with
  `CanvasDisplayOptions`. This aligns with the upstream tui-canvas v0.8.12 removal of
  the `draw_cursor` builder toggle and tui-pages v0.8.12 making render functions default
  to cursorless rendering.

---

## [Unreleased] — 2026-06-19

### Added

- **Catppuccin theme family** — four Catppuccin themes (Latte, Frappe, Macchiato, Mocha)
  added as self-contained `.toml` theme files in `themes/`, parsed via `tui-pages`'
  Helix-compatible theme engine.
- **Gruvbox theme** — added the Gruvbox color scheme as a bundled theme file
  (`themes/gruvbox.toml`).
- **Runtime theme switching** — themes can now be changed at runtime via the `:theme
  <name>` command (e.g., `:theme gruvbox`, `:theme catppuccin_mocha`). The command bar
  prints a confirmation or error message on the status line after switching.
- **Command palette overlay** — a searchable keybinding reference is now available as a
  modal overlay, listing all registered keybindings grouped by mode.
- **Multi-table selection** in the Admin page — admins can now browse and select across
  multiple tables from a unified picker interface.
- **Adaptive button layout** — the admin page now renders buttons in two structured rows
  using proper bordered button widgets, preventing overflow and improving visual
  hierarchy.

### Changed

- **Theme architecture redesigned** — the client `Theme` struct was rewritten around
  `tui_pages::Theme` and `tui_pages::ThemeStyles`, replacing the previous flat `Color`
  fields (`bg`, `fg`, `accent`, `highlight`, etc.) with semantic `Style` fields
  (`app_bg`, `text`, `selection`, `active_item`, `warning`, `error`, `success`, etc.).
  All components now use these semantic styles directly, eliminating ad-hoc
  `Style::default().fg(theme.highlight)` patterns throughout the codebase.
- **Button system unified** — a single `render_button()` function in
  `src/components/common/button.rs` now handles all button rendering across the
  application. Focused buttons pick up the `active_item` accent color with
  `Modifier::BOLD`. All pages (admin, intro, login, register, add_table, add_logic,
  add_validation, import, export) and the dialog system use this unified style.
- **Dialog button integration** — dialogs now render via
  `tui_pages::render_dialog_with_button_renderer()`, passing the client's
  `render_button()` so dialog buttons match the application's unified button style.
  The `DialogTheme` is now derived from `tui_pages::ThemeStyles`.
- **Canvas theme delegation** — removed the client's custom `impl CanvasTheme for Theme`.
  All `render_canvas()` calls now pass `&DefaultCanvasTheme`, deferring cursor/selection
  colors to `tui-canvas`'s built-in defaults. The client no longer overrides canvas
  styling per the user theme selection.
- **Input ownership migrated to `tui-pages`** — the input pipeline (`InputPipeline`,
  `CommandResolver`, `FocusManager`) is now fully owned by the `tui-pages` crate
  (v0.8.10). The client-side `focus_manager/` module was reduced to a thin adapter
  layer.
- **Editor mode resolution deduplicated** — `editor_key_mode` / `get_editor_mode` and
  `accepts_text_input` were duplicated across `event.rs` and `logic.rs` with identical
  page-matching logic. They now share a single `current_editor_mode()` function and
  delegate canvas-mode checks to `tui_pages::canvas::accepts_text_input()` and
  `modes_for_app_mode()` instead of manual `AppMode` → `KeyMode` mappings.
- **Config system simplified** — removed redundant configuration fields; the client now
  uses `tui-pages`' built-in alias system for mapping functions to keybindings of other
  functions.
- **Escape command aliasing** — all `Esc`-related commands are now properly routed
  through `tui-pages`' alias mechanism, eliminating a class of focus-ordering bugs.
- **Dependency path updated** — switched from a local path dependency for `tui-pages` to
  the published crate on `crates.io`, with version bumped from `0.8.5` to `0.8.10`.
- **Picker overlay** redesigned to use a single-pane layout for improved focus flow.

### Removed

- **Legacy focus manager wrapper** — the redundant client-side focus manager that only
  delegated to `tui-pages` was removed. The client now uses
  `tui_pages::FocusIntent<OverlayKind, OverlayPayload>` directly, eliminating an
  unnecessary abstraction layer.

### Fixed

- **Status bar rendering** — the status line now correctly renders with
  `theme.statusline` background styling, fixing a display issue where the bar could
  appear unstyled.
- **Unsafe data range access** — fixed an out-of-bounds panic when accessing field data
  ranges on edge-case table schemas.
- **Parse error on plus sign** — removed an extraneous `+` character that caused a TOML
  parse error in the config binding definitions.
- **Diff indicator logic** — the `[+]` change-marker now only appears when values have
  actually changed, not when re-saving identical values.

---

## [0.8.12] — 2026-06-22

### Added

- **Terminal-agnostic cursor management** — terminal cursor behavior is now centralized in
  `run_ui()` with context-aware styles: Active block cursor for picker and find-file
  palette overlays, invisible cursor when canvas is focused (canvas renders its own
  cursor cell), and underscore cursor when command bar is focused.
- **Canvas cursor ownership control** — all form pages (forms, add_table,
  add_validation_rule, add_validation_set, add_logic, import, export, login, register)
  now use `render_canvas_with_options()` with `draw_cursor: focus_query.is_on_canvas()`,
  so the canvas renders its own cursor cell inline only when focused.
- **Per-widget cursor styles** — `TextArea`, `TextInput`, and `CommandLine` widgets now
  receive `cursor_styles(normal, insert, select)` from the application theme for
  consistent mode-aware cursor coloring.
- **Dialog button with purpose-aware styling** — `render_dialog_button()` respects the
  dialog's `DialogPurposeClass` (error/success/neutral), using the dialog theme's border
  colors while keeping the application's unified button shape and label styling.
- **Shared table/object picker module** — extracted admin object picker logic from
  `src/pages/admin/admin/picker.rs` into a new shared `src/picker/object.rs` module
  (1036 lines), making admin table/profile/column/script search reusable across pages.
- **Picker command query parsing** — `src/picker/query.rs` re-exports
  `tui_pages::picker::PickerCommandQuery` and its companion types, replacing ad-hoc
  `split_whitespace()` scope detection with structured `has_command()`, `tokens()`, and
  `ends_with_whitespace()` methods on parsed picker queries.
- **Dynamic form input width** — form editor input widths now adapt to available screen
  space instead of using a fixed width.

### Changed

- **Picker query parsing refactored** — all add-logic picker query handling
  (`has_kind_scope`, `has_table_scope`, `has_via_scope`, `table_scope_value`,
  `completed_reference_column_query_value`) migrated from raw `split_whitespace()` to
  structured `parse_add_logic_picker_command_query()`.
- **Admin picker code deduplicated** — `build_admin_picker()` and
  `build_admin_picker_for_profile()` moved from `src/pages/admin/admin/picker.rs` into
  `src/picker/object.rs`, reducing the admin picker file by ~925 lines. All call sites
  in executor and picker logic updated to use `crate::picker::object::` paths.
- **Picker entry display format** — entry labels no longer include a literal `| ID:`
  prefix; the separator is now just `:`.
- **Dialog rendering** now uses `render_dialog_error_with_button_renderer()` /
  `render_dialog_success_with_button_renderer()` based on `DialogPurposeClass`, so error
  dialogs render with red accent and success dialogs with green accent.
- `tui-pages` dependency bumped from `0.8.10` to `0.8.11`.

### Fixed

- **Terminal cursor consistency** — cursor visibility no longer depends on terminal
  block-cursor reversal behavior; canvas widgets draw their own cursor cells inline,
  and the terminal cursor is hidden or shown as underscore based on focus context.
- **Command bar cursor** — when the command bar is focused, the terminal cursor now
  correctly shows as underscore instead of being hidden.
- Picker autocomplete scope detection no longer incorrectly matches substrings (e.g.,
  `%kind` no longer matches `%kindergarten`).
- Picker autocomplete correctly handles multi-scope queries with trailing whitespace.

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

**komp_ac/client** is a terminal-based (TUI) accounting and bookkeeping client written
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
  file logger to `/tmp/komp_ac_debug.log`.

### Changelog maintanance

Up to v0.8.2 the changelog is fully AI generated(by DeepSeek)

### Credits

Developed by [Priec](mailto:priec@priec.net).
