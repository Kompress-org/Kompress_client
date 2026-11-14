# Post from template

Open the Posting templates intro button after selecting a profile. The list page
shows up to 200 rows from `post_templates`, keeping active templates from every
target table in that profile. Select a template to open its form page.

Fill in Document, Date and the described inputs. Required fields have `*`;
money fields show their currency. Dates use `YYYY-MM-DD`. The usual field picker
selects account numbers or linked records; values can also be typed directly.

Save previews the generated rows and server totals. Focus the preview to scroll
its rows and columns. Save again to confirm posting. Editing a field makes the
preview stale; save refreshes it before confirmation. Failed posts retain the
same operation identity for an unchanged request.

Successful posting clears Document and inputs while keeping Date. Revert resets
all fields to defaults and clears the preview and pending operation. Drafts
survive buffer switches; closing a changed draft asks whether to discard it.

## Verification

Pure unit tests cover request normalization, enum boundaries, active filtering,
preview freshness, retry identities, currency mismatches and local validation.
Run `cargo test --offline -p client posting_templates` and the page action/focus
contract targets. With a server, verify permissions, unavailable modules, account
and record selection, preview scrolling, confirmation, retries and draft reuse.
