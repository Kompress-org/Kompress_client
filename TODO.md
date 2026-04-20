  What remains worth reviewing in src/executor/logic.rs:

  - src/executor/logic.rs:149: apply_action() still knows
    too much about OpenAddTable2 and OpenAddLogic2 page-
    specific open flows.
  - src/executor/logic.rs:358: route_page() still manually
    syncs state.selected_profile for NonAdmin.
  - src/executor/logic.rs:539: route_type() still contains
    AddLogic script-preview/editor branching.
  - src/executor/logic.rs:225: route_canvas() still has the
    matching AddLogic special case.
  - src/executor/logic.rs:588: route_global() is much
    cleaner now, but Escape for NonAdmin at src/executor/
    logic.rs:800 is still page-aware.
