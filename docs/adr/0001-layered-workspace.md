# 0001: Layered Rust workspace

Accepted, 2026-12-24

## Context

Hardware access differs by platform, assessment rules must be testable and reproducible, and several
agents will work at once. Folder conventions alone don't stop layers from leaking into each other.

## Decision

- One Cargo crate per boundary worth enforcing: telemetry, connectors, storage, assessment, runtime
  and the desktop shell. The compiler rejects a dependency that isn't declared.
- Readings are a flat list of `(component, metric, value)`, with the unit fixed by the metric. New
  hardware adds entries and doesn't change the shape of storage or transport.
- What couldn't be read is data too (`Gap`), so every layer can carry the reason to the user.
- Assessment is pure functions over a window of snapshots.
- All judgment and explanatory wording comes from Rust. The interface renders it.

## Consequences

- Product rules run in milliseconds in tests, without hardware or a window.
- A flat list needs a lookup to read one value. With tens of entries every two seconds, that cost is
  negligible.
- Explanations are in English inside Rust. Translation will need message identifiers instead of
  finished sentences.
