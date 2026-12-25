# Working on Headroom

For people and coding agents. Read [docs/architecture.md](docs/architecture.md) before adding a
module and [docs/methodology.md](docs/methodology.md) before touching an assessment.

## Rules that protect the product

1. **Never invent a reading.** If something can't be measured, report a `Gap` with a plain reason.
   Don't substitute zero, an estimate, or a sensor that measures something else.
2. **Keep motion continuous and honest.** Interpolate between readings that have arrived, never past
   them. Mark missing stretches as missing. See `docs/adr/0006-live-motion.md`.
3. **Never show a score without evidence, confidence and a methodology version.** A rule change
   updates `docs/methodology.md` and the version in the same pull request.
4. **Hardware health never depends on selected workloads.**
5. **Simulated data is always labelled**, and never appears in the desktop app.
6. **Telemetry stays on the computer.** Anything that would send it elsewhere needs an ADR first.

## Where code goes

| You are adding                        | Put it in                                 |
| ------------------------------------- | ----------------------------------------- |
| A sensor, vendor library or OS call   | `crates/connectors`                       |
| A new kind of reading                 | `crates/telemetry`, then a connector      |
| A scoring rule or workload profile    | `crates/assessment` (no I/O, clock or OS) |
| History, retention or a migration     | `crates/storage`                          |
| Scheduling, or something the UI calls | `crates/runtime`                          |
| A Tauri command (a thin adapter only) | `apps/desktop/src-tauri`                  |
| Anything the user sees                | `apps/desktop/src/features`               |

Dependencies point one way: `telemetry` ← `connectors`, `storage`, `assessment` ← `runtime` ←
`src-tauri`. Only `src/client/tauri.ts` may import `@tauri-apps/*`; ESLint enforces it.

## Commands

- `pnpm check` before every pull request, plus `pnpm test:e2e` for interface changes.
- `cargo test --workspace` also regenerates `src/contracts/generated` and
  `src/simulation/scenarios`. Commit the result and never edit those files by hand. CI fails if
  they are out of date.
- Building the desktop crate needs `apps/desktop/dist`. Run `pnpm build` once in a new checkout.

## Several agents at once

- One worktree and one branch per task, taken from `develop`. Open pull requests against `develop`.
- Keep a change inside one crate or feature folder where you can. Changes to `crates/telemetry`
  affect everyone, so land them first in their own small pull request.
- Ports are configurable, so worktrees can run side by side:

  ```sh
  HEADROOM_DEV_PORT=1430 pnpm dev
  HEADROOM_E2E_PORT=1431 pnpm test:e2e
  HEADROOM_DEV_PORT=1430 pnpm app --config '{"build":{"devUrl":"http://localhost:1430"}}'
  ```

- Every copy of the desktop app on a computer shares one history database. Run one at a time.
- If a lockfile conflicts, take the target branch's version and run the install again.
- Migrations are append-only, so two branches adding one will conflict. The second to merge
  renumbers.

## Conventions

- Record a decision in `docs/adr` when it is hard to reverse or someone would reasonably ask why.
- Before adding a dependency, check its license, maintenance, security history, hardware coverage
  and runtime cost. `deny.toml` lists the accepted licenses.
- Write interface text in plain language: say what it means, then what to do.
- Test behavior someone would notice. Prefer a real implementation over a mock.
