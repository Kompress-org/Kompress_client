# Connections page and tui-pages integration

Recorded: 2026-09-26. Based on source inspection and the staged changes in the
`client` repository. No builds or tests were run.

## Scope clarification

The discussion concerned the newly added **Connections screen**. The review
expanded into the shared client architecture without establishing that wider
scope. Findings about the whole application are recorded separately below;
they are proposals for discussion, not an agreed implementation plan.

The Connections screen already used `tui-pages` before the staged changes.
The current change integrates it into the main client runtime. These are two
distinct facts: adopting the framework and integrating a screen into the shared
application are separate concerns.

## What the screen does and when it was added

[Connection management](../src/connection_management/picker.rs) lets the user
choose a saved server, add or edit its address, remove a saved connection, and
configure startup selection. Its internal views are the server list, server
details, and connection editor.

The file was added in commit `ea681dac` (`connections improvement`), dated
**2026-09-24 at 17:28:51 +02:00**. That implementation was a standalone screen
run before the main client UI.

The staged, uncommitted changes inspected on 2026-09-26 introduce
[`Page::Connections`](../src/navigation/router.rs) and a Connections button on
the [login screen](../src/pages/login/state.rs). Startup enters this page when
there is no selected connection; the page can automatically attempt the saved
startup selection or local discovery. It is also available for changing servers
from login.

## What changed in framework usage

The original implementation defined its own `TuiApplication` and used:

- `PageSpec::button(control, action)` to bind typed controls to actions.
- `PageFocusBuilder::section_with_items` for server-list navigation.
- `FormEditor` and canvas hooks for connection fields.
- `TuiActionHandler` returning `ActionOutcome` and `TuiEffect` for navigation,
  focus, refresh, and quitting.
- A separate terminal event loop driving that framework runtime.

The staged implementation removes that separate runtime and registers a
`ConnectionPage` in the shared application. Its domain operations remain in
`picker.rs`, but interaction now goes through the existing client adapters:

- `focus_targets()` returns the client's focus-target type. Button controls are
  converted to `usize`.
- `handle_button(index)` maps the numeric control back to a connection action.
- Page handlers return the client's `PageActionResult` and `AppAction`.
- Section lengths and focus targets are dispatched centrally in
  [the page provider](../src/modes/handlers/event_runtime.rs).
- Confirmation results are dispatched through
  [the client dialog executor](../src/executor/dialog_executor.rs).

The shared runtime still uses `TuiPages`, its focus manager, and canvas hooks.
The finding is that integration replaces some direct framework contracts with
the client's existing adapters. It is inaccurate to describe this page as
simply "not using tui-pages."

## Proposal for this page

Use Connections as a focused example of a page that supplies a complete
`PageSpec`, including typed button actions, section counts, and editor context,
to the shared runtime. Connection actions would handle server management and
return framework outcomes for UI transitions.

This requires checking how the shared handler dispatches page actions and how
framework effects reach the application's active page. Those adapters should be
addressed explicitly; changing the page's return types alone would not remove
the existing navigation coordination.

The staged diff also removes the standalone framework navigation test and the
busy-editor paste test. The offline-save test now sets field data directly,
where it previously exercised paste through the runtime. Equivalent interaction
coverage should be written against the shared runtime when changing this
integration: server selection, field editing/paste, busy-state input handling,
and focus restoration after confirmation dialogs.

These are proposed follow-ups. Source inspection did not establish a runtime
failure in the new page.

## Broader architecture observations

These findings concern infrastructure shared by many pages. They were the
source of the scope confusion in the discussion.

