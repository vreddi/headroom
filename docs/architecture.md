# Architecture

Headroom separates three jobs: **collecting** measurements, **interpreting** them, and **presenting**
the result. Each can change without the others.

```text
 operating system and vendor libraries
          │
 connectors ──► telemetry contracts ◄── storage (SQLite)
                     ▲                      ▲
                 assessment                 │
                     ▲                      │
                     └────── runtime ───────┘
                                ▲
                       src-tauri (desktop shell)
                                ▲  commands and one event
                       React interface
```

| Layer                           | Where                                               | Knows about                           |
| ------------------------------- | --------------------------------------------------- | ------------------------------------- |
| 1. Platform connectors          | `crates/connectors`                                 | Operating systems, drivers, vendors   |
| 2. Normalized contracts         | `crates/telemetry`                                  | Nothing else                          |
| 3. Collection and orchestration | `crates/runtime` (`collector`, `rollup`, `monitor`) | Connectors, storage, assessment       |
| 4. Local history                | `crates/storage`                                    | Contracts, SQLite                     |
| 5. Health and diagnostics       | `crates/assessment`                                 | Contracts only                        |
| 6. Capability and headroom      | `crates/assessment`                                 | Contracts only                        |
| 7. Workload intelligence        | `crates/assessment` (`workload`, `contention`)      | Contracts only                        |
| 8. Application services         | `crates/runtime` (`Monitor`)                        | Everything above                      |
| 9. Presentation                 | `apps/desktop`                                      | Generated contracts, `HeadroomClient` |

Layers 5 to 7 share a crate because they share evidence and all of them are small, pure functions.
Split them when one grows its own dependencies.

## Life of a reading

1. Every second the telemetry thread asks each `Connector` for a `Sample`. A failed connector
   becomes a set of gaps, and the others still report.
2. Samples merge into one `Snapshot`: components, measurements and gaps.
3. `MinuteAggregator` folds measurements into one-minute rollups for `Store`.
4. `Engine` keeps the last 60 seconds and runs `assess(window, workloads)`.
5. The shell emits the resulting `Overview` as the `overview` event. The interface renders it and
   makes no judgment of its own. Live charts play readings back smoothly; see
   [ADR 0006](adr/0006-live-motion.md).

## Contracts between Rust and TypeScript

Rust types are the source. `ts-rs` writes their TypeScript form during `cargo test`, and CI rejects a
stale copy.

The same test run writes the simulated scenarios by sending synthetic snapshots through the real
engine. Browser development and Playwright therefore show what the core would really say, and there
is no second copy of the rules in TypeScript. One limit follows: choosing activities in the browser
doesn't recalculate the assessment. Use the desktop app for that.

## Adding a hardware source

Implement `Connector`, list what it `provides`, and add it to the list in `src-tauri/src/main.rs`.
Units are fixed by `Metric`. Nothing above the connector should be able to tell which source a
reading came from.

A connector may talk to a helper process, which is how a .NET helper for LibreHardwareMonitor would
fit. See [ADR 0003](adr/0003-hardware-sensors.md).

## Security

- The window can only listen for events and call the commands in `src-tauri/src/commands.rs`. On
  Windows it can also minimize, maximize and close itself, because the interface draws the title bar.
  See [ADR 0007](adr/0007-window-frame.md). It has no file, shell or network access.
- The content security policy blocks remote content.
- The app runs without administrator rights. Code that needs them belongs in a separate, narrow
  process.
- `unsafe` Rust is forbidden, except in the one module that calls Windows graphics interfaces.
  See [ADR 0005](adr/0005-graphics-connector.md).
