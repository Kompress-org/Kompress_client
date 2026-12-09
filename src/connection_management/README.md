# Terminal connections

`client` starts on the Welcome page. The server panel shows the selected
server and its address, with **Retry** and **Change server**. This screen has no
sign-in form. Startup checks the shared default, last used, or only saved server. An
empty registry triggers detection at the configured address, including both
loopback families for the built-in local default. If startup is set to ask, or
checking fails, the client stays on Welcome so the user can choose or retry.
A successful connection opens the app's home screen even without an account
session. Sign-in is available through the app's account controls when wanted;
remembered sign-in continues to work. Login retains its original form and actions,
separate from both the compact connection screen and the saved-connections picker.

**Change server** opens Connections. The picker offers **Open**, **Add server**,
**Detect local server**, and **Return**. Activate a highlighted server to open it
directly. Adding needs an address and optional name; **Save for later** also
works when the server is offline. Detection can add a local server alongside
existing entries without switching the current connection or adding duplicates.
Editing, removal, startup settings, and import/export are managed in the GUI or
through the existing `connections list/add/edit/...` commands.

Run `client connections` to open the picker directly, with **Quit** instead of
Return. `--connection ID`, `--remember`, and `--device-label NAME` still apply to
normal startup. Both clients use the same saved registry and transport/identity
checks from `kompress-app::connection_management`.

Welcome, Connections, and Login use the client's shared panes, buttons, theme, focus,
canvas editor, dialogs, and normal status and command panels. Connection checks
run in abortable tasks so the pages remain responsive. Leaving Welcome cancels
an unfinished check. Retry is available on Welcome.

If the server identity changes, Welcome asks before trusting the replacement.
Accepting rechecks the server, forgets the old saved sign-in, and reconnects using
the same verification flow as the GUI. Cancel leaves the connection blocked;
administrator-managed identities cannot be replaced here.

Opening a different server verifies the destination and starts a fresh client
session before restoring sign-in. Saved sign-in errors appear in a dialog.