| Area | Observed implementation | Possible direction |
| --- | --- | --- |
| Navigation state | The client has a `Router` and its own [`BufferState`](../src/buffer/state.rs), alongside `TuiPages.buffer`. The [event loop](../src/ui/handlers/ui.rs) copies the current view into the framework before handling a key. | Establish one authoritative workspace and active-view state. |
| Focus | The actual focus manager is already provided by `tui-pages`. The client maintains another [`FocusTarget`](../src/focus_manager/target.rs) enum, conversions, and page-registration helpers around it. | Use framework focus targets with application-specific typed controls where feasible. |
| Page descriptions | `client_page_spec` ignores the framework-supplied view and focus, deriving its description from the client router and captured focus instead. Focus targets and section counts are collected in separate matches. | Derive each page's complete description from the runtime context. |
| Action routing | [`ActionDecider`](../src/interaction/routing/handler.rs) and the client executor operate inside `TuiActionHandler`. The handler currently returns an empty framework effects list while client code applies its own effects. | Return framework UI effects directly and retain application-specific actions for domain operations. |
| Input paths | The event loop intercepts search cancellation as raw `Ctrl+g`, and [overlay paste](../src/ui/handlers/overlay_paste.rs) is handled separately. | Register cancellation as a typed configurable action; investigate shared overlay input hooks for consistent key and paste handling. |

Some migration work would need changes in the framework itself:

- [`tui-pages::BufferState<V, S>`](../../tui-pages/src/navigation/buffer.rs)
  supports custom pane state, but [`TuiPages`](../../tui-pages/src/runtime/app.rs)
  currently stores `BufferState<C::View>`, using the default `()` pane state.
  Exposing pane state through the runtime would help preserve independent
  client editor identities.
- The client implements temporary pane replacement and restoration for
  previews. Those generic mechanics are candidates for framework APIs.
- Existing canvas input hooks target canvas focus. Moving overlay text input
  and paste onto the same path may require extending the framework's hook
  support.

Form drafts, editor identity, permission checks, and confirmation policies need
to be accounted for in any broader migration. The Connections-page discussion
did not authorize that migration.

## Navigation consolidation implemented after this review

The navigation migration now uses `EventHandler.tui.buffer` as the live workspace.
`client::buffer::BufferState` aliases `tui_pages::BufferState<AppView>`;
there is no additional client history or workspace in the event loop. Rendering,
input actions, asynchronous results, permissions, and session lock/restoration
all use that buffer. The framework itself is unchanged.

`AppView` keeps its derived equality and contains no pane editor metadata.
`EventHandler.pane_editors` owns editor associations keyed by `PaneId` separately
from the runtime buffer. Its navigation methods take `&mut BufferState` explicitly;
callers pass ordinary references to these two owned values. Read-only consumers
take `&BufferState` and receive `&PaneEditors` only when they need editor metadata.
There is no borrowed buffer wrapper or additional history or pane selection.
Ordinary form splits retain independent editors, while explicit `FormBuffer`
splits retain their keyed
editor, matching the previous behavior. Temporary previews save and restore both
the displaced view and its editor association. Closing panes and resetting the
workspace remove the corresponding associations.

Client navigation policies still handle form-path reuse, grouped buffer cycling,
close destinations, and temporary preview restoration. Ordinary history and pane
operations use the existing framework methods.

`Router` now loads the mutable page model from the selected workspace target;
its individual page constructors are private. The event loop no longer copies
its page back into the framework before each key. This preserves the existing
page initialization behavior; a store retaining every page's mutable state across
navigation is not introduced.

The framework action handler defers client actions with its existing action-ticket
contract. After input dispatch returns, the runtime owner executes them against
its own buffer and then resumes the macro. An asynchronous save retains its ticket
until completion. This avoids borrowing a second buffer during input dispatch and
ensures subsequent macro actions receive the updated view.

New regression coverage is in `buffer::state::tests` and
`modes::handlers::event::workspace_tests`. Existing buffer, navigation, preview,
search, and SSH page-loading contracts were adapted to the new types without
changing their expected behavior. Builds and tests were not run under the
workspace verification and disk constraints.

Verification to run using the usual cached client build configuration:

- Client unit tests filtered to `buffer::state::tests`, `workspace_tests`, and
  `pages::preview::runtime::tests`.
- Client `contracts` integration tests filtered to `buffer::`, `navigation::`,
  `pages::ledger_preview_contract::`, and `state::app_contract::`.
- The SSH unit test `navigation_protects_management_and_preserves_ssh_screen_identity`.
- Interactively exercise session lock/resume, unsaved-buffer confirmation, and
  search/preview restoration.
