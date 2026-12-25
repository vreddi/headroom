# 0002: Technology stack

Accepted, 2026-12-24

## Context

The project brief chose Tauri, React, TypeScript, Vite, pnpm, Rust, sysinfo and SQLite. A working
slice was built to check that they fit together on Windows 11.

## Decision

Use that stack. The slice reads real hardware, assesses it, stores it and shows it in the desktop app.

Differences and additions:

- **TypeScript 6.0, not 7.** `typescript-eslint` 8.77 supports versions below 6.1. Type-aware linting
  is worth more here than a faster compiler. Move when it supports 7.
- **ts-rs** generates TypeScript types from Rust, so the two sides can't drift apart unnoticed.
- **rusqlite with bundled SQLite**, so every platform runs the same version with nothing to install.
- **axe-core** checks accessibility in Playwright.
- **No state library, component library, router or CSS framework.** One screen doesn't need them.
- **A one-day delay on new npm releases** (`minimumReleaseAge`), to avoid compromised packages.

## Consequences

- sysinfo 0.x changes its API between minor versions. Only `crates/connectors` uses it, so upgrades
  stay contained.
- Dependabot is told to skip TypeScript 6.1 and later until the lint tools catch up.
- Tauri uses the system webview, so macOS and Linux render with WebKit. Playwright currently tests
  Chromium only.
