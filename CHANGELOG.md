# Changelog

## [0.1.1](https://github.com/vectorian-rs/rtipp/releases/tag/v0.1.1) — 2026-12-30

- Included the [MIT License](LICENSE) in the source archives and declared it in Cargo metadata.
- Updated build instructions, the Rune walkthrough and the guide to investigating late frames with FlameScope.
- No application code or dependency changes. [0.1.0 remains the performance baseline](docs/BASELINE-0.1.0.md).

## [0.1.0](https://github.com/vectorian-rs/rtipp/releases/tag/v0.1.0) — 2026-12-30

First source release of rtipp, a read-only process monitor for Apple silicon Macs. [Build and run](docs/BUILD.md) · [Source at release](https://github.com/vectorian-rs/rtipp/tree/v0.1.0)

### Added

- CPU, memory and disk I/O tables, a CPU process tree, and optional parent PID and executable path columns.
- Name and PID search, sorting, session pins and selection that follows process identity across refreshes.
- Live and paused views with 3-, 5- and 10-second sampling. Per-core CPU and network histories retain 121 readings. GPU and network activity are system-wide.
- A native Rune and Metal window with keyboard navigation, zoom, four palettes, a system appearance option and a scrolling FPS readout.
- Offline developer tools for comparing CPU stacks, inspecting individual frames and exploring refreshes in FlameScope. They are separate from the application.

### Known limitations

- No prebuilt binary. Tested on macOS 15.7.7; the 15.0 deployment target is not a compatibility guarantee.
- A scripted scroll recorded one 41.667 ms presentation interval. The cause of intermittent hitches is unresolved.
- Controlled foreground and paused costs, long-term memory stability, cold launch, search latency and the full native keyboard and sleep/wake walkthrough remain unverified. See the [measured baseline and 0.2.0 plan](docs/BASELINE-0.1.0.md).
