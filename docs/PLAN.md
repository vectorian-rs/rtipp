# rtipp — MVP plan

## Assignments

**Live prototype on main — ready for user review.** Worker 2's process readings (0232a54) and Worker 1's Midnight UI (dcd080a) are merged. No open worker tasks. PM owns the demo and follow-up. Performance targets are not prototype blockers.

Run `mise run app` to [check](#checks) and launch `target/rtipp.app`. Use the bundle rather than the bare binary for the Dock and ⌘Tab icon. Check the table stays at the top through the first CPU sort. Toggle Parent PID and Full path, sort by each, and check horizontal scrolling at narrow widths. Select a process, pin it, filter it out and back, and follow it across three updates. Check Unpin and the Activity Monitor shortcut. Pause, search and sort, then resume and quit. Report functional issues first; do not share live process data.

## 0A — measure Rune before building the table

- [x] Create one root Cargo binary with only `src/main.rs` and a lockfile. The PM initialized `main` and excluded `/target/` and the local `neohtop/` reference from Git.
- [x] Open a native window with one label. Only dependency: [Rune](https://github.com/anomalyco/rune/tree/fdd556d06cf154b9c5667f1b04d272b6dcada424) pinned to `fdd556d06cf154b9c5667f1b04d272b6dcada424`. Disable defaults; try `metal-backend`, `uber-shaders` and `accessibility`. Check the pinned `examples/launch-floor` for startup and fonts. Add only proven needs.
- [x] Run [checks](#checks). Record stripped bytes, launch to first paint, idle RSS/CPU, resolved features and native Metal activity under [results](#results). Mark unavailable measurements explicitly. No table, simulated data or `sysinfo` yet.
- [x] User reviewed the baseline and prioritized a working prototype over further tuning.

## 0B — prove the UI

- [x] Add `text-edit` and `virtual-list` as needed. Build the summary and controls, then the table.
- [x] In `src/main.rs` and `src/view.rs`, render the specified window with 2,000 deterministic invented rows. Include long and non-ASCII names, ties, zeros, unknown values and a multi-core process. Use Rune’s `virtual_rows`. Wire search, sort, selection, pause and 3-second simulated changes. Do not design a provider interface around fake rows.
- [ ] Exercise the fixture with Rune’s development-only `--tree`, `--snap` and `--script` support. Verify focus, search, sort and scrolling across a refresh. Check VoiceOver, keyboard navigation, font coverage and Metal presentation on the real Mac. Do not ship the fixture or headless tools.
- [ ] Measure the stripped native window using the protocol below. Compare Rune defaults with the lean build on the same fixture and release profile. The defaults build is a temporary comparison only. Inspect resolved features rather than guessing what ships.

**Prototype decision:** integrate as soon as the table and sampler work. The full fixture and native checks remain MVP follow-up. No second renderer or Rune fork.

## Phase 1 — live readings

- [x] In `src/sample.rs`, use `sysinfo` with only the required system features. Check the reference version (0.35.2) against macOS field semantics and refresh options before pinning. Avoid broad refreshes and never request command lines or environment data. Read startup volume space and aggregate interface counters only for the overview. Keep CPU baselines across readings, not across pauses or PID reuse.
- [x] Replace the fixture with one interruptible sampler. Rune setup/wake/poll consumes a single latest result rather than queueing callbacks. Reject results from before pause, recreate the sampler on resume and disconnect the worker when state drops.
- [ ] Verify stalled UI delivery, sleep/wake and shutdown on hardware.
- [ ] Wire loading, unavailable, stale, recovery and paused states. Compare readings against Activity Monitor or `ps` over equivalent windows. Distinguish resident bytes from memory footprint and one-core CPU from system CPU. Investigate disagreements rather than adjusting readings to match unlike metrics.
- [ ] Verify first and second samples, a new process, process exit, pause during capture, rapid resume, sleep/wake and quit while waiting. Use small deterministic tests for PID reuse, missing-last sorting in both directions, ties, query matching and late results; simulate failures without requiring privileged processes.

**Done:** follow a busy process across at least three live refreshes, keep sorting and searching while paused, then resume without a stale update or selection jump.

## Phase 2 — verify the release candidate

- [ ] Run the checks below. Exercise the full [spec](SPEC.md) with the native release build, including narrow windows, keyboard-only use and VoiceOver. Confirm no privileged prompts, outbound traffic, live data in logs or worker surviving close.
- [ ] Repeat measurements with live data. Compare NeoHtop on the same Mac, workload and interval if a comparable release build is available. Report differences in enabled functionality. Confirm the deployment floor on the oldest supported macOS available; list any unverified versions.
- [ ] Record results and unresolved limits below. Review license notices for reused code and shipped dependencies. Keep existing installations and preferences untouched. Distribution, signing and replacing another application require a separate decision.

## Checks

From the root with the native arm64 Rust toolchain, run `mise run check`. On first use, review [mise.toml](../mise.toml) and run `mise trust` if prompted. The task sets `MACOSX_DEPLOYMENT_TARGET=15.0` and runs formatting checks, tests, Clippy and the release build in order, then assembles and verifies the locally signed app bundle. Quit an older instance before launching a rebuilt version.

For release inspection and benchmarking, run separately:

```sh
rustc -vV
cargo tree --locked --target aarch64-apple-darwin -e normal,features
bin=target/aarch64-apple-darwin/release/rtipp
file "$bin"
xcrun vtool -show-build "$bin"
wc -c < "$bin"
# Only for a clean build of HEAD; otherwise pass the actual build revision.
BUILD_REVISION=$(git rev-parse HEAD) RUNE_GPU_LOG=1 bun scripts/bench.ts "$bin" >> benchmarks.jsonl
```

Confirm arm64 only, the intended minimum OS and release features. Inspect actual shipped bytes, not `target/` or the lockfile. Verify the app on hardware; a successful compile is not a GPU check.

## Measurement protocol

Use the M1 Max on macOS 15.7.7 as the first baseline. Record the chip, OS, display refresh rate, power mode, Rust/Rune versions, release profile, row count and whether data is simulated or live. Keep window size, workload and 3-second cadence fixed. Do not include process names or live screenshots in results.

| Measure | Initial target | How to check |
| --- | --- | --- |
| Stripped executable | < 15 MB | Count bytes; report bundle size separately if bundled. |
| Idle resident memory | < 50 MB | Sample RSS after warm-up; note GPU allocations separately, not as an assumed sum. |
| Idle / paused CPU | < 0.5% / < 0.1% of one core | Warm up 30 s, average 60 s per state, no interaction. Idle includes sampling. |
| Cold launch | < 500 ms | Launch to first usable table, not first valid CPU delta. Separate cold and repeat launches. |
| Search | < 16 ms | Measure input handling through filtered row order ready for paint on 2,000 rows. Inspect visible lag separately. |
| Scrolling | Smooth at 60/120 Hz where available | Use Instruments’ Metal System Trace during fast scrolling across a refresh. Inspect missed frames and confirm native GPU submissions. |
| Unchanged window | No continuous redraw | Compare visible, paused and occluded traces with no caret animation. Check energy use, not just frame rate. |

## Results

**Process row allocations · M1 Max, macOS 15.7.7, Rust 1.99.1.** Compared `src/sample.rs` at dfb64cf (identical at 72f64f8) with f1b1375. A temporary `rustc -O` harness counted allocation calls and requested bytes through a `System` allocator wrapper. Each pass built 726 invented rows with 119 boundary names and 103 successful simulated basename lookups. Full path was off and nothing was selected. One cold pass and two warm passes used the same sampler; both warm counts matched.

| Row construction and name resolution | Before | After |
| --- | ---: | ---: |
| Cold allocation calls | 1,907 | 959 |
| Cold bytes requested | 200,054 | 183,045 |
| Warm allocation calls | 1,682 | 727 |
| Warm bytes requested | 135,889 | 89,868 |
| Bytes retained after dropping the capture | 28,244 | 39,155 |

Reusing the candidate map kept 10.7 KiB more between passes. Warm allocation calls fell 56.8%, including one avoided status string per row. These counts exclude OS collection and rendering; they do not measure app RSS, CPU or energy. `mise run check` passed on the integrated branch (26 tests).

**Overview and selected-process details · local M1 Max, macOS 15.7.7.** `mise run check` passed (14 tests). Checked invented long-path previews at 1160×740 (15 pt) and 720×360 (20 pt). Still check native interaction and VoiceOver.

- Paired sampler mean: 3.10 → 1.11 ms with batched BSD fallback and network counters. No missing or mismatched stable processes in the comparison; interface totals fell between adjacent sysinfo reads.
- Sequential `scripts/bench.ts` repeat, 30 s warm-up + 60 s idle, 3 s refresh: overview baseline 0.483% of one core / 83.5 MB RSS; release with details (SHA-256 prefix `f8937a6c`, 18,080,528 bytes) 0.417% / 78.7 MB. Size and RSS still miss. Earlier runs varied widely (0.800% baseline, 4.016% sampler-only variant); repeat before treating the idle target as reliable.
- Exploratory pre-batching builds: paused 0.033%, Rune memo 0.267%, opt-level 3 0.600% (21.43 MB). No isolated repeat for memo or compiler settings; keep size optimization and no extra cache for now. Discard the minimized result: the test window remained on screen in a visibility check.

**Live prototype.** Release: 18,047,312 bytes, arm64, deployment target 15.0. Rune text-full, text-edit and virtual-list for text rendering, search and the process table. sysinfo 0.35.2 for system CPU/RAM; macOS proc_pidinfo for process readings to avoid collecting arguments and environment. Formatting, seven tests, Clippy and locked release build passed. WindowServer reported one on-screen window; no live capture shared. Manual interaction, accuracy, accessibility, redraw and energy checks remain open.

**0A · 1a31448 · static label · [history](../benchmarks.jsonl).** M1 Max, macOS 15.7.7, 50 Hz, low power off, Rust 1.99.1, stripped release. Rune defaults off; `text-system` enables native text instead of the lean no-op glyph path. No CPU boot renderer or runtime WGSL compiler in the resolved features.

- 12,468,544 bytes (passes). After 30 s warm-up, 60 s mean: 77.22 MB RSS and 8.30% of one core (both miss). No sampler or process rows.
- Separate 5 s Instruments Metal System Trace: 149 command buffer submissions and 149 presentation callbacks for topppp during seconds 2–5 (~50/s). First presentation callback at trace +1,063 ms includes 923 ms of instrumented process creation. Not a cold launch measurement. Raw trace stays local at `target/baseline.trace`.
- WindowServer confirmed an on-screen window. Label appearance, manual close and energy usage remain unchecked. Next proposed experiment: isolate the recurring redraw, then repeat the same idle run and trace before adding UI.
