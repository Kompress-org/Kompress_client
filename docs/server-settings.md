# Server settings commands

Enter these commands in the TUI command bar. Results appear in a dialog. Quote arguments containing spaces. The server enforces permissions and module storage restrictions.

## Modules

```
:modules global
:modules profile books
:modules profile books set MODULE_ID OTHER_MODULE_ID
```

Inspection lists available, selected, inherited, and effective modules. Use IDs from the available list. `set` replaces the selected modules; `set` without IDs clears that selection. Global configuration uses a distinct scope, even though profile-owned module data may also reside in shared physical tables. Profile-ID filtering remains server-owned.

## Table settings

```
:table-settings books invoices
:table-settings books invoices required 12 45 true
:table-settings books invoices display 13 customer number
:table-settings books invoices presentation 14 45=customer 46=number
```

Inspect first to obtain the current revision and column IDs. Each edit supplies that revision; the server rejects stale edits and returns the new revision on success. The example revisions and IDs are placeholders.

`required` takes one column ID and `true` or `false`. `display` takes aliases in label order; omit the aliases to identify rows by ID alone. `presentation` must contain every column ID exactly once, in the desired order, with its desired alias. Quote an entire argument such as `"45=Customer name"` when needed.

Catalog-managed module tables support required and row-display settings subject to server restrictions. Column presentation does not require permission to alter the physical table structure. Reopen affected forms after changing settings or modules so their metadata is refreshed.

## Diagnostics

```
:errors 550e8400-e29b-41d4-a716-446655440000
:errors list
:errors list 20
:error-access accountant deny
:error-access accountant allow
:error-access accountant deny 550e8400-e29b-41d4-a716-446655440000
```

Any authenticated role can look up an exact error UUID unless the server restricts it. Listing is restricted to administrators and returns 20 entries per page; the optional argument is the offset.

Administrators can grant (`deny`) or revoke (`allow`) a role's diagnostic restriction, either for all UUIDs or one UUID. Revocation does not remove inherited or other applicable restrictions.

## Verification

Rust tests were added or extended for read-only module fields surviving script refresh without submission, revision/boolean parsing, canonical diagnostic UUIDs, and command registration. They were not run because build-cache reuse was not established. Run these filters with your existing cached client test configuration:

- `module_read_only_values_and_links_survive_script_refresh_without_submission`
- `settings_reject_invalid_revisions_and_boolean_values`
- `diagnostic_restrictions_use_canonical_uuid_objects`
- `contextual_and_action_commands_share_the_initial_list`

Manually verify a profile-scoped module table, a read-only module table, a stale table revision, and diagnostic lookup with an allowed and restricted role.
