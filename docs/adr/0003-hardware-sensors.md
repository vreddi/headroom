# 0003: Hardware sensors

Accepted, 2026-12-24. [0005](0005-graphics-connector.md) replaces the "NVML first" part.

## Context

Processor temperature, graphics readings, fan speeds and power matter to nearly everything Headroom
wants to say. Convenient sources exist for some of them, so each was checked against its source code
before use.

**LibreHardwareMonitor** (0.9.6, MPL-2.0, active) covers the most Windows hardware. Findings:

- It is a .NET library, so it needs a helper process.
- Since September 2025 it reads low-level sensors through the **PawnIO** kernel driver, which replaced
  WinRing0. Users would have to install a kernel driver with administrator rights.
- PawnIO is GPL-2.0 with an exception for programs that only use its device interface. Whether a
  commercial product may bundle it needs legal advice. Its author offers other licenses.
- An open issue (#2483) reports that the embedded PawnIO installer causes a boot loop on one
  Windows 10 LTSC version.

**sysinfo's graphics support** (0.40, Windows) looks usable and gives misleading numbers:

- `used_memory` comes from DXGI's `CurrentUsage`, which covers only the calling process. Headroom
  would report almost all graphics memory as free.
- `usage` adds up every engine type (3D, copy, video). The total overstates load and can exceed 100%.

**The Windows ACPI thermal zone** is a motherboard value and often a constant. It isn't the processor
temperature.

## Decision

- Ship none of these now. Report each as a gap with its reason.
- Build the graphics connector on NVIDIA's NVML first. It needs no driver of ours, no administrator
  rights and no helper, and it reports device-wide memory. Use per-engine Windows counters for other
  vendors, taking the busiest engine as Task Manager does.
- Treat LibreHardwareMonitor as an optional add-on in its own process behind `Connector`. Before
  starting, settle PawnIO licensing and installation, and test on hardware we own.

## Consequences

- Health can't be scored on Windows yet, and workloads that depend critically on graphics get no
  headroom score. The app says so.
- The first release needs no administrator rights and no driver.
