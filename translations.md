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
   truth. Whatever count `en` has (currently 442), `sk` and `cs` must each match
   it exactly. The `all_locales_have_identical_keys` test enforces this.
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

## 5. Extraction status (what is on every page)

The full user-facing UI surface is extracted and translated (en + sk + cs,
**442 keys**). This covers every page and shared widget:

### ✅ Done — extracted to `tr!` and translated
- **Login / Register / Intro** — titles, all buttons, hints, login/register
  result dialogs, "continue selected profile" dialogs.
- **Admin** — panel title, pane titles, all action buttons, "No profiles",
  "Select a profile".
- **Import / Export** — titles, section titles, empty-states, all buttons,
  result dialogs, status messages, and CSV/import **validation errors**
  (`bail!`/`anyhow!`).
- **Add Table / Add Logic / all Validation pages** — titles, Save/Cancel/Remove/
  Back buttons, all confirmation & error dialogs, and the inline form-validation
  messages (`anyhow!`) users hit (empty name, range checks, char-rule checks,
  global-rule lookups, etc.).
- **Picker / Command palette / Sidebar** — titles, query placeholders, every
  empty-state, object-type scope chips ("Profile/Table/Column/…"), "No profiles".
- **Loading dialogs** — "Saving / Please wait…", "Authentication / Connecting…",
  "Registering", "Loading Table", "Processing CSV import…".
- **Status bar** (`interaction.command_message`) — save/import/export failures,
  pane errors, "New entry for …", loading messages, validation hints.

### ⛔ Deliberately NOT translated (with reasons)

These stay English on purpose. Each would need a structural change, not a `tr!`
swap — do **not** treat them as missing translations:

1. **Logging** (`info!`/`error!`/`warn!`/`tracing`) — diagnostics.
2. **Server-owned text** — table/column/profile names, server validation
   messages, raw `anyhow` error chains embedded as `{ $error }`/`{ $detail }`.
3. **Keybinding action descriptions** (`src/interaction/actions.rs`, ~38 entries
   like "Move up", "Quit without saving") — stored in the **tui-pages** library
   struct `BindableActionInfo { description: &'static str }`. Localizing requires
   changing that external crate's field type to `String`/`Cow`.
4. **`AppView::display_name`** (`src/buffer/state.rs`) — returns `&'static str`
   snake_case identifiers ("Admin_Panel", "Add_Rules") that double as buffer
   identifiers; changing the return type ripples to all callers and risks identity
   comparisons.
5. **`DataProvider::field_name`** form-field labels — this trait lives in the
   external **tui-canvas** crate and returns a borrowed `&str` tied to `&self`,
   so a `tr!` (owned `String`) can't be returned without caching the translated
   label in the struct (populated at construction, since the locale is fixed at
   startup). Still hardcoded in **all** implementors, including
   `add_table/data.rs` ("Profile name", "Table name", "Column type"),
   `export/data.rs`, `import/data.rs`, `add_logic/data.rs`,
   `add_validation_set/data.rs`. Localizing them is a single coordinated refactor
   (add cached `String` fields + populate in each constructor), not a per-line
   `tr!` swap.
6. **Two library-picker titles** ("validation set library", "validation
   assignment library") — these `const &str` values double as **identity keys**
   (`picker.title.as_deref() == Some(CONST)`); translating the display would break
   the equality check.
7. **Preview JSON dumps** (`format_set_preview_text`, `format_rule_item_preview_text`)
   — developer diagnostics that interleave section headers with raw protobuf JSON
   ("UpsertValidationSet payload", "Profile: global").
8. **Physical key names** ("Enter", "Space", "BackTab", "Left", …) — key
   identifiers, conventionally not localized.
9. **CSV/schema type-coercion errors** (`import_export/common/schema.rs`, the
   `BOOLEAN`/`INTEGER`/`NUMERIC` cell-conversion block, e.g. "Invalid boolean
   value '{}'") — low-level type errors interleaved with SQL type names; kept
   English as one block.
10. **Stored-validation integrity errors** (`pages/forms/validation.rs`, the
    ~15 "Stored validation … " `anyhow!`s) — corruption checks on server-owned
    validation payloads (item 2), not actionable end-user feedback.
11. **Library picker `kind_label` tags** (`add_validation*/state.rs`, the "set"/
    "rule" field values shown uppercased as `[SET]`/`[RULE]`) — short marker
    abbreviations; the surrounding entry detail strings *are* translated.
12. **`add_validation_set/ui.rs` `render_header`** ("Profile: global / Set: … /
    Seed selections: N  Sets: N  Global rules: N  Draft items: N") — a developer
    counts dump, same category as the preview JSON dumps (item 7). (The
    `add_validation/ui.rs` and `add_validation_rule/ui.rs` headers, which show
    meaningful Profile/Table/Column/Target context rather than counts, **are**
    translated.)
15. **Validation preview dumps** (`add_validation/logic.rs`
    `format_preview_text`, `format_stored_validation_text`,
    `format_assignment_preview_text`) — interleave human labels with a "Generated
    JSON" serde dump and raw field semantics (`mode=UNKNOWN`, `allow_empty=…`);
    extension of item 7. The user-friendly rule preview (`rule_preview.rs`) **is**
    translated.
13. **`"Unknown form action: {}"`** (`pages/forms/logic.rs`) — internal action
    dispatch error, never a normal user path.
14. **gRPC call-failure prefixes** (`services/grpc_client.rs`, e.g. "gRPC
    UpsertValidationSet call failed: {}") — transport-layer diagnostics that
    surface only as the `{ $error }` tail of an already-translated
    `status-*-failed` message; same category as item 2's raw `anyhow` chains.

If items 3–6 ever need localizing, they require the noted type/trait change first;
the `tr!` call then drops in unchanged.

> Tip for finding any newly-added strings:
> ```bash
> grep -rnE '"[A-Z][a-zA-Z ?!.]{2,}"' src --include='*.rs' \
>   | grep -vE 'info!|error!|warn!|debug!|trace!|tr!|//|#\[' \
>   | grep -vE 'crate::tr'
> ```
> Each hit is a candidate. Convert per §3; logging strings stay English.

---

## 6. Quick checklist

- [ ] Translate values in `locales/sk/main.ftl` and `locales/cs/main.ftl`.
- [ ] Keys unchanged and in parity with `en`.
- [ ] Placeholders (`{ $x }`) preserved.
- [ ] Plurals use `one`/`few`/`many`/`other` selectors for SK/CS where counted.
- [ ] `cargo test --lib i18n` passes.
- [ ] `cargo build` passes.
