# TODO2.md - Codebase Review Against New Architecture Schema

This document identifies areas of the codebase that do not fully conform to the new architecture described in the mermaid schemas.

---

## Schema Reference (docs/new_system/*.mermaid)

1. **action_decider.mermaid** - ActionDecider routes to: PageLogic, CanvasLogic, GlobalLogic, Type, Wait, Unresolved
2. **executor.mermaid** - ActionExecutor routes to: route_canvas, route_page, route_global, route_type
3. **focus_manager.mermaid** - Pages implement Focusable, register_targets on init
4. **input_orchestrator.mermaid** - InputOrchestrator checks CommandExecute, intercepts via CommandPipeline
5. **navigation_coordinator.mermaid** - Single sync point for Buffer + Router + FocusManager

---

## Findings

### 1. [EXECUTOR] Page branching in route_* functions

**File:** `src/executor/logic.rs`

The schema expects clean separation where `route_page()` handles all pages uniformly. Currently, pages are matched explicitly:

**route_canvas()** (lines 257-277):
```rust
match &mut router.current {
    Page::Login(p) => handle_editor(&mut p.editor, &canvas_act),
    Page::Register(p) => handle_editor(&mut p.editor, &canvas_act),
    Page::AddTable2(p) => handle_editor(&mut p.editor, &canvas_act),
    Page::AddLogic(p) => { /* special case for script preview */ },
    Page::Form(path) => { /* special case for Form */ },
    _ => None,
}
```

**route_page()** (lines 298-427) - explicit match for every page

**route_type()** (lines 521-597) - explicit match for Login, Register, AddTable2, AddLogic, Form

**route_global()** (lines 820-826) - NonAdmin-specific Escape handling:
```rust
KeybindDefaults::Escape => {
    if let Page::NonAdmin(non_admin_state) = &router.current {
        state.selected_profile = non_admin_state
            .selected_profile_index
            .and_then(|index| non_admin_state.profiles.get(index).cloned());
        return Some(AppAction::CloseCurrentBuffer);
    }
    // ...
}
```

**Suggested fix:** Pages should implement a trait (e.g., `ActionHandler2`) that returns action results, eliminating the `match &mut router.current` pattern. This would make executor a pure router.

---

### 2. [EXECUTOR] NonAdmin state sync leak

**File:** `src/executor/logic.rs:379-394`

```rust
Page::NonAdmin(page) => {
    let previous_selection = page.selected_profile_index;
    let result = page.handle_action(/* ... */);

    if page.selected_profile_index != previous_selection {
        state.selected_profile = page
            .selected_profile_index
            .and_then(|index| page.profiles.get(index).cloned());
    }
    result
}
```

The executor manually syncs `state.selected_profile` from `NonAdmin` page state. This violates the single responsibility principle.

**Suggested fix:** The page should expose a method that returns "pending profile change", and the coordinator/apply_action handles the sync.

---

### 3. [NAVIGATION] Incomplete Page enum coverage

**File:** `src/navigation/coordinator.rs:248-263`

`get_focus_targets_for_view()` covers most pages:
```rust
fn get_focus_targets_for_view(router: &Router) -> Vec<FocusTarget> {
    match &router.current {
        Page::Intro(state) => state.focus_targets(),
        Page::Login(state) => state.focus_targets(),
        Page::Register(state) => state.focus_targets(),
        Page::Admin(state) => state.focus_targets(),
        Page::NonAdmin(state) => state.focus_targets(),
        Page::AddLogic(state) => state.focus_targets(),
        Page::AddTable2(state) => state.focus_targets(),
        // Note: Form returns vec![] - handled separately via loader.rs
    }
}
```

**Missing:** The schema shows `LoginPage`, `FormPage`, `AdminPage` loaders. Form pages are noted as handled separately, but NonAdmin has no explicit mention.

**Consider:** Adding NonAdmin to the Focusable consumers in schema or documenting why it's handled differently.

---

### 4. [FOCUS MANAGER] Missing Focusable for NonAdmin

**File:** `src/pages/admin/main/state.rs`

