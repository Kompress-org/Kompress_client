# Client UX Review Notes

Read-only walkthrough from 2026-10-26. Target: `cargo watch-client`, profile
`moonforge_trading`, excluding `rok_2017`. The client was driven through tmux;
no automated client tests were run.

## Authentication and session start

- The login form starts on **Password**, not Username/Email. I could not tell
  which field had focus until I typed a character. The active field needs a
  visible cursor/focus treatment, and the initial focus should normally be the
  first field.
- A failed login shows raw transport-shaped text: `code: ...`, `message:
  "Invalid credentials"`. A short “Username or password is incorrect” is easier
  to scan and does not expose RPC vocabulary.
- With **Keep signed in** set to `yes`, login stayed on “Connecting to
  server…” for well over 30 seconds in a headless tmux session. If the secret
  store is unavailable, the client should report that and offer either a
  non-persistent sign-in or a retry. The same login succeeds immediately with
  `no`.
- At startup, the client showed “Restoring your saved sign-in…” and then an
  authenticated-looking Intro. The next request returned “Authentication is
  required.” The restore path should validate the token before making the
  session look usable.

## Navigation and palettes

- The profile panel did not make the difference between highlighted and
  persistently selected profiles obvious in practice. While trying to move from
  `global` to `moonforge_trading`, Enter activated **Print** instead. Stronger
  visual focus and better separation between list movement and button focus
  would prevent this.
- Leaving the non-admin profile panel was not discoverable by Tab/Shift+Tab.
  The `:bd` command worked, but the visible Cancel action did not provide a
  reliable keyboard path during the walkthrough.
- The `:ff` palette changes behavior when a profile is selected: it becomes a
  dependency tree. Typing a table name such as `invoices`, `payments`, or
  `bank_accounts` either finds nothing or selects a similarly named root table.
  Users must know dependency paths like `company/invoices` or
  `ledger_accounts/bank_accounts`. A flat “search all tables” mode, or an exact
  table-name search, would be much easier.
- When the palette has no selectable result, Enter returns silently to Intro.
  The failed target and reason should remain visible until the next action.
- Opening a dependent form can leave the previous screen visible for several
  seconds without a loading state. In the sweep, 27 dependent forms still showed
  Intro after 1.15 seconds but loaded normally by 3 seconds. Users may reasonably
  conclude that Enter failed and press it again.

## Forms

- The `nor` keybinding `next_entry = ["1"]` opened **New entry** mode on
  `accounts` instead of moving to the next row. The current label and behavior
  disagree.
- Global `space+b+d` did not close an open form. In `accounts`, the leading
  Space modified the active field instead of starting the key chord. `:bd`
  worked as a workaround.
- The Print page says only “No print templates found.” It should show the
  directory it searched and how to install or select a template.
- Restricted module commands expose inconsistent amounts of detail:
  `modules profile moonforge_trading` shows the role/permission denial, while
  `exchange-rates moonforge_trading` only says “gRPC
  GetProfileExchangeRateSettings call failed.” Both should use the same short,
  user-oriented permission message.
- The Documents page opens a particular template version and says “Preview is
  not available for Typst templates yet.” It is not obvious how to browse other
  versions or why this item was chosen.

## 95-form sweep

Using dependency-aware `:ff` paths, all 95 tables visible to
`moonforge_demo` in the `moonforge_trading` profile opened a form. 54 forms
showed an existing-row count, such as `general_ledger 79/79` and
`quantity_ledger 490/490`; 41 opened as New Entry. No form produced a visible
load error.

The coverage included the accounting, bank reconciliation, currency/exchange,
document, inventory, pricing, posting-template, sales, SK/CZ company, and custom
Moonforge trading tables. This was a read/load smoke test: it did not create,
update, archive, or delete business rows.

## Things that felt right

- Login with “Keep signed in” disabled succeeds and reaches Intro.
- `:profile moonforge_trading` switches workspace cleanly.
- Root forms such as `company`, `customers`, `products`, `suppliers`,
  `warehouses`, and `accounts` load with row counts and display values.
- Form commands `:r` discard changes cleanly and `:bd` closes the form.
