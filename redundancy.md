# Redundancy Analysis — kompress client

> This document catalogs functions, modules, and patterns in the client crate that — in my opinion — are redundant abstractions: dead code, thin wrappers, duplicated logic, single-use helpers, and unnecessary indirection layers. Read-only analysis from 2026-07-05.

---

## 1. Dead Code (0 call sites in `src/`)

| Item | File | Notes |
|---|---|---|
| `switch_buffer` | `src/buffer/functions.rs:28` | Free function, 0 call sites. The coordinator has its own `switch_buffer` with similar logic. Looks like an orphaned leftover from a refactor. |
| `filter_user_columns` | `src/utils/columns.rs:10` | 0 call sites. Just calls `is_system_column` in a filter — inline is trivial. |
| **Entire `utils/navigation.rs`** | `src/utils/navigation.rs:4-32` | `NavDir` enum + `move_focus` function — zero call sites across the whole codebase. The enum is not even exported from `utils/mod.rs`. |
| **Entire `fullscreen_pane/`** | `src/fullscreen_pane/` | 3 files (mod.rs, state.rs, ui.rs) with 0 call sites. `FullscreenPaneState` (`new`, `with_items`, `selected`, `select`, `move_up`, `move_down`) and `render_fullscreen_pane` — all dead. Module is still declared in `lib.rs`. |
| **Entire `editor_viewport.rs`** | `src/components/common/editor_viewport.rs` | `render_editor_viewport` — 0 call sites. Also contains a `clipped_value` helper only used within the same file. |

---

## 2. Async Boilerplate Duplication (~80% identical)

### `src/ui/handlers/async_results.rs` — 7 functions with the same skeleton

Every function follows this exact pattern:
```rust
pub fn process_<something>_result(
    receiver: &mut mpsc::Receiver<...>,
    router: &mut Router,
    app_state: &mut AppState,
    orchestrator: &mut ClientFocusManager,
) -> bool {
    match receiver.try_recv() {
        Ok(result) => {
            hide_dialog(orchestrator);
            match result {
                Ok(ref success_message) => {
                    show_dialog(orchestrator, &tr!("dialog-save-success-title"),
                        success_message, vec![tr!("common-ok")], DialogPurpose::<Variant>);
                    if let Page::<Something>(page) = &mut router.current {
                        page.set_has_unsaved_changes(false);
                        page.sync_editor_from_state();
                    }
                }
                Err(e) => {
                    // show error dialog
                }
            }
            true
        }
        Err(mpsc::error::TryRecvError::Empty) => false,
        Err(mpsc::error::TryRecvError::Disconnected) => { error!(...); false }
    }
}
```

| Function | Lines | Unique logic | Shared boilerplate |
|---|---|---|---|
| `process_login_result` (line16) | 25 | Calls `login::handle_login_result` + `grpc_client.set_auth_token` | ~80% |
| `process_register_result` (line42) | 22 | Calls `register::handle_registration_result` | ~85% |
| `process_save_table_result` (line65) | 44 | `page.set_has_unsaved_changes(false)` + `sync_editor_from_state()` on `AddTable` | ~75% |
| `process_save_logic_result` (line110) | 37 | Same on `AddLogic` | ~75% |
| `process_save_validation_result` (line148) | 51 | Same on `AddValidation` / `AddValidationRule` / `AddValidationSet` | ~70% |
| `process_form_save_result` (line200) | 33 | Calls `app_state.forms_runtime.finish_job()` + `apply_async_save_result` | ~65% |
| `process_import_result` (line234) | 52 | Updates import state + page state from `ImportResult` | ~60% |

**Verification**: The `try_recv` → `Ok/Empty/Disconnected` match + `hide_dialog`/`show_dialog` calls are identical in all 7 functions. This is an open invitation for a helper function like:
```rust
fn process_async_result<T>(
    receiver: &mut mpsc::Receiver<T>,
    handler: impl FnOnce(T, ...) -> bool,
) -> bool { ... }
```

---

## 3. Duplicated Rendering Logic

### `src/components/common/autocomplete.rs` — Two nearly identical renderers

| Function | Line | Purpose |
|---|---|---|
| `render_autocomplete_dropdown` | 15 | Renders `&[String]` suggestions |
| `render_hit_autocomplete_dropdown` | 72 | Renders `&[Hit]` suggestions |

