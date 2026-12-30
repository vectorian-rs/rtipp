# rtipp — 0.1.0 release plan

## Assignments

**0.1.0 is the baseline.** See the [release measurements, open checks and two 0.2.0 workstreams](BASELINE-0.1.0.md). Performance and file-layout optimizations belong to 0.2.0. No active worker assignments. The earlier assignments and checklists below are historical, not release signoff.

### Archived assignments

**[PR #19](https://github.com/vectorian-rs/rtipp/pull/19) · baseline `8508986`.** PM owns the separate [eight-experiment matrix](EXPERIMENTS.md) on `perf/experiment-matrix`. Run one comparison at a time; user selects the combined candidate. Coordinate timing with the PM: no concurrent builds or benchmarks during native measurements.

1. [ ] **PM — baseline and integration.** On `perf/independent-sampling`, verify cadence, gaps and pause/resume. With no competing instances, capture visible 3 s snapshots and separate release CPU, RSS and footprint. Reject missing renders. Compare the candidate under matching conditions before accepting a change.
2. [x] **Worker 1 — process names.** Handed off `266474f`, preserved in `../rtipp-names` (detached) and `.git/inline-names-266474f.bundle`. Test the [22-byte design](#retired-experiments) in `src/sample.rs` and `src/sample/tests.rs`; only necessary name caller/fixture adjustments in `src/view.rs`, `src/view/{table,tests}.rs` and `scripts/agent/{fixture,refresh}.rs`. No new dependencies. Verify UTF-8 boundaries, long and recovered names, PID reuse, search, ordering and accessibility. Report row size, allocations and frees including teardown on equal inputs, tests and tradeoffs. Commit locally; do not merge or push.
3. [x] **Worker 2 — hover attribution, read-only.** Handed off; retained paint enabled in `b5a4a97`. On `perf/independent-sampling`, inspect the existing interaction probe, table and pinned Rune source. Contrast row crossings with hover on/off and within-row motion. Trace invalidation to layout/paint, distinguish measured work from hypotheses and identify the smallest discriminating test. Preserve hover. No edits, branch or PR. Coordinate any replay with PM.

Workers are idle. PM owns shared docs and integration. No worker builds during measurements.

- #9–14: process tables, GPU and network readings, CPU tree, themes, history storage and UI simplification. Tree cycle handling was simplified in `6d7a49a`.
- [#17](https://github.com/vectorian-rs/rtipp/pull/17): sequential native benchmarks, not a runtime optimization.
- [#15](https://github.com/vectorian-rs/rtipp/pull/15) and [#16](https://github.com/vectorian-rs/rtipp/pull/16): dotted history, informational GPU card after Storage and linked title. The dedicated GPU screen stays out of navigation. Per-app GPU usage is unverified and out of scope.

## 0.1.0 scope and order

**Release goal:** identify a busy process, see whether a spike persisted, and follow it without confusing system readings with process activity. This checklist governs release scope; the prototype milestones below are verification notes, not additional feature commitments.

1. [x] **Integrate monitoring and controls.** CPU, Memory and Storage process tables; GPU and System & Network summaries; CPU List/Tree; four themes.
2. [x] **Retain 121 fixed chart slots.** Each 3, 5 or 10 s capture advances one slot. Keep history across pauses and reserve a gap on recovery. No process tables in history.
3. [x] **Display trends.** Per-core CPU and aggregate receive/send histories use existing samples. CPU, Memory, Storage and GPU summaries use current utilization meters. Measure incremental cost on a quiet host before release.
4. [ ] **Freeze features and verify the candidate.** Run the native walkthrough below and the Phase 1 lifecycle cases. Compare readings over matching intervals. Block release on incorrect attribution, stale updates, selection jumps, inaccessible controls, continuous idle redraw, data leaks or a worker surviving quit.
5. [ ] **Measure and release.** Run [checks](#checks) and Phase 2 on the exact candidate. Record per-view idle CPU/RSS and paused CPU, size, startup and scrolling against the [targets](#measurement-protocol). Investigate regressions and document any accepted misses. Confirm Cargo and bundle versions, tested OS versions, notices and known limits. After user review, tag the approved main commit `v0.1.0` with build/run instructions. This is a source release, not a signed distribution.

### Retired experiments

- **Keep the integrated work.** `c380e81`, `22bf3cb` and `34d908c` are in #18: presented viewport changes drive FPS, PID keys use stack storage, and the [interaction and refresh probes](RENDERING.md#headless-integration-check) distinguish remounts from full rebuilds. Use conditional updates for scripted jumps. Row crossing was expensive even with zero builds; profile Rune paint before changing hover. The review prompts from `a67163d` already match the tracked files.
- **Do not replay #8 wholesale.** `4def8cc` and `bf5645d` overlap `f47d9f9` (ASCII matching, in-place pin ordering). `field_value` already appends accessible details and moves formatted metrics into cells (`5f54237`); it still clones the visible name. Faster collection does not imply cheaper rendering.
- **Avoid retention without evidence.** The aligned process buffer (`0969fa4`) saved one allocation but not measurable CPU in the [earlier trial](#results). Rotating tick maps (`79d36ac`) would now need to clear CPU **and disk** baselines for vanished or reused identities. Boxed paths and reserved maps (`0043f89`) warrant a full-path workload, not default idle. Do not mix the status/start representation change (`c380770`) into a name experiment.

**Next experiment: inline short names (`ae941e6`), not whole-row caching.** Local arm64 replay at `2003e44`, Rust `opt-level=z`: copy the same 855 already-resolved names into a fresh vector of current-layout rows, other fields defaulted. Count Rust allocator calls including the vector, check every UTF-8 name for equality, then drop the vector. Long names use `Box<str>`. No names recorded. Three passes agreed for the current, 22 and 32 byte cases.

| Storage | Bytes/row | Allocations | Requested bytes |
| --- | ---: | ---: | ---: |
| Current `String` | 184 | 856 | 170,947 |
| 22 inline bytes | 184 | 200 | 163,704 |
| 23 inline bytes | 192 | 174 | 169,946 |
| Original 32 inline bytes | 200 | 86 | 174,339 |

Test 22 bytes first: 656 fewer calls without growing the row on this compiler. This isolates ownership, not OS reads, basename recovery, CPU or RSS. Compare against the same `String` baseline including teardown, search and sort. Check multibyte boundaries, invalid UTF-8 replacement, verified long names, PID reuse and accessible labels. Keep only a repeatable end-to-end benefit without memory or interaction regression.

### After 0.1.0, in priority order

| Priority | Candidate | Decision before shipping |
| --- | --- | --- |
| 1 | Memory pressure, swap and process footprint | Validate against comparable macOS readings; keep footprint distinct from RSS. |
| 2 | Interface rates, cumulative traffic and interface search | Reuse existing counters and handle interface changes without spikes. |
| 3 | Process family totals and filters | Start with status and usage filters; validate parent identity and explain overlapping RSS before family totals. |

Lower priority: virtual memory, performance/efficiency core grouping, multi-term search, port ownership lookup and interactive chart inspection. Intentional product differences are not backlog items.

### Native walkthrough

Use the [checked app bundle](#checks). Record the revision, hardware and pass/fail/unknown for each case. Use invented data for shared evidence; never share live process data.

- [ ] Switch CPU, Memory and Storage using keyboard and pointer. Check default sort, reselect, pins, selection, search and pause. GPU and System & Network must not act as table selectors. Check disk activity against controlled I/O and GPU at idle and under load; inaccessible readings must differ from zero.
- [ ] Check the first CPU sort, Parent PID, Full path, narrow scrolling, Unpin and the Activity Monitor shortcut. Follow a selected process for three updates. In Tree, expand and collapse, sort siblings, pin a child, search and clear; verify no duplicates or selection jumps.
- [ ] Check all palettes, focus and maximum zoom. Verify GPU shared memory and Load alignment, including large values. Trends must not hide values or crowd out the table.
- [ ] Change cadence, pause, search and sort frozen data, resume after short and >120 s pauses, then sleep/wake and quit. Check fixed spacing, retained history, gaps and recovery against the [spec](SPEC.md).

## 0A — measure Rune before building the table

- [x] Create one root Cargo binary with only `src/main.rs` and a lockfile. The PM initialized `main` and excluded `/target/` and the local `neohtop/` reference from Git.
- [x] Open a native window with one label. Only dependency: [Rune](https://github.com/anomalyco/rune/tree/fdd556d06cf154b9c5667f1b04d272b6dcada424) pinned to `fdd556d06cf154b9c5667f1b04d272b6dcada424`. Disable defaults; try `metal-backend`, `uber-shaders` and `accessibility`. Check the pinned `examples/launch-floor` for startup and fonts. Add only proven needs.
- [x] Run [checks](#checks). Record stripped bytes, launch to first paint, idle RSS/CPU, resolved features and native Metal activity under [results](#results). Mark unavailable measurements explicitly. No table, simulated data or `sysinfo` yet.
- [x] User reviewed the baseline and prioritized a working prototype over further tuning.

## 0B — prove the UI

- [x] Add `text-edit` and `virtual-list` as needed. Build the summary and controls, then the table.
- [x] In `src/main.rs` and `src/view.rs`, render the specified window with 2,000 deterministic invented rows. Include long and non-ASCII names, ties, zeros, unknown values and a multi-core process. Use Rune’s `virtual_rows`. Wire search, sort, selection, pause and 3-second simulated changes. Do not design a provider interface around fake rows.
- [ ] Exercise the fixture with Rune’s development-only `--tree`, `--snap` and `--script` support. Verify focus, search, sort and scrolling across a refresh. Check keyboard navigation, font coverage and Metal presentation on the real Mac. Do not ship the fixture or headless tools.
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

- [ ] Run the checks below. Exercise the full [spec](SPEC.md) with the native release build, including narrow windows and keyboard-only use. Confirm no privileged prompts, outbound traffic, live data in logs or worker surviving close.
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
BUILD_REVISION=$(git rev-parse HEAD) mise run bench > target/bench.jsonl
```

Confirm arm64 only, the intended minimum OS and release features. Inspect actual shipped bytes, not `target/` or the lockfile. Verify the app on hardware; a successful compile is not a GPU check.

Run `mise run check:lifecycle` separately. It reads the live process table without printing it, verifies two samples and the arrival and exit of a short-lived child, pauses past a deadline, resumes and checks worker shutdown while paused. On hardware, also pause and resume rapidly, sleep and wake the Mac while sampling, then quit while waiting. Look for stale updates, catch-up bursts, lost selection or a lingering process.

## Measurement protocol

For the separate native window investigation, see the [reproduction steps and decision rubric](memory/README.md) and [2026-12-27 results](memory/2026-12-27-result.md). `mise run memory` compares five short-lived controls; it does not replace release measurements.

Use the M1 Max on macOS 15.7.7 as the first baseline. Record the chip, OS, display refresh rate, power mode, Rust/Rune versions, release profile, row count and whether data is simulated or live. Quit other rtipp instances and stop concurrent builds. Keep window size, visibility, power, workload and 3-second cadence fixed. Report median and range across three launches; keep RSS and physical footprint separate. Do not include process names or live screenshots in results.

For visible runs, open the just-built `target/rtipp.app` and set the state manually. Run `mise run bench:visible -- idle` or `mise run bench:visible -- paused`, then focus the default window within 30 seconds and leave the pointer outside. Use `mise run bench:visible -- idle 10` for a ten-minute memory series. The tool attaches without closing the app. It checks power, competing builds, window bounds, overlap and focus roughly every two seconds; short disturbances can escape detection. Mode is operator-reported, not detected. After 31.5 s warmup it reports one run, including one [RSS, footprint] byte pair per second. Repeat on fresh launches; minutes within a run are not independent launches.

### Working bounds and stopping rules

These are engineering goals, not physical limits or a release pass. Keep the original thresholds visible for comparison. Where evidence is incomplete, use the working range to prioritize effort; confirm any relaxation of release criteria at review. The earlier idle measurements predate the FPS readout.

| Measure | Working goal | Evidence and how to verify |
| --- | --- | --- |
| Stripped executable | <15 MB | Prior release 12.44 MB. Check shipped bytes separately. Stop chasing size below budget. |
| Idle CPU | <0.5% of one core both visible and hidden | Prior hidden 0.36–0.38%. Measure visible, obscured and hidden separately; never pool states. |
| Paused CPU | <0.1% of one core at rest | Hidden diagnostic ~0.06%. Verify actual pause and resume on the release, no input or blinking caret. |
| Idle memory | <100 MB RSS without continuous growth; <75 MB footprint; <80 MB RSS desirable | Three short AC launches: empty Rune 68.89–72.44 MB RSS, full app 81.60–86.53 MB. Original <50 MB RSS is below these controls, not a reason to remove functionality. These are observations, not a lower bound. |
| Cold launch | <500 ms to a usable table | Separate cold and repeat launches. A first draw is not a usable table. No need to wait for a CPU delta. |
| Search | <16 ms on 2,000 invented rows | Time input through order ready for paint. Check visible response separately. Stop optimizing sub-ms filtering unless it causes a measured hitch. |
| Scrolling | ≥100 presented FPS during ordinary sustained scrolling on this M1 Max at 120 Hz; follow the available cadence at 60 Hz | Verify actual viewport movement across refreshes and reversals. Report real gestures separately from scripted runs. |
| Hitches | No recurring presentation gaps >33 ms during ordinary interaction | Count gaps, p95 and worst interval during active motion, not between gestures. Compare UI thread CPU and work counts separately from presentation timing. |
| FPS accuracy | Distinguish motion from inactivity without masking sustained low rates | Replay gesture pauses and slow frames; compare the native label to presentation timestamps and verify Last at rest. |
| Unchanged window | No unnecessary rendering without interaction | Allow actual data changes and the transition to Last. Verify visible, paused and occluded traces settle; check energy and wakeups. |
| Accessibility | Complete the acceptance workflow by keyboard | Verify focus, search editing, tree disclosures, sorting, pause and selection across refreshes. Check zoom, all themes and reduced widths. A faster build cannot compensate for a regression. |
| Stability | Bounded memory; no sustained growth after warm-up | Compare equal idle windows after 10 min, 1 h and 8 h with a stable workload. Investigate >5 MB retained growth or a continuing upward trend. Repeat after scroll/search/resize. Check heap, RSS and footprint separately before diagnosing a leak. |

For steady-state CPU and memory, warm up 31.5 s, then measure 60 s without interaction per launch. Verify actual visibility and screen lock. `mise run bench` measures live idle only. For noisy comparisons alternate builds and measure CPU time per refresh as well as elapsed time.

**Stop when the goal is met and the interface works.** If the result is within run-to-run variation or only improves a synthetic case, keep the simpler code. Before chasing a miss, compare an equivalent Rune control to identify the part we can change. Keep tests near their subject; large suites can live in adjacent `tests.rs` modules. Split production files by independent behavior, not line quotas or one trait per file.

## Results

**Release size and memory · 2026-12-27.** M1 Max, macOS 15.7.7, arm64, AC, Low Power Mode off. Three alternating launches per profile, default CPU List, 3 s refresh, 31.5 s warm-up + 60 s measured. Screen locked; AppKit reported hidden and inactive at both endpoints and every 10 s. Median (range), decimal MB. Compare only within this series, not to the non-frontmost runs below.

| Revision | Stripped bytes | Hidden CPU, % of one core | RSS, MB | Physical footprint, MB |
|---|---:|---:|---:|---:|
| `203f9a3` · `s` | 18,246,672 | 0.3339 (0.3238–0.3892) | 82.20 (81.83–82.33) | 65.13 (64.84–65.15) |
| `3f99fa7` · `z` | 12,440,016 | 0.3734 (0.3616–0.3849) | 79.97 (79.27–79.98) | 65.14 (62.86–65.52) |

- Keep `z` for size (−31.8%), not as a CPU improvement. It retains full text, Metal, accessibility and unwinding. `text-system` alone gave 14,687,856 bytes but broke search hit testing: three clicks gave byte offsets 0/0/0 instead of 0/3/7. The regression test now covers this.
- Separate foreground snapshots at ~7 s with `s`: even an empty 1160×740 Rune window without sampling used 73.65 MB RSS vs 88.03 MB for the diagnostic live view. Reducing the live window to 720×360 cut resident IOSurface from 26.8 to 8.1 MiB but RSS only to 84.89 MB. These metrics do not add up to RSS. Keep the default window size. The RSS goal remains open.
- A `z` diagnostic toggled pause after two captures: hidden CPU 0.0612% (0.0612–0.0620%) across three launches. Not a normal release pause check. Before lock, one scripted `s` run per cadence delivered about 60 and 103 presentations/s at 60 and 120 requested updates/s respectively. The screen locked before candidate scrolling could be measured. Repeat foreground CPU, pause and 60/120 Hz traces on an unlocked display before signoff.
- A temporary process buffer saved one allocation per warm capture (751,616 → 217,016 requested bytes on 756 rows with `s`). Median thread CPU overlapped across alternating batches (1.315–1.369 vs 1.317–1.336 ms). Do not retain a half-megabyte scratch buffer without a demonstrated benefit.

**Search and pins · 2026-12-27.** M1 Max, macOS 15.7.7, arm64 release, AC, Low Power Mode off. Default CPU List at 1160×740, 3 s refresh. Three sequential launches per revision, 31.5 s warm-up + 60 s measured each. Median (range), decimal MB. Not frontmost at the end of each run; visibility throughout was not controlled.

| Revision | CPU, % of one core | RSS, MB | Physical footprint, MB | Stripped bytes |
|---|---:|---:|---:|---:|
| `7b0697c` | 0.5124 (0.4525–1.0051) | 87.99 (86.55–89.54) | 40.78 (38.98–48.89) | 18,246,688 |
| `f47d9f9` | 0.4113 (0.3825–0.4384) | 87.96 (87.94–87.98) | 40.45 (40.14–40.77) | 18,246,672 |

A return run of the frozen baseline measured 0.4306% CPU. No idle speedup established. RSS and executable size remain over target. In a separate VM snapshot, IOSurface accounted for 26.8 MiB resident; do not subtract this from RSS. Warm capture on 751 rows took 1.38 ms median thread CPU; isolated task and disk reads took 0.51 and 0.47 ms respectively.

Temporary allocation-counting probes used 2,000 invented rows (250 non-ASCII), 31 batches of 20 query replacements or 15 reorders. In two runs per build, median `WORKER` search through filtered order fell from 127 to 65 µs (2,005 → 255 allocation calls); 10-pin reorder fell from 312–326 to 173–179 µs (16,000 → 0 scratch bytes). These are batch averages, not visible latency. The experimental build also included a tree change not exercised by these flat cases; that change was not retained.

A baseline diagnostic build toggled pause after two samples: median 0.0030% CPU across three launches. First nonempty table draw took 88.51–92.71 ms on those launches. Neither verifies release pause or cold launch. Scripted scroll runs did not reliably stay visible. Still verify foreground and background separately, other views, native pause, cold launch and 60/120 Hz scrolling.

**Pre-chart baseline · M1 Max, macOS 15.7.7, arm64 release, 3 s refresh.** Sequential live default-view runs, 30 s warm-up and 60 s measured each. Run order: current, previous, current, previous, current. Values within each row follow that order.

| Revision | Mean CPU per run (% of one core) | Mean RSS per run (decimal MB) | Stripped executable (bytes) |
| --- | --- | --- | ---: |
| `7758d32` | 0.9829, 0.8830 | 97.44, 93.76 | 18,163,696 |
| `b4b707f` | 2.7492, 0.8497, 0.9163 | 93.57, 96.11, 95.53 | 18,163,712 |

Current medians: 0.9163% CPU and 95.53 MB RSS. CPU, RSS and executable size all exceed the initial targets. Keep the high first reading; these runs do not establish a regression or improvement. Display, visibility, power mode and workload were not fully controlled. Repeat on the release candidate; paused CPU, energy, launch and interactive latency remain open. Cargo and the local bundle report 0.1.0; the bundle and executable declare macOS 15.0, not yet tested on that version.

**Process row allocations · M1 Max, macOS 15.7.7, Rust 1.99.1.** Compared `src/sample.rs` at dfb64cf (identical at 72f64f8) with f1b1375. A temporary `rustc -O` harness counted allocation calls and requested bytes through a `System` allocator wrapper. Each pass built 726 invented rows with 119 boundary names and 103 successful simulated basename lookups. Full path was off and nothing was selected. One cold pass and two warm passes used the same sampler; both warm counts matched.

| Row construction and name resolution | Before | After |
| --- | ---: | ---: |
| Cold allocation calls | 1,907 | 959 |
| Cold bytes requested | 200,054 | 183,045 |
| Warm allocation calls | 1,682 | 727 |
| Warm bytes requested | 135,889 | 89,868 |
| Bytes retained after dropping the capture | 28,244 | 39,155 |

Reusing the candidate map kept 10.7 KiB more between passes. Warm allocation calls fell 56.8%, including one avoided status string per row. These counts exclude OS collection and rendering; they do not measure app RSS, CPU or energy. `mise run check` passed on the integrated branch (26 tests).

**Overview and selected-process details · local M1 Max, macOS 15.7.7.** `mise run check` passed (14 tests). Checked invented long-path previews at 1160×740 (15 pt) and 720×360 (20 pt). Still check native interaction.

- Paired sampler mean: 3.10 → 1.11 ms with batched BSD fallback and network counters. No missing or mismatched stable processes in the comparison; interface totals fell between adjacent sysinfo reads.
- Sequential `scripts/bench.ts` repeat, 30 s warm-up + 60 s idle, 3 s refresh: overview baseline 0.483% of one core / 83.5 MB RSS; release with details (SHA-256 prefix `f8937a6c`, 18,080,528 bytes) 0.417% / 78.7 MB. Size and RSS still miss. Earlier runs varied widely (0.800% baseline, 4.016% sampler-only variant); repeat before treating the idle target as reliable.
- Exploratory pre-batching builds: paused 0.033%, Rune memo 0.267%, opt-level 3 0.600% (21.43 MB). No isolated repeat for memo or compiler settings; keep size optimization and no extra cache for now. Discard the minimized result: the test window remained on screen in a visibility check.

**Live prototype.** Release: 18,047,312 bytes, arm64, deployment target 15.0. Rune text-full, text-edit and virtual-list for text rendering, search and the process table. sysinfo 0.35.2 for system CPU/RAM; macOS proc_pidinfo for process readings to avoid collecting arguments and environment. Formatting, seven tests, Clippy and locked release build passed. WindowServer reported one on-screen window; no live capture shared. Manual interaction, accuracy, accessibility, redraw and energy checks remain open.

**0A · 1a31448 · static label · [history](../benchmarks.jsonl).** M1 Max, macOS 15.7.7, 50 Hz, low power off, Rust 1.99.1, stripped release. Rune defaults off; `text-system` enables native text instead of the lean no-op glyph path. No CPU boot renderer or runtime WGSL compiler in the resolved features.

- 12,468,544 bytes (passes). After 30 s warm-up, 60 s mean: 77.22 MB RSS and 8.30% of one core (both miss). No sampler or process rows.
- Separate 5 s Instruments Metal System Trace: 149 command buffer submissions and 149 presentation callbacks for topppp during seconds 2–5 (~50/s). First presentation callback at trace +1,063 ms includes 923 ms of instrumented process creation. Not a cold launch measurement. Raw trace stays local at `target/baseline.trace`.
- WindowServer confirmed an on-screen window. Label appearance, manual close and energy usage remain unchecked. Next proposed experiment: isolate the recurring redraw, then repeat the same idle run and trace before adding UI.
