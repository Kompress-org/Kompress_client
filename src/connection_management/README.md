# Terminal connections

`client` opens the configured default, the last opened server, or the only saved
server. An empty registry triggers detection at the configured address, including
both loopback families for the built-in local default. Transport and identity
checks are shared with the desktop through `komp-app::connection_management`.

Run `client connections` to open the server picker explicitly, even when a
working startup default exists. The picker can add, edit, remove, and open saved
servers, choose a startup default, reopen the last server, or ask at startup.
**Save for later** saves without requiring a running server. Managed connections
cannot be edited or removed. Existing `connections list/add/edit/...` commands
remain available for noninteractive management and device-session operations.

The picker uses `tui-pages::TuiPages`, `PageSpec`, framework sections and buttons,
`canvas::FormEditor`, and the framework's confirmation dialogs. It has no stdin
prompts and no application-defined text editing or focus/keybinding loop.
The terminal is owned by the existing `TerminalCore` and its framework input
session. Connection checks run in an abortable task so the picker remains
responsive and quitting releases the pending connection.

Opening verifies the destination before entering the main application. The main
application reuses the verified channel and connection lease to restore sign-in.
Restoration failures appear in a dialog instead of only being logged. An active
editor retains one immutable server/account context; exit and reopen the picker
to change servers without carrying live editors into another context.

## Verification

The new `connection_management::picker::tests` in `picker.rs` cover framework
section navigation, canvas paste and offline saving, preserved server identity,
concurrent configuration edits, busy input routing, and managed-server controls.
They do not contact a server or credential store. They have not been compiled or
run: no matching cached Rust test artifact configuration was found during this
change, and the repository forbids creating a new artifact graph without explicit
authorization. Run them with the project's established cached test configuration.

Also exercise `client connections` in a terminal: add an offline server, save it,
start the server and open it; test startup with IPv4-only and IPv6-only local
servers; verify expired saved sign-in displays its error; and check terminal
restoration after quitting during a connection attempt. Credential-store and
native desktop/TUI acceptance testing remain required.
