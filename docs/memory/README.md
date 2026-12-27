# What does Rune cost on an M-series Mac?

**Rune stays.** See [how we structure Rune and where WGSL fits](../RUNE.md). In the [first investigation](2026-12-27-result.md), even a blank AppKit window was near 50 MB RSS. Blank Rune was about 21 MB above a minimal Metal clear, and live rtipp about 11 MB above blank Rune. Those differences warrant profiling, not a rewrite. A blank window is not a feature-equivalent process monitor, and these are observations on one Mac, not platform minimums.

## Reproduce

Use an unlocked M-series Mac with the [build prerequisites](../BUILD.md), Bun, `vmmap` and an interactive desktop. Run from a clean checkout. Quit rtipp and stop builds and other benchmarks. Keep the primary display, scaling, power source, Low Power Mode and window visibility fixed. Do not type in, cover, move or resize the windows. The live window shows local processes; do not capture or share it.

```sh
mise run memory
```

This builds the locked arm64 release, a separate blank Rune executable using the same profile and dependencies, and two native controls. It then opens **15 windows one at a time** (~3 minutes after builds). No Accessibility permission is needed. It prints a unique `target/memory/run-…/` directory containing the binaries, `series.json` and `YYYY-MM-DD-result.md` (UTC). Repeated runs never replace a reviewed report. If interrupted or a check fails, discard the incomplete series and repeat. No shipped feature, flag or dependency is required.

```sh
mise run memory:report
mise run memory:report -- target/memory/run-EXAMPLE/series.json
mise run memory:report -- --self-check
```

The first command prints the original report from [saved launch means](2026-12-27.json), without opening windows. The second renders a new series (replace `run-EXAMPLE`); the third checks the original report byte for byte and rejects malformed examples. Review the JSON and Markdown before copying either into `docs/memory/`. Use `YYYY-MM-DD.json` and `YYYY-MM-DD-result.md`; keep same-day repeats local or in a separate subdirectory. Only publish anonymous measurements, never process lists, paths, screenshots or raw traces.

## What the controls isolate

| Case | Work performed | What it cannot establish |
|---|---|---|
| AppKit | Empty `NSWindow`, no explicit Metal linkage | Cost of a populated native table |
| Metal 2 / 3 | Same window, BGRA8 layer, four clears, maximum two or three drawables | Actual resident surface count, text rendering or scrolling cost |
| Blank Rune | Same default geometry, fonts, titlebar and release features, empty container, no sampler | Exclusive cost of Rune: Rust runtime, loaded code and linker elimination also differ |
| Live rtipp | Unmodified release, CPU List, default 3 s refresh, variable host workload | A fixed-row comparison or per-subsystem attribution |

[TypeScript runner](../../scripts/memory/run.ts) · [native window fixture](../../scripts/memory/window.m) · [Rune fixture](../../scripts/memory/blank.rs) · [report](../../scripts/memory/report.ts). The fixtures are test applications, not automation or product code.

**Protocol.** Use 1160 × 740 pt. Run the table order, reverse, then rotate left two places. Wait 6.4 s after launch, check active/hidden, then read the child's Darwin `proc_pid_rusage` six times at 600 ms intervals. Take `vmmap -summary` afterwards and check active/hidden again. Keep each launch's arithmetic means; report the median and range **across launches**, not 18 independent observations. Use decimal MB for RSS and footprint. Preserve `vmmap`'s native units separately. Record revision, tools, binary hashes, display, power, UTC and launch load in the series. Only the Metal controls verify drawable dimensions. Endpoints are not proof of continuous visibility.

**Historical boundary.** The original 2026-12-27 experiment ran Metal 3, Rune and live in one batch, then pure AppKit and Metal 2 in a second. It used the real app's empty diagnostic state with sampling disabled, not today's standalone blank fixture. Its separate unused Metal-linked AppKit control is excluded, not pooled. The saved JSON reproduces the selected launch means and rounding, not missing raw reads. Treat the first fresh run as a new control before making paired claims.

## Interpreting memory and Rune