All other pages implement `Focusable`:
- `IntroState`
- `LoginFormState`
- `RegisterFormState`
- `AdminState`
- `AddLogic2State`
- `AddTable2State`
- `FormState`

**NonAdmin** (via `NonAdminState`) does NOT implement `Focusable`.

**Suggested fix:** Implement `Focusable` for `NonAdminState` and ensure `get_focus_targets_for_view()` is called for NonAdmin.

---

### 5. [EXECUTOR] Duplicate button/keybind routing in route_global

**File:** `src/executor/logic.rs:785-820`

```rust
KeybindDefaults::Select => {
    let current_focus = orchestrator.focus().current();

    if let Some(FocusTarget::Button(_)) = current_focus {
        return Self::route_page(/* ... */);  // Re-entrant call!
    }
    // ...
}
```

When Select is pressed and a button is focused, `route_global` re-enters `route_page`. This is a workaround for the Page match not being the single dispatch point.

**Schema mismatch:** According to the executor schema, button handling should be in `route_page` only, not re-entered from `route_global`.

---

### 6. [BUFFER] Duplicate sanitize_for_role calls

**File:** `src/executor/logic.rs:193-221`

```rust
AppAction::CloseCurrentBuffer => {
    buffer.sanitize_for_role(role);  // BEFORE
    let (_, focus_intent) = NavigationCoordinator::navigate(/* ... */);
    buffer.sanitize_for_role(role);  // AFTER (redundant)
    // ...
}
```

The `NavigationCoordinator` should own the sanitize logic, but currently it's called before AND after.

**Note:** This pattern repeats for `NextBuffer`, `PreviousBuffer`, `OpenAddTable2`, `OpenAddLogic2`.

---

### 7. [FORMS] Old Vec<AppAction> API

**File:** `src/executor/logic.rs:396-424`

```rust
Page::Form(path) => {
    // Forms still use old Vec<AppAction> API - convert it
    if let Some(form_state) = state.form_state_for_path(path) {
        let intents = crate::pages::forms::logic::handle_form_action(&action, form_state, path);
        for intent in intents { /* ... */ }
    }
}
```

Forms use a different API (`handle_form_action` returning `Vec<AppAction>`) compared to other pages (`handle_action` returning `PageActionResult`).

**Schema mismatch:** The executor schema shows a uniform dispatch pattern.

---

### 8. [PAGES] Deprecated Page variants still in Page enum

**File:** `src/navigation/router.rs:12-21`

The Page enum contains:
```rust
pub enum Page {
    Intro(IntroState),
    Login(LoginFormState),
    Register(RegisterFormState),
    Admin(AdminState),
    NonAdmin(NonAdminState),
    AddLogic(AddLogic2State),
    AddTable2(AddTable2State),
    Form(String),
}
```

**Note:** The schema shows `PageLoaders` including `LoginPage`, `FormPage`, `AdminPage`. These may be the same as `LoginFormState`, etc., but naming is inconsistent.

---

## Priority

| Priority | Issue | Description |
|----------|-------|-------------|
| **HIGH** | #4 | NonAdmin missing Focusable - breaks focus system |
| **HIGH** | #7 | Forms use different API - breaks uniform routing |
| **MEDIUM** | #1 | Page branching in route_* - technical debt |
| **MEDIUM** | #5 | Re-entrant button routing - confusing control flow |
| **LOW** | #2 | NonAdmin state sync leak - architectural smell |
| **LOW** | #6 | Duplicate sanitize calls - minor inefficiency |
| **INFO** | #3 | Schema documentation may need update |
| **INFO** | #8 | Naming inconsistency in schema vs code |

---

## Summary

The core architecture is correct and follows the schema:
- `InputOrchestrator` → `ActionDecider` → `ActionResolution` ✅
- `ActionExecutor` routes to handlers ✅
- `NavigationCoordinator` is single sync point ✅

The main deviations are:
1. **Pages still matched explicitly** in executor routes instead of via trait dispatch
2. **NonAdmin missing Focusable** implementation
3. **Forms using old API** that doesn't match other pages

These are refactoring opportunities rather than architectural failures. The system works, but the code could be cleaner.
