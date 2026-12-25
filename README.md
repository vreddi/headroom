# Headroom

How healthy is this computer, how capable is it, and how much further can you push it?

Headroom is a desktop app that explains what a computer's readings mean instead of only listing
them. It is built for Windows first, and for macOS and Linux from the same code.

**Status: early foundation.** Today Headroom:

- reads processor, memory, graphics and drive use from the computer it runs on (graphics on Windows only so far)
- scores **headroom** (how much more work fits) with a documented, versioned method
- shows where activities you run together compete, such as game development and AI coding agents
- keeps bounded history on the computer, with no account or cloud service

Health, capability and stability aren't scored yet. Headroom says what evidence is missing rather
than showing a number it can't support. See the [roadmap](docs/roadmap.md).

## Set up

| Need                | Notes                                                                                           |
| ------------------- | ----------------------------------------------------------------------------------------------- |
| Node.js 24 or later | CI uses the version in `.node-version`                                                          |
| pnpm 12             | The exact version is in `package.json`                                                          |
| Rust, via [rustup]  | The version in `rust-toolchain.toml` installs itself                                            |
| Windows             | Visual Studio Build Tools with **Desktop development with C++**. WebView2 comes with Windows 11 |
| macOS               | `xcode-select --install`                                                                        |
| Linux               | [Tauri's system packages](https://v2.tauri.app/start/prerequisites/#linux)                      |

[rustup]: https://rustup.rs

```sh
pnpm install
pnpm app        # the desktop app, with this computer's readings
pnpm dev        # the interface alone in a browser, with simulated readings
```

In the browser, pick a situation with `?scenario=light`, `starting`, `contended` or `unmeasured`. Add
`&signal=patchy` to see how the charts handle readings that stop and resume, or `&frame=windows` to see
the title bar the app draws on Windows.

## Check your work

```sh
pnpm check      # formatting, lint, types, unit tests, builds
pnpm test:e2e   # browser tests; run `pnpm --filter @headroom/desktop exec playwright install chromium` once
pnpm app:build  # installers for the current platform
```

## Find your way around

- [Architecture](docs/architecture.md): the layers, and where new code goes
- [Methodology](docs/methodology.md): how readings become scores and explanations
- [Decisions](docs/adr): what was chosen, and why
- [AGENTS.md](AGENTS.md): working agreements for people and coding agents

## License

Copyright 2026 Vishrut Reddi. Licensed under the [Apache License 2.0](LICENSE). Contributions are
accepted under the same license.