- **RSS** counts resident mappings, including potentially shared or reclaimable pages. **Physical footprint** is a different kernel ledger including compressed memory, IOKit and accounting corrections. Neither is the heap. Do not add or subtract IOSurface, GPU or heap figures to make RSS pass. See [XNU accounting](https://github.com/apple-oss-distributions/xnu/blob/xnu-11417.140.69/osfmk/kern/task.c#L1184-L1213) and [Apple's heap analysis](https://developer.apple.com/videos/play/wwdc2024/10173/).
- At 2×, one unpadded BGRA8 surface is `2320 × 1480 × 4 = 13,734,400` bytes. A drawable **limit** is not a residency measurement. The first Metal controls had nearly equal RSS but a 13.68 MB difference in median footprint. [Apple's default limit is three](https://developer.apple.com/documentation/quartzcore/cametallayer/maximumdrawablecount). Rune [adapts the limit](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-host/src/window/surface/launch_drawables.rs#L78-L99); [forcing two can hurt scrolling](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-host/src/app/options.rs#L303-L324).
- Our [pinned build](../../Cargo.toml) uses direct Metal and precompiled shaders, **not wgpu**. The runner checks the normal Cargo graph. Inspect `cargo tree --locked --target aarch64-apple-darwin -e features -i rune-gpu` and `otool -L target/aarch64-apple-darwin/release/rtipp` together with [Rune's manifest](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-gpu/Cargo.toml#L9-L23); linked frameworks alone cannot exclude a statically linked abstraction. [GPU allocation policy](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-host/src/app/options/gpu.rs#L20-L32) does not tune native Metal.
- AppKit and Metal windows are controls, not replacement candidates. Compare changes to Rune usage against the unchanged Rune app, not an empty window.

## Decision rubric

Apply in order. **No composite score**: a small binary or lower RSS cannot compensate for incorrect behavior.

| Evidence | Judgment | Action |
|---|---|---|
| Missing launches, invalid measurements, changed power/display, concurrent build or locked session | Invalid for comparison | Repeat; never drop inconvenient samples. Missing IOSurface alone means no surface claim. |
| Short window controls, mixed focus, unmatched workloads or unknown visibility | Diagnostic only | Report ranges, identify the next experiment. No attribution, migration or release claim. |
| Same hardware, OS, profile, geometry, display, power, cadence, visibility and workload; ≥3 alternating launches per candidate | Comparable for that state | Compare median and range separately for RSS and footprint. If ranges overlap or ordering reverses, repeat in reverse order before claiming a gain. |
| Missing features, incorrect readings, broken editing/accessibility, or worse interaction/energy | Reject | Keep the working implementation regardless of bytes saved. |

**Deciding whether to keep a Rune change.** Start with blank Rune, then add text, a virtual table of 2,000 invented rows, and charts one at a time. These intermediate fixtures are planned, not part of the five-case runner. Compare the same fixture before and after each change, then verify the full live app. Record both absolute MB and percentage changes.

- **Keep** a simplification that preserves behavior and has no reproducible regression. For extra complexity, require a repeatable improvement beyond observed run-to-run variation in the intended metric, confirmed in the complete app.
- **Investigate** if only the isolated fixture improves, RSS and footprint move in opposite directions, or savings disappear after scrolling and returning to idle. Inspect allocations and Metal resources before changing code.
- **Reject** added complexity for a result within noise, an idle redraw loop, a regression in the other release gates or a visual/accessibility compromise.

**Release is separate.** The [existing targets](../PLAN.md#measurement-protocol) still apply, including **RSS <50 MB**. The proposed 100/80/50 MB RSS and 75/50/30 MB footprint bands (working/excellent/stretch) are planning estimates, **not approved replacements**. Use `BUILD_REVISION=$(git rev-parse HEAD) mise run bench` on a clean matching release for live idle (31.5 s warm-up + 60 s); independently verify foreground, hidden and paused states, cold launch, search, energy, 60/120 Hz [presentation hitches](https://developer.apple.com/documentation/xcode/understanding-hitches-in-your-app) and long-run growth after returning to idle. The short investigation does not test any of those gates.
