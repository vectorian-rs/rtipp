# rtipp 0.1.0 — source release and performance baseline

Use `v0.1.0` as the control for 0.2.0. [Build and run](BUILD.md) from source on Apple silicon; no prebuilt app is distributed. This release includes offline profiling tools, not the optimizations they suggest. An unmeasured result is not a pass, a failure or a zero.

## What was measured

Apple M1 Max, macOS 15.7.7, arm64, AC, Low Power Mode off. Release executable in the locally signed bundle at `6926e3c8d0b60beb37fafd240da35d352eff4402`, verified byte-identical after integrating the tools (`ef1b984`). Rust 1.99.1, size-optimized release. SHA-256: `a5337742a3f7bf1550c17d90f93b28c359986d70dfbb3a966fdc8cf74a1da66b`. Deployment target 15.0, **not tested on 15.0**. Numbers below retain the precision reported by the tools, not a claim of equivalent measurement accuracy.

| Metric | Engineering target | 0.1.0 observation and limit |
|---|---|---|
| Executable | <15,000,000 bytes | 13,039,072 bytes, not bundle size |
| Idle CPU | <0.5% of one core | 0.3558% median, visibility uncontrolled; neither a foreground nor a hidden-only baseline |
| Paused CPU | <0.1% | Not measured on this release. Earlier hidden diagnostic: 0.0612%, not comparable. |
| RSS | <100,000,000 bytes | 89,255,936 bytes median of launch means |
| Physical footprint | <75,000,000 bytes | 41,506,573 bytes median of launch means; do not add to RSS |
| Scrolling | ≥100 presented FPS at 120 Hz | 108⅔ presentations/s, 108.5 movements/s, 652 movement frames in one traced script; not a real-gesture or uninstrumented result |
| Recurring hitches | No recurring gaps >33 ms | 1 interval >33 ms; median 8.333, p95 16.666, p99 16.667, max 41.667 ms. Recurrence unresolved. |
| Cold launch | <500 ms to usable table | Not measured. Earlier diagnostic first draw 88.51–92.71 ms is not cold launch. |
| Search | <16 ms, 2,000 invented rows | Not timed on this release. Earlier synthetic `WORKER` filtering/order: 127 → 65 µs, not visible latency. |
| Memory stability | No sustained growth | 3 × 60 s means only. No 10 min, 1 h or 8 h retention result. |
| Keyboard workflow | Complete native walkthrough | Headless focus, disclosure and virtual selection passed. Native keyboard-only acceptance, rapid pause/resume and sleep/wake unverified. |
| Release checks | All automated checks pass | `mise run check`: 75 passed, 0 failed, 1 ignored; `mise run check:lifecycle`: that 1 passed separately. Formatting, Clippy, arm64 build, strict local signing and `mise run agent:all` passed (25 Bun tests, 116 assertions). |

### Live idle observations

Default CPU List, 3 s cadence, independent launches on 2026-12-29 UTC, 31.5 s warmup then 60 s per launch. Each row is a mean. The app was not frontmost at any endpoint. Two guarded foreground attempts returned no eligible window; an overlapping Screenshot window was observed. Do not extrapolate to other views, paused operation or continuous visibility.

| Launch UTC | CPU (% of one core) | RSS (bytes) | Footprint (bytes) |
|---|---:|---:|---:|
| 22:42:32.656 | 0.3387 | 90,453,333 | 41,506,573 |
| 22:44:04.302 | 0.3558 | 89,255,936 | 54,963,443 |
| 22:45:35.958 | 0.3600 | 85,835,776 | 41,372,288 |

### Scripted scroll outliers

One accepted Time Profiler recording (`frames-YLcyaG`, 1160 × 740 pt). Times in ms, by sequence. GPU execution is Rune telemetry, not whole-machine load. Stages overlap; do not sum them. Refresh association is temporal, not proof of cause.

| Frame | Presentation interval | Redraw | GPU | Redraw end → presentation | Row builds | Refresh | Guarded CPU samples |
|---|---:|---:|---:|---:|---:|---|---:|
| 121 | 25.000 | 23.647 | 0.980 | 17.928 | 51 | Yes | 21 |
| 453 | 41.667 | 35.318 | 1.050 | 22.874 | 57 | Yes | 33 |
| 647 | 29.166 | 0.529 | 1.002 | 45.196 | 0 | No | 0 |

Frame 453 had 26/33 samples in commit and 14/33 in text layout (inclusive). Frame 647 was too short for the 1 ms boundary guard; no attributable samples does not mean no CPU work. Two combined Metal runs were rejected (lost focus, incomplete GPU evidence). These data do not establish a Rune, GPU or macOS root cause. The new paired paused/native marker path still needs hardware validation.

## 0.2.0 — two workstreams

1. **Performance.** First fill the missing baselines on the tagged source using the [measurement protocol](PLAN.md#measurement-protocol). Compare live vs paused, identical snapshots, changed values with fixed order, then reordered rows. Investigate refresh commits separately from submission, drawable waits and presentation latency. Use [frame traces](RENDERING.md) and [offline reports](PERFORMANCE.md); `mise run performance:scope -- <run-directory>` scopes stacks to a window. Keep raw traces local. Compare like-for-like traced runs, then verify the effect without tracing. Alternate control and candidate on quiet AC power. Report independent launch medians, ranges, tail intervals and rejected runs. Keep only repeatable improvements with no regression in selection, keyboard use, idle cost or memory.
2. **File layout and tooling.** At baseline `src/` has 16 Rust files / 5,621 lines; `scripts/` has 62 tracked files / 7,300 lines (newline counts, including tests and supporting files). Compare committed revisions with `mise run complexity`. Keep lifecycle, sampling and views separate from diagnostics. Consolidate duplicated clock, frame association and validation logic before moving files. Keep collection, analysis and offline presentation independently testable. Preserve old trace replay and existing task names. Review moves separately from runtime changes; fewer lines alone are not a win.

Use the same tagged control for both streams. Record any new control measurements separately with revision, workload and visibility; do not overwrite these historical observations. Run only one native measurement at a time, with no competing builds.
