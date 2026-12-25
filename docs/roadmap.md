# Roadmap

Order matters more than dates. Each step makes the next one honest.

## Now: foundation

Live processor, memory, graphics and drive use, smooth live charts, headroom scoring,
workload selection, contention, and bounded history.

## Next: close the evidence gaps on Windows

1. **Drives.** Wear and temperature from the drives' own reports, and throughput, which video editing
   needs before it can be scored.
2. **Memory commit and paging**, so memory pressure reflects more than what is available.
3. **Processor temperature**, after the driver and licensing decision in ADR 0003.

## Then

- `health/0.1`, once temperatures, limits and wear are available.
- Process-level use, grouped into workloads such as individual coding agents. This is what makes
  measured predictions possible.
- Alerts, background collection and a tray icon.
- Signed installers and automatic updates.
- Graphics readings on macOS and Linux.

## Later

Benchmarks and capability scores, stress tests and stability scores, natural-language
troubleshooting, upgrade advice, and monitoring several computers.

## Decision that needs the owner

- **Name.** Check "Headroom" for trademark conflicts before publishing.
