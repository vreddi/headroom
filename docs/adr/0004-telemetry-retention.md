# 0004: Telemetry retention

Accepted, 2026-12-24. Sampling is now once a second and each graphics card adds up to four metrics
(see 0005 and 0006). Retention is unchanged.

## Context

Sampling every 2 seconds gives 43,200 readings a day for each metric. History must be useful for
months without growing forever, and a monitoring app should rarely write to the drive.

## Decision

| Data           | Kept in | For        |
| -------------- | ------- | ---------- |
| Raw samples    | Memory  | 60 seconds |
| Minute rollups | SQLite  | 7 days     |
| Hour rollups   | SQLite  | 400 days   |

- Rollups keep minimum, mean, maximum and sample count. Hour means are weighted by that count.
- Compaction runs at start and at each new hour. It can be repeated safely.
- Per-thread processor use isn't stored.
- Periods without readings stay empty, and charts show the hole.

## Consequences

- Each metric reaches at most 10,080 minute rows and 9,600 hour rows, then stops growing. A computer
  with one drive stores five metrics, so about 100,000 rows.
- One write a minute. A crash loses at most the minute in progress, and a normal exit saves it.
- A detail shorter than a minute can't be examined later, beyond its minimum and maximum.
- Deleted rows leave free pages that SQLite reuses. The file doesn't shrink, and doesn't need to.
