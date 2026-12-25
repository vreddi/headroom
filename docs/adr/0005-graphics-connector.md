# 0005: Graphics connector

Accepted, 2026-12-24. Replaces the "NVML first" part of [0003](0003-hardware-sensors.md).

## Context

ADR 0003 planned to start with NVIDIA's NVML and add Windows counters for other vendors. While
building it, Windows turned out to provide every reading we need for every vendor, through the
interfaces Task Manager uses:

| Reading                    | Source                                                                 |
| -------------------------- | ---------------------------------------------------------------------- |
| Adapters, dedicated memory | DXGI                                                                   |
| Load                       | `GPU Engine` performance counters, busiest engine across all processes |
| Dedicated memory in use    | `GPU Adapter Memory` performance counters, all processes               |
| Temperature                | D3DKMT adapter performance data                                        |

On a computer with a GeForce RTX 5080 and integrated Radeon graphics, memory was within 1% of
`nvidia-smi` and temperature within 0.1 °C. The integrated processor, which NVML can't see, was read too.

## Decision

- Use only these interfaces on Windows. One definition of "load" then covers every vendor and agrees
  with Task Manager. There is no vendor library, driver or administrator prompt.
- Avoid polling NVML. It can keep the graphics card of a hybrid laptop awake and cost battery life.
- Leave out memory for adapters with less than 1 GB of their own. They work from main memory, and the
  small reserved area would always look nearly full.
- Identify an adapter by vendor, device and bus location. Windows' own identifier changes at restart.
- Allow `unsafe` in `connectors/src/graphics/windows.rs` only. The crate denies it elsewhere, every
  other crate still forbids it, and Clippy requires a safety comment on each block.
- Judge workloads on the adapter with the most memory of its own, not the busiest one. An integrated
  processor drawing the desktop isn't where a game or model runs.

## Consequences

- Workloads that depend on graphics get a headroom score on Windows. Health still needs processor
  temperature and drive wear.
- macOS and Linux report graphics as a gap until they have a source.
- The D3DKMT structure is documented for driver developers and could change. If the query fails,
  temperature becomes a gap and the other readings continue.
- Fan speed and power are available from the same query when a feature needs them.