~60% identical code between the two: same dropdown positioning logic, same block/border construction, same list rendering with `List` widget, same `ListState` management. The only difference is the item data type — both end up rendering `ListItem` strings. Could be unified with a generic or shared helper.

### `src/bottom_panel/` — Every render function has 1 call site

Every function in `layout.rs`, `command_line.rs`, `status_line.rs`, `find_file_palette.rs` is called exactly once from the render pipeline (each called from `layout.rs` or `render.rs`). This is expected for a render tree — not redundant per se, but worth noting the module is heavily fragmented for what it does.

---

## 4. Thin Wrappers

| Function | File | Delegates to | Call sites | Issue |
|---|---|---|---|---|
| `save_selected_profile` | `src/config/storage/storage.rs:64` | `load_auth_data` + mutate + `save_auth_data` | 0 (only called from `persist_selected_profile_for_auth:85`) | Single-use private-helper exposed as pub. The only external-facing function is `persist_selected_profile_for_auth:74` which wraps it with version check. |
| `filter_user_columns` | `src/utils/columns.rs:10` | Calls `is_system_column` in a `.filter()` | 0 | Dead code. But even if alive — it's just `all_columns.into_iter().filter(\|col\| !is_system_column(col)).collect()`, which is 3 lines that every caller could inline. |

---

## 5. Single-Use Functions (1 call site in production)

Whether these are redundant depends on the likelihood of future reuse. I've listed the ones where the abstraction feels thin enough that the "why a separate function?" question is fair.

| Function | File | Lines | Why separate? |
|---|---|---|---|
| `convert_and_validate_data` | `src/utils/data_converter.rs:7` | ??? | Called 1x from forms logic |
| `show_loading_dialog` | `src/dialog/functions.rs:17` | 4 | Called 1x in page_loaders |
| `update_dialog` | `src/dialog/functions.rs:21` | 17 | Called 1x in page_loaders |
| `render_sidebar` | `src/sidebar/ui.rs:34` | ??? | Called 1x in render |
| `calculate_sidebar_layout` | `src/sidebar/ui.rs:19` | ??? | Called 1x in render |
| `render_command_line` | `src/bottom_panel/command_line.rs:12` | ??? | Called 1x from layout |
| `render_status_line` | `src/bottom_panel/status_line.rs:74` | ??? | Called 1x from layout |
| `CommandHandler::command_execute` | `src/bottom_panel/handler.rs:18` | ??? | Called 1x from executor |
| `build_picker` | `src/command_palette/keybindings.rs:10` | 78 | Called 1x from executor |
| `selected_action` | `src/command_palette/keybindings.rs:88` | ??? | Called 1x from executor |
| `delete_auth_data` | `src/config/storage/storage.rs:122` | ??? | Called 1x from logout |
| `set_language` | `src/i18n/mod.rs:46` | 8 | Called 1x at startup |
| `SearchGrpc::new` | `src/search/grpc.rs:16` | 6 | Called 1x during init |

---

## 6. Module Re-export Indirection

### Wildcard re-exports

These `mod.rs` files use `pub use submodule::*;` — flattening the module hierarchy so that internal functions become visible at the parent level. This makes it harder to tell where a function actually lives.

| File | What it re-exports with `*` |
|---|---|
| `src/services/mod.rs` | `auth::*`, `grpc_client::*`, `ui_service::*` |
| `src/utils/mod.rs` | `columns::*`, `data_converter::*`, `debug_logger::*` (notably **NOT** `navigation::*` — making `move_focus`/`NavDir` inaccessible despite being `pub`) |
| `src/modes/mod.rs` | `general::*`, `handlers::*` |
| `src/ui/mod.rs` | `handlers::*` |
| `src/tui/mod.rs` | `functions::*` |
| `src/components/mod.rs` | `common::*`, `rule_preview::*`, `utils::*` |
| `src/buffer/mod.rs` | `functions::*` |
| `src/ui/handlers.rs` | `context::*` |

### `src/utils/mod.rs` inconsistency

