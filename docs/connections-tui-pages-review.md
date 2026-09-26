# Connections page and tui-pages integration

Recorded: 2026-09-26. Based on source inspection and the staged changes in the
`client` repository. No builds or tests were run.

The review below is historical. The broader migration was subsequently authorized;
see **Current integration** for the implemented design and outstanding verification.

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
| Action routing | `ActionDecider` and the client executor operate inside `TuiActionHandler`. The handler currently returns an empty framework effects list while client code applies its own effects. | Return framework UI effects directly and retain application-specific actions for domain operations. |
| Input paths | The event loop intercepts search cancellation as raw `Ctrl+g`, and overlay paste is handled separately. | Register cancellation as a typed configurable action; investigate shared overlay input hooks for consistent key and paste handling. |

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

## Current integration

The client uses one `TuiPages<ClientTuiApplication>` runtime for its workspace,
focus, input resolution, action layers, macros, and canvas hooks.
`EventHandler.tui.buffer` owns `BufferState<AppView>`. The separately owned
`PaneEditors` stores editor associations by `PaneId`; it does not duplicate
history, pane selection, or layout. `AppView` retains derived equality without
editor metadata. Form splits, keyed form buffers, and temporary previews retain
their existing editor identity policies.

The client uses native `FocusTarget<Control>` and `PageFocusBuilder<Control>`.
`PageButton` carries each page's button enum, so activation cannot confuse equal
numeric positions on different pages. Pages supply their focus order, button
actions, and section counts through `PageSpec`. Navigation uses those same page
specs; the coordinator no longer maintains another page/focus match.

The framework dispatches client action layers directly. `ActionDecider`,
`ActionResolution`, `PageIdentifier`, the deferred client action queue, and the
custom `PageActionResult` have been removed. Pages return native
`RoutingOutcome<AppAction>` values. Domain effects run in the client; UI effects
use `TuiEffect<ClientTuiApplication>`. A synchronous action updates the live
workspace before the next macro step. A genuinely asynchronous action retains
its framework ticket until completion or failure.

Paste reaches canvas hooks first, then the application's `handle_paste`
callback for overlay inputs. The event loop no longer intercepts overlay paste,
search cancellation, or company-completion keys. Search cancellation and
completion have typed, configurable bindings in scoped input modes. Page routing
allows grid workspace shortcuts to reach the application layer and preserves
picker-toggle behavior in the owning page.

The remaining client adapters are application policy: page construction, form
editor identities, permissions, grouped buffer cycling, close destinations,
server operations, picker data, and confirmation dialogs. `Router` holds the
active page model and loads it from the selected runtime view.

### Framework boundary

`tui-pages` contains no client view, control, editor identity, service, or policy.
Its changes are generic:

- `RuntimeContext` exposes the runtime-owned `BufferState<C::View>` to handlers.
- `TuiActionHandler::handle_paste` receives paste declined by widget hooks.
- `PageSpec::button_action` exposes a declared action for a typed control.
- Focusing a section item uses its registered count, clamping to valid items.
  The client no longer invents a count to force section entry.

### Verification

Source and diff review completed. Rust builds and tests were not run under the
repository's verification and disk constraints. These changes still need compiler
and runtime validation using the usual cached configuration:

- Client unit tests: `workspace_tests`, `interaction::actions::tests`, and the
  modified page-state tests.
- Client `contracts`: `interaction::routing`, `executor::logic_contract`,
  `navigation`, `focus_manager`, `pages::action_results_contract`,
  `pages::runtime_actions_contract`, and `canvas_integration`.
- tui-pages unit tests: `runtime_context_tests`, plus the existing runtime and
  canvas integration suites when running broader verification.
- Interactive checks: command/picker paste, Connections editing and busy state,
  dynamic sections, configurable search cancellation and company completion,
  save macros, unsaved-close dialogs, pane splits, preview/search restoration,
  and session lock/resume.
