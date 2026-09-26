# Terminal connections

`client` starts on the Connections page. It opens the configured default, the
last opened server, or the only saved server. An empty registry triggers detection
at the configured address, including both loopback families for the built-in
local default. Transport and identity checks are shared with the desktop through
`komp-app::connection_management`.

Run `client connections` to open Connections manually, even when a working
startup default exists. The page can add, edit, remove, and open saved servers,
choose a startup default, reopen the last server, or ask at startup. **Save for
later** saves without requiring a running server. Managed connections cannot be
edited or removed. `connections list/add/edit/...` commands remain available for
noninteractive management and device-session operations.

Connections is an `AppView` and `Page` in the client navigation system. It uses
the same terminal, page focus, canvas editor, dialogs, and theme as login and the
other client pages. It is available at startup and from Login while logged out.
Connection checks run in an abortable task so the page remains responsive.

Opening verifies the destination and starts a fresh client session. This drops
the previous workspace before restoring sign-in on the selected server. Saved
sign-in errors appear in a dialog.
