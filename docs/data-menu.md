# Data menu

The data menu is a client-owned, bottom-right display surface for temporary or
live application data. It uses the same visual component as the keybinding
hint menu, but it does not handle keyboard input and is not an input keymap.

The menu is always available in application state. It stays hidden while it
has no manual entries and no form field is active. It appears after its first
manual entry is pushed or when a form field receives Canvas focus.

## Location

- `src/key_menu.rs` defines `DataMenu` and its public API.
- `src/state/app/state.rs` stores it as
  `app_state.interaction.data_menu`.
- `src/ui/handlers/render.rs` renders it when it contains entries.
- `src/ui/handlers/ui.rs` updates the separate transient keybinding menu.
- `src/pages/forms/state.rs` resolves typed field semantics and builds their
  automatic data rows.
- `src/pages/forms/phone.rs` adapts authenticated phone preferences, generated
  `<column>_ext` fields, Canvas phone groups, and phone-specific data rows.
- `src/config/binds/config.rs` defines the keybinding-menu visibility setting.
- `default_config.toml` contains the user-facing default setting.

## Basic use

Any code with mutable access to `AppState` can populate the menu:

```rust
let data_menu = &mut app_state.interaction.data_menu;
data_menu.set_title("Import status");
data_menu.push("Rows read", rows_read.to_string());
data_menu.push("Rows imported", rows_imported.to_string());
data_menu.push("Errors", error_count.to_string());
```

No render call is needed at the integration site. Once the normal UI redraw
runs, the renderer reads `app_state.interaction.data_menu` and displays it.

## Replacing existing data

`push` appends a row; it does not replace a row with the same label. Clear the
menu before rebuilding it to avoid duplicate entries:

```rust
let data_menu = &mut app_state.interaction.data_menu;
data_menu.clear();
data_menu.set_title("Selected record");

for (field_name, field_value) in displayed_fields {
    data_menu.push(field_name, field_value);
}
```

Calling `clear()` removes every manually pushed entry. The manual title is
retained until `set_title()` is called again. If no supported typed field is
active, this also hides the menu on the next redraw. Otherwise, the automatic
typed-field rows remain visible until focus leaves that field.

## Available operations

```rust
data_menu.set_title("Title");
data_menu.push("Label", "Value");
data_menu.clear();

if data_menu.is_empty() {
    // The data menu will not be rendered.
}
```

`as_key_menu()` exposes the underlying read-only `tui_pages::KeyMenuData` when
code needs to inspect it. Normal producers should only need `set_title`,
`push`, and `clear`.

## Automatic typed-field data

The client enables and recognizes all specialized field semantics currently
provided by `tui-canvas` through `tui-pages`:

| Logical type | Source crate |
| --- | --- |
| `date`, `time`, `raw_datetime`, `user_datetime`, `instant` | `jiff` |
| `phone` | `phonenumber` |
| `iban` | `iban_validate` |
| `email_address` | `email_address` |
| `credit_card` | `card_validate` |
| `gtin_8`, `gtin_12`, `gtin_13`, `gtin_14` | `gtin_validate` |

When one of these fields is active on a table form, the client automatically
adds available information such as:

- source crate and logical type;
- stored and formatted display values;
- semantic display configuration;
- Jiff date/time components, weekday, ordinal day, and calendar lengths;
- phone country, calling code, national number, detected number type, and
  E.164, international, national, and RFC 3966 representations; national
  input uses the authenticated user's `phone_country` preference;
- IBAN country, check digits, BBAN, bank and branch identifiers, and electronic
  and paper representations;
- email local part, domain, display name, normalized address, and `mailto` URI;
- credit-card brand, digit count, Luhn result, and brand-specific length
  validity;
- GTIN format, required length, payload, check digit, and an available repair
  candidate;
- validity status and every semantic diagnostic.

When the active form column has no specialized semantic data, the menu remains
visible and shows its field name and column type instead. This covers ordinary
types such as `text`, `boolean`, `int`, `bigint`, and `money`.

Credit-card stored and display values are deliberately shown only as a masked
last-four value. The full credit-card number is never copied into the data
menu.

Automatic rows are refreshed before each UI draw and removed when Canvas focus
is left. They are maintained separately from rows added with `push`, so
switching fields does not destroy application-owned data.

`instant` fields report the authenticated user's timezone because the server
uses that timezone to resolve local input. Phone fields and their generated
`phone_extension` fields are paired with `PhoneNumberFieldGroup`; extension
visibility therefore follows the standard Canvas group behavior.

## Keybinding-menu priority

The persistent data menu and transient keybinding hints are separate values:

```rust
app_state.interaction.data_menu
app_state.interaction.keybinding_menu
```

The data menu is rendered first. Keybinding hints are rendered afterward, so
they have priority wherever the two menus overlap. When the key sequence is
finished or cancelled, the keybinding menu disappears and the data menu is
visible again.

The visual keybinding hints can be disabled in `config.toml`:

```toml
[key_menu]
show_keybindings = false
```

This setting does not disable actual keybindings and does not disable the data
menu.

## Redraw behavior

Changing the menu updates application state; the change becomes visible on the
next UI redraw. Code running inside the normal input or application-event path
already participates in redraw handling.

If an asynchronous result handler changes the data menu, make sure that handler
also requests a redraw using the same mechanism as the surrounding async state
update. The menu deliberately does not initiate terminal redraws itself.

## Suggested integration pattern

Keep the data-menu update close to the state change that owns the displayed
data:

```rust
fn update_import_menu(app_state: &mut AppState, progress: &ImportProgress) {
    let menu = &mut app_state.interaction.data_menu;
    menu.clear();
    menu.set_title("Import progress");
    menu.push("File", progress.file_name.as_str());
    menu.push("Processed", progress.processed.to_string());
    menu.push("Total", progress.total.to_string());
}
```

Clear manually pushed rows when their owning operation or view is closed:

```rust
app_state.interaction.data_menu.clear();
```

This prevents data belonging to an old page or completed operation from
remaining visible elsewhere in the client. Automatic typed-field rows require
no cleanup at the integration site.
