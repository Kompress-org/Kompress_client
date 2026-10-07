# Accounting

Open `:accounting` for the current profile, or `:accounting open "Company A"`.
The default `space+a` binding opens accounting and then its action picker.

The period page uses the regular canvas form. Existing periods are read-only.
Use the normal previous/next entry bindings or the picker to change periods.
Creation and carry-forward rules use small forms with the usual save and revert
actions. On a type, predecessor, value or account field, open the picker to
choose its value. Dates use `YYYY-MM-DD`.

`:accounting actions` exposes period creation, journals, reports, carry-forward
rules, close review, reopening, approval and refresh. These also have
command completions after `:accounting `.

Trial, book, denomination and opening balances open separate preview buffers.
Use up/down to scroll rows and left/right to scroll columns; the account stays
visible. Trial totals come from the server. Reports and periods support panes.

Journal pickers reuse the ledger preview. Select a journal to open its ledger
buffer, then use go-to-definition to choose a source record.

Close review lists all open journals through the period end, including earlier
balanced journals. Once blockers are resolved, refresh to review currency
adjustments, then save to confirm. The close request preserves the server's
exact revaluation payload. Reopening and permanent profile approval also use
explicit confirmation dialogs.

A new year opens only from its carry-forward rules: a balance of a predecessor
account, a result summing statement classes (A, P, N, V) and accounts, or a
manual amount. A first year takes manual values only. Drafts survive buffer
switching; closing a changed accounting form asks whether to discard it.

## Verification

No builds, formatters or tests were run by the agent. Tests added for this task:

- `cargo test -p client pages::accounting`
- `cargo test -p client bottom_panel::commands::accounting`
- `cargo test -p client accounting_navigation_preserves_canvas_and_preview_does_not_steal_sidebar_keys`

With a running server, verify creation and chaining, close blockers and stale
revaluation rejection, reverse-order reopening, final approval, cross-profile
carry-forward rules of every value kind and first-year manual openings.
Also verify journal source navigation, report scrolling in a narrow pane,
permissions, and draft preservation across buffer switches.
