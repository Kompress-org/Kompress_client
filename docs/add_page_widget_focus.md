# Plans for Adding New Components

## Plan A: Adding a New Overlay Widget

Example: Adding a `HelpPalette` widget

| Step | File | Action |
|------|------|--------|
| 1 | `target.rs` | Add `FocusTarget::HelpPalette` variant |
| 2 | `target.rs` | Add `mode_hint()` case: `FocusTarget::HelpPalette => "help"` |
| 3 | `target.rs` | Add `to_overlay()` case: `FocusTarget::HelpPalette => Some(OverlayKind::HelpPalette)` |
| 4 | `target.rs` | Add `OverlayKind::HelpPalette` variant |
| 5 | `manager.rs` | Add `kind_to_target()` case: `OverlayKind::HelpPalette => FocusTarget::HelpPalette` |
| 6 | `orchestrator/logic.rs` | Add mode stack case if needed in `resolve_mode_stack()` |
| 7 | Create handler | `src/action_handlers/help_palette.rs` with widget logic |
| 8 | Wire up | Add keybind/command to toggle it |

**Usage anywhere in code:**
```rust
orchestrator.apply_focus_intent(FocusIntent::Open(FocusTarget::HelpPalette));
orchestrator.apply_focus_intent(FocusIntent::Close(FocusTarget::HelpPalette));
orchestrator.apply_focus_intent(FocusIntent::Toggle(FocusTarget::HelpPalette));
```

**Total: ~10 lines of boilerplate across 2 files**

---

## Plan B: Adding a New Page

Example: Adding a `SettingsPage`

| Step | File | Action |
|------|------|--------|
| 1 | `src/pages/settings/mod.rs` | Create page module with `state.rs`, `ui.rs`, `logic.rs` |
| 2 | `src/pages/settings/state.rs` | Implement `Focusable` trait |
| 3 | `src/pages/mod.rs` | Add `Page::Settings(SettingsState)` variant |
| 4 | `src/pages/router.rs` | Add routing logic |
| 5 | `action_decider/handler.rs` | Add `PageIdentifier::Settings` |
| 6 | `orchestrator/logic.rs` | Add case in `page_identifier_from_router()` |
| 7 | `executor/logic.rs` | Add case in `route_page()` if page needs special handling |

**Example Focusable implementation:**
```rust
// src/pages/settings/state.rs
impl Focusable for SettingsState {
    fn focus_targets(&self) -> Vec<FocusTarget> {
        vec![
            FocusTarget::Button("theme".into()),
            FocusTarget::Button("keybinds".into()),
            FocusTarget::Button("save".into()),
            FocusTarget::Button("cancel".into()),
        ]
    }
}
```

**On page load:**
```rust
orchestrator.apply_focus_intent(
    FocusIntent::RegisterPage(settings_state.focus_targets())
);
```