```rust
pub mod columns;      // available via crate::utils::columns::is_system_column
pub mod data_converter;
pub mod debug_logger;
pub mod navigation;   // available only via crate::utils::navigation::NavDir
                      // (NOT re-exported with *)

pub use columns::*;       // also available at crate::utils::is_system_column
pub use data_converter::*;
pub use debug_logger::*;
// navigation::* is NOT re-exported
```

`NavDir` and `move_focus` are `pub` in `navigation.rs` but never re-exported — and also never called anywhere (dead code). The inconsistency suggests this module was started, declared in `lib.rs`, but never finished.

### The navigation/ module exposes internal functions publicly

`src/navigation/coordinator.rs` has many `fn` (private) methods — `navigate_to`, `switch_buffer`, `close_buffer`, `sync_router_to_view`, `router_to_view`, `get_focus_targets_for_view` — that are only called within the `navigate` method. They're private so not an API issue, but they represent the same pattern as `async_results.rs`: internal decomposition into tiny single-call-site methods.

---

## 7. Page Wizard Pattern — Structural Redundancy

6 page wizard modules follow the exact same file structure:

```
pages/add_logic/            pages/add_table/            pages/add_validation/
  data.rs                     data.rs                     data.rs
  loader.rs                   loader.rs                   loader.rs
  logic.rs                    logic.rs                    logic.rs
  mod.rs                      mod.rs                      mod.rs
  state.rs                    state.rs                    state.rs
  ui.rs                       ui.rs                       ui.rs

pages/add_validation_set/   pages/add_validation_rule/  pages/import_export/export/
  data.rs                     data.rs                     data.rs
  loader.rs                   logic.rs                    loader.rs
  logic.rs                    mod.rs                      logic.rs
  mod.rs                      state.rs                    mod.rs
  state.rs                    ui.rs                       state.rs
  ui.rs                                                   ui.rs
```

This is the standard "screen" pattern in a frontend framework — it's not _incorrect_, but it's worth noting that:
- `add_validation_rule` doesn't have a `loader.rs` (while others do) — inconsistent
- The `mod.rs` in each just does `pub mod` + `pub use` of the main function — predictable boilerplate
- Every wizard implements `sync_editor_from_state()` + `set_has_unsaved_changes()` + `load()` — could this be a trait?

Not flagged as _dead_ redundancy, but as potential for a macro or shared trait.

---

## 8. Inconsistent `mod.rs` vs `handlers.rs` Pattern

Unlike the server, the client doesn't use `handlers.rs` re-export files the same way. Instead, the pattern is:
- `ui/handlers/mod.rs` + `ui/handlers.rs` (both exist — `handlers.rs` re-exports from the `handlers/` directory)
- `modes/handlers/mod.rs` + `modes/handlers.rs` (same pattern)

The double-level (`mod.rs` + `handlers.rs`) is somewhat redundant — the actual handler implementations live one directory deeper and could be declared directly in `handlers.rs` without the `mod.rs` wrapper.

---

## Summary of Recommendations

| # | Issue | Severity |
|---|---|---|
| 1 | `fullscreen_pane/` — entire module dead (3 files, ~80 lines) | High |
| 2 | `async_results.rs` — 7 functions with 80% identical boilerplate | Medium |
| 3 | `utils/navigation.rs` — entire file dead (NavDir + move_focus) | Medium |
| 4 | `buffer/functions.rs:switch_buffer` — dead, replaced by coordinator | Medium |
| 5 | `components/common/editor_viewport.rs` — dead | Low |
| 6 | `utils/columns.rs:filter_user_columns` — dead | Low |
| 7 | `autocomplete.rs` — two nearly identical renderers (60% overlap) | Low |
| 8 | `utils/mod.rs` — inconsistent re-exports (skips `navigation`) | Aesthetic |
| 9 | `pages/` wizard pattern — `sync_editor_from_state()` + `set_has_unsaved_changes()` duplicated across 6+ files | Aesthetic |
| 10 | Wildcard re-exports in 7 `mod.rs` files | Convention |

---

## Method

All call site counts were computed using `ripgrep` on the `src/` directory (not `tests/`, `locales/`, `themes/`), excluding the definition line itself. 1657 function definitions were enumerated across the codebase; analysis focused on specific modules and patterns identified as likely sources of redundancy.
