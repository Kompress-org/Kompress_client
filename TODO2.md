• This is implemented.

  I did have to touch common and server: the existing client API could post data, but it had no way to fetch the
  stored table scripts and their dependencies from the backend. I added an additive GetTableScripts RPC in /home/
  priec/Documents/programming/komp_ac/common/proto/table_script.proto:44 and served it in /home/priec/Documents/
  programming/komp_ac/server/src/server/services/table_script_service.rs:30. Existing save/validation flow stays
  intact.

  On the client, forms now load table scripts, mark client-evaluable targets as computed, label them as [auto],
  prevent manual edits, and recompute them whenever the form changes or reloads. The runtime is in src/pages/forms/
  scripts.rs:311, field locking/marking is in src/pages/forms/state.rs:116, and the recompute cycle is wired through
  src/services/ui_service.rs:364 plus the form action paths in src/executor/logic.rs:299. It evaluates the same stored
  Steel script shape the server uses, handles same-table and linked-table dependencies, refreshes related rows as
  foreign keys change, and also tolerates raw legacy math scripts by transforming them client-side before execution.

  One edge remains intentionally server-only: scripts using steel_query_sql are not previewed client-side, so those
  fields are not auto-computed in the form and still rely on backend validation. Verification: cargo check passed, and
  the focused client tests for same-table and cross-table recomputation passed with cargo test recomputes_ --lib.

/status

╭─────────────────────────────────────────────────────────────────────────────────╮
│  >_ OpenAI Codex (v0.0.0)                                                       │
│                                                                                 │
│ Visit https://chatgpt.com/codex/settings/usage for up-to-date                   │
│ information on rate limits and credits                                          │
│                                                                                 │
│  Model:                gpt-5.4 (reasoning high, summaries auto)                 │
│  Directory:            ~/Documents/programming/komp_ac/client                   │
│  Permissions:          Custom (workspace-write, on-request)                     │
│  Agents.md:            <none>                                                   │
│  Account:              chatgptpremiumdiego1@gmail.com (Plus)                    │
│  Collaboration mode:   Default                                                  │
│  Session:              019db199-5d1e-7e02-b366-73c282a5f884                     │
│                                                                                 │
│  Context window:       67% left (93.2K used / 258K)                             │
│  5h limit:             [██░░░░░░░░░░░░░░░░░░] 11% left (resets 03:01)           │
│  Weekly limit:         [█████████████████░░░] 86% left (resets 22:01 on 28 Apr) │
╰─────────────────────────────────────────────────────────────────────────────────╯
