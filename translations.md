# Translations (i18n) Guide

This client is internationalised with **[Fluent](https://projectfluent.org/)** via
the `fluent-templates` crate. This document explains how the system works, **how to
translate** (for the translator model), and **what still needs to be wired up on
each page** (for whoever continues the extraction).

Supported languages: **English (`en`, source)**, **Slovak (`sk`)**, **Czech (`cs`)**.

---

## 1. How it works (read this first)

| Thing | Where |
|---|---|
| Translation catalogues | `client/locales/<lang>/main.ftl` (`en`, `sk`, `cs`) |
| i18n module + `tr!` macro | `client/src/i18n/mod.rs` |
| Language setting | `config.toml` → `[i18n] language = "en" \| "sk" \| "cs"` |
| Config struct | `Language` enum + `I18nConfig` in `src/config/binds/config.rs` |
| Startup wiring | `crate::i18n::set_language(config.i18n.language)` in `src/ui/handlers/ui.rs` |
| Parity / smoke tests | `#[cfg(test)] mod tests` in `src/i18n/mod.rs` |

- The `.ftl` files are **embedded into the binary at compile time** (`static_loader!`).
  Changing a `.ftl` value requires a rebuild to take effect.
- **English is the fallback.** Any key missing from `sk`/`cs` automatically renders
  its English value, so the UI is never broken — but the parity test (below) still
  fails, so don't rely on fallback as a substitute for translating.
- In code, strings are looked up with the **`tr!` macro**:

  ```rust
  block.title(format!(" {} ", crate::tr!("login-title")));   // simple
  let msg = crate::tr!("import-rows", "count" => n);          // with a variable
  ```

  `tr!` returns an owned `String`. An unknown key renders as `⟪key⟫` on screen so
  typos are obvious rather than silently empty.

---

## 2. How to translate (translator model: do exactly this)

You only edit two files:

- `client/locales/sk/main.ftl`
- `client/locales/cs/main.ftl`

### Rules

1. **Translate the value only — the text to the right of `=`.** Never change, add,
   remove, or reorder the **key** (the identifier to the left of `=`).
2. **Keep the key set identical to `en`.** `locales/en/main.ftl` is the source of
   truth. If `en` has 39 keys, `sk` and `cs` must each have the same 39 keys.
3. **Do not edit `locales/en/main.ftl`.** It is the source; translating it would
   change the meaning for everyone.
4. **Preserve placeholders verbatim.** If a value contains `{ $count }`,
   `{ $name }`, etc., copy the placeholder exactly into the translation. Only the
   surrounding words change. Example:
   - en: `import-rows = Imported { $count } rows`
   - sk: `import-rows = Importovaných { $count } riadkov`
5. **Keep it terse.** These are TUI labels in narrow bordered boxes. Slovak/Czech
   are usually longer than English — prefer the shortest natural wording, avoid
   trailing punctuation on button labels and titles.
6. **Diacritics are fine** (á, č, ž, ô, ě, ř, …). The terminal renderer is
   Unicode-width aware.

### After translating, verify

```bash
cargo test --lib i18n
```

This runs two checks:
- `all_locales_have_identical_keys` — every locale has exactly the `en` key set.
- `lookup_resolves_and_falls_back` — the catalogues load and resolve.

Both must pass.

### Plurals (important for Slovak & Czech)

Slovak and Czech have **three plural forms**, not two. If a value counts things,
use a Fluent **select expression** on the CLDR plural category. The categories you
need are `one`, `few`, `many`, and `other`:

```ftl
# en
import-rows = { $count ->
    [one] Imported { $count } row
   *[other] Imported { $count } rows
}

# sk  (1 → one, 2–4 → few, 5+ and decimals → many/other)
import-rows = { $count ->
    [one] Importovaný { $count } riadok
    [few] Importované { $count } riadky
   *[other] Importovaných { $count } riadkov
}

# cs  (1 → one, 2–4 → few, fractions → many, 0/5+ → other)
import-rows = { $count ->
    [one] Importován { $count } řádek
    [few] Importovány { $count } řádky
   *[other] Importováno { $count } řádků
}
```

The `*` marks the default branch and is required. If the English source for a key
is **not** counted (a plain label), just translate the words — no select needed.

---

## 3. How to add a NEW translatable string (developer / extraction model)

When converting a remaining hardcoded string (see §5), do all four steps:

1. **Add the key to `locales/en/main.ftl`** under the right comment section, e.g.
   `dialog-confirm-title = Confirm`.
2. **Replace the literal in the Rust code** with a `tr!` call:
   - `.title(" Confirm ")` → `.title(format!(" {} ", crate::tr!("dialog-confirm-title")))`
     (keep the surrounding padding spaces in code, not in the `.ftl` value).
   - `"OK".to_string()` → `crate::tr!("common-ok")`.
   - `Paragraph::new("No header loaded.")` → `Paragraph::new(crate::tr!("import-no-header"))`.
   - A `&str` arg (e.g. `render_button(.., "Login", ..)`) → `&crate::tr!("login-button-login")`
     (`&String` coerces to `&str`).
3. **Add the same key to `sk` and `cs`.** Quickest: re-seed them from `en` so keys
   stay in parity, then translate:
   ```bash
   cd client
   for L in sk cs; do { head -4 locales/$L/main.ftl; tail -n +11 locales/en/main.ftl; } > /tmp/x && mv /tmp/x locales/$L/main.ftl; done
   ```
   (Or just add the one new key line to each by hand.)
4. **Build + test**: `cargo build && cargo test --lib i18n`.

### Key naming convention

`<area>-<element>`, kebab-case, grouped by a `# --- Area ---` comment block:
`login-title`, `import-csv-header-title`, `validation-rule-type-title`,
`common-ok`. Reuse `common-*` for generic buttons (OK / Cancel / Save / Yes / No)
instead of inventing per-page duplicates.

---

## 4. What is NOT translated here (by design)

Some on-screen text comes from the **server**, not the client, and cannot be
translated in these files:

- **Table names, column names, profile names** — user/server data.
- **Server-side validation messages** — produced by the backend
  (`pages/forms/state.rs` consumes "server-owned validation documents").
- **Logged text** (`info!`, `error!`, `tracing`) — diagnostics, intentionally
  English.

If these ever need localising, the locale must be sent to the server so it returns
localised strings. Out of scope for this file.

---

## 5. What needs to be on every page (extraction status)

Already converted to `tr!` (✅) and what each page still has hardcoded (⬜). The
⬜ items are the remaining work — convert them following §3.

### ✅ Done — titles/labels converted
- **Login** (`pages/login/ui.rs`): title, `Login`/`Return` buttons.
- **Register** (`pages/register/ui.rs`): title, `Register`/`Return` buttons,
  "* are optional fields".
- **Admin** (`pages/admin/admin/ui.rs`, `pages/admin/main/ui.rs`): "Admin Panel",
  "Profiles", "Details", "Select a profile".
- **Import** (`pages/import_export/import/ui.rs`): "Import", "CSV Header",
  "Progress", "No header loaded.".
- **Export** (`pages/import_export/export/ui.rs`): "Export", "Data",
  "No export data loaded.".
- **Add Table** (`pages/add_table/ui.rs`): "Create Table Definition".
- **Add Logic** (`pages/add_logic/ui.rs`): "Add New Logic Script".
- **Validation** (`pages/add_validation*/ui.rs`, `components/rule_preview.rs`):
  "Add Column Validation", "Rules", "Rule Type", "Add Rule", "Live Form",
  "Examples", "Preview".
- **Split pane** (`ui/handlers/render.rs`): "This split pane can render form
  buffers only.".

### ⬜ Remaining — still hardcoded, needs converting

These were intentionally left for a focused pass because they are constructed in
**`logic.rs` / `state.rs` / handler** files (not just `ui.rs`) and several mix in
dynamic content:

1. **Dialog buttons** — `vec!["OK".to_string()]`, `"Cancel"`, `"Continue"`,
   `"Yes"`/`"No"` scattered across `pages/*/logic.rs`, `pages/*/state.rs`,
   `pages/*/ui.rs`, `ui/handlers/async_results.rs`, `ui/handlers/page_loaders.rs`,
   `executor/logic.rs`. → Use `common-ok`, `common-cancel`, `common-yes`,
   `common-no` (already defined) and add `common-continue`.

2. **Dialog titles & messages** — e.g. "Profile Missing", "No Profile Selected",
   "No Table Available", "Continue", "Continue Failed", "Profile". Many of these
   embed a server error string via `format!`; translate the **static** wording and
   keep the dynamic part as a `{ $detail }` placeholder.

3. **Picker / command palette empty-states** (`src/picker`, `src/command_palette`):
   "No rows matched this query.", "No matching table columns found.",
   "No keybindings match this query.", "No admin objects match this query.",
   "No logic references are loaded for this table yet.",
   "Loading matching rows...", "Search keybindings".

4. **Sidebar** (`src/sidebar`): "Select a row to load it into the form.",
   "No rows matched this query.", object-type labels ("Table", "Column", "Script",
   "Dependency", "Profile"), "Unknown".

5. **Buttons inside non-`ui.rs` files**: e.g. `pages/import_export/*/ui.rs`
   `(ImportButton::Cancel, "Cancel")`, `(ExportButton::Cancel, "Cancel")` — these
   are tuples built outside the spots converted above.

6. **Keybinding picker** (`src/picker` / `command_palette`): key names like
   "Enter", "Space", "Backspace", "Left", "Right", "Up", "Down", "Tab",
   "BackTab" — decide whether these should be localised at all (they are physical
   key names; usually left as-is). If localising, add a `keyname-*` group.

> Tip for finding remaining strings:
> ```bash
> grep -rnE '"[A-Z][a-zA-Z ?!.]{2,}"' src --include='*.rs' \
>   | grep -vE 'info!|error!|warn!|debug!|trace!|tr!|//|#\[' \
>   | grep -vE 'crate::tr'
> ```
> Each hit is a candidate. Convert per §3; logging strings (`info!`/`error!`) stay
> English.

---

## 6. Quick checklist

- [ ] Translate values in `locales/sk/main.ftl` and `locales/cs/main.ftl`.
- [ ] Keys unchanged and in parity with `en`.
- [ ] Placeholders (`{ $x }`) preserved.
- [ ] Plurals use `one`/`few`/`many`/`other` selectors for SK/CS where counted.
- [ ] `cargo test --lib i18n` passes.
- [ ] `cargo build` passes.
