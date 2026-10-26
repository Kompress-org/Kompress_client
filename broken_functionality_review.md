# Client Broken Functionality Review

Findings from interactive testing on 2026-10-26. Scope: the `client` TUI and
`moonforge_trading`, excluding `rok_2017`. The already-built debug binaries were
run against the local server; no build or repository test was run.

## High confidence

### 1. Restored sign-in is not validated before use

- **Repro:** start the client with an existing saved sign-in whose server-side
  session is no longer valid.
- **Actual:** client displays “Restoring your saved sign-in…”, proceeds to
  Intro, and the first data request fails with “Authentication is required for
  this request.”
- **Expected:** restore should verify the credential and fall back to the login
  screen, or clearly return to an unauthenticated state.

### 2. Persistent sign-in can hang instead of failing

- **Repro:** login as `moonforge_operator`, set **Keep signed in** to `yes`,
  and submit from a headless tmux session.
- **Actual:** “Connecting to server…” remains indefinitely. The identical login
  with `no` succeeds.
- **Expected:** secret-store failure is surfaced, with a non-persistent login
  fallback or retry. If this is solely caused by the test host lacking Secret
  Service, the client still needs a bounded timeout and actionable error.

### 3. `:ff` cannot open dependent tables by table name

- **Repro:** select `moonforge_trading`, run `:ff`, type `invoices`, `payments`,
  `bank_accounts`, or another dependent table, then press Enter.
- **Actual:** the client returns to Intro with no form and no actionable error.
  The palette is in dependency-tree mode, so these entries require paths such as
  `company/invoices`, `customers/payments`, or
  `ledger_accounts/bank_accounts`.
- **Expected:** exact table-name lookup should work across all visible tables,
  or the empty/ambiguous result should be explicit. Backend calls for the same
  table succeed, so this is a client navigation/selection issue.
- **Status detail:** dependency-aware paths work. For example,
  `company/invoices`, `customers/payments`, and
  `ledger_accounts/bank_accounts` open their forms. The issue is the lack of a
  reliable flat table-name lookup and the missing immediate loading feedback.

### 4. Configured global buffer keybinding does not work on forms

- **Repro:** open a form and send the configured `space+b+d` close-buffer chord.
- **Actual:** Space is consumed by the form and modifies the active field. The
  buffer stays open.
- **Expected:** global keybindings remain active in form modes, or the config
 /UI must clearly say that they do not. `:bd` works as a workaround.

### 5. `next_entry` binding opens a new entry

- **Repro:** open `moonforge_trading/accounts` in `nor` mode and press `1`.
- **Actual:** status reports “New entry mode for table
  `moonforge_trading.accounts`.”
- **Expected:** the shipped/default `next_entry = ["1"]` binding moves to the
  next row, or the action/binding name is corrected.

## Environment-sensitive

The headless tmux test may lack desktop services such as Secret Service. That
explains why persistent sign-in may fail, but not the indefinite loading state
or the missing error message.

## Form-load result

After using dependency-aware paths and waiting up to 3 seconds, all 95 visible
`moonforge_trading` forms loaded. 54 had existing-row counts and 41 opened as
New Entry. No form displayed a load error. The earlier Intro-looking captures
were timing samples taken before slow dependent forms completed loading.

## Workarounds used

- Profile selection: `:profile moonforge_trading`.
- Form lookup: use dependency paths in `:ff`, or open root tables directly.
- Close a form: `:bd`.
- Revert form edits: `:r`.
