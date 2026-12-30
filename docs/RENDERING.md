# Scrolling independently of sampling

**Keep the last complete table interactive while sampling. Spend frame time on movement, not on preparing the next table.** A monitor needs low input latency while moving and no periodic animation at rest. A high FPS number when nothing moves would be a regression.

## What runs when

```text
3 / 5 / 10 s                    Sampler::capture → Latest { newest table, history, paths } → wake
                                 ↓
UI event / poll                 validate generation, apply, reorder if needed
                                 ↓
scroll / input                  Rune viewport → materialize visible rows
                                 ↓
window needs a frame            Rune → Metal → presentation timestamp
```

[Current handoff](../src/main.rs): the worker does OS reads **outside** the mutex. It does not own Rune elements. The UI takes ownership of a completed `Capture`, not a copy per frame. A slow consumer can skip intermediate tables without losing the bounded history of spikes. Pause generations and path versions reject stale results. Keep that distinction: data snapshots may be superseded, but commands, history gaps and identities must not disappear.

This isn't completely nonblocking. `State::poll` locks `Latest` even on an empty poll. Publishing makes a history point and can drop replaced data under the lock; consuming moves pending points under it. The UI also retires the old capture, reconciles pins and tree state, [filters and sorts indices](../src/view.rs), and commits the changed view. These are separate costs. A fast sampler does not guarantee a cheap UI commit. A slow sampler need not stall the UI.

[The overview](../src/view.rs) is memoized across unrelated changes, not across new samples. [Table virtualization](../src/view/table.rs) avoids constructing the entire table but still builds cells, formatted values, and accessibility labels on row mount. A re-sort can change most visible rows at once. `LiveText` lets the FPS label change without requesting a whole-view rebuild; that doesn't make shaping or presenting text free.

## Native performance snapshots

Record two clean committed revisions containing the same probe. Run `mise run performance:snapshot -- baseline` on the first and `mise run performance:snapshot -- candidate` on the second. Use an unlocked Mac, the same display, power and process load. Quit other copies. Leave the default CPU window uncovered and idle; counts cannot prove visibility. Then run `mise run performance:compare`. No release changes or network uploads.

Each slot under `target/performance/` holds `snapshot.json` ([schema](../scripts/profile/snapshot.schema.json)), `flame.svg`, `timeline.html` and `native.trace`. Keep all artifacts local: Instruments may include unrelated system activity. Archive a slot before replacing it. The comparison directory contains `comparison.json`, `report.html`, `report.md` and `differential-flame.svg`. The terminal prints the Markdown. The timeline shows the last six levels and a selectable full stack; search `disk_bytes`, `layout_text` or `proc_pidinfo`.

- Default: five fresh launches, each with a 4.5 s warmup and 30 s untraced measurement. Optional arguments after the slot: seconds (6–60, multiple of three) and repeats (3–20). Short runs are smoke checks. CPU is percent of one core; RSS and physical footprint are per-run means of 1 Hz readings. Reject failed/empty captures, missing loop scans, mismatched row counts and too few redraws/encoded frames. Run `mise run check` separately for semantic correctness.
- The optimized diagnostic copies the current source, retains symbols, prevents inlining at four sampler boundaries and forwards the Rust global allocator to System. `ops` records wall ns, units (rows for capture and processLoop; otherwise calls), actual thread-local Rust allocator calls and requested bytes including reallocations. The loop excludes initial vector/map reserves and disposal after the loop. Redraw, layout, text, paint and atlas scopes use Rune callbacks. Counts overlap; a free outside a scope does not cancel an allocation inside it. No calls observed is not a proof about other threads, native libraries or GPU resources. Hooks cost time; confirm wins on the shipping binary with `mise run bench`.
- A separate launch records Time Profiler and Metal System Trace together with Xcode 26. Self = leaf observations; inclusive = presence once per stack; subsystem = nearest recognized frame. Sample weight is 1 ms, not an exact function duration or call count. Host intervals run from command buffer creation to commit. Active GPU intervals match by process and command buffer. Stage durations can overlap. A stripped, missing or unsupported recording must not be used as evidence of zero work.
- Compare medians, absolute changes and ranges before tracing a regression to a function. Different contexts are rejected. Same revisions/executables, smoke runs, a >5% process volume shift or different median encoded counts suppress direction claims. Disjoint ranges are descriptive, not statistical significance. Differential width uses the maximum count for each path across both runs; color is the signed inclusive sample difference over equal requested durations. No adjustment for scheduler noise. Repeat before attributing a change.

## History storage cost

On M1 Max, a local replay of 10-core readings at simulated 3 s intervals compared main’s 64-point deque (41 active) to two reusable 121-slot histories. The first update requested 784 vs 42,592 Rust bytes. After 121 updates, the next 1,200 cost 1,200 allocations and frees vs none. In separate optimized runs without counters (eight alternating pairs of one million updates), median thread CPU for record and handoff was about 60 vs 39 ns/update. Extending the old deque to the same 121 readings gave about 62 vs 39 ns. No sampling or rendering included. Keep reuse for bounded history, not as a meaningful idle CPU optimization.

## Row hover: direct versus retained paint

`mise run profile:hover` builds two optimized, symbol-bearing diagnostic copies, differing only by `rune/retained-paint`. Run on a quiet Mac with Xcode 26 and cached dependencies. Under the printed `target/hover-*` directory, open `hover.svg` for a comparison or `{direct,retained}-trace/timeline.html` for searchable stacks. `runs.json` contains each step; `summary.json` reports median/min/max. Keep raw Instruments recordings local.

Each variant uses 2,000 invented rows, paused sampling, a warmed viewport and 120 simulated 120 Hz steps. Six pairs alternate launch order. Timings are thread CPU without Instruments; paint is **inside** frame, input is separate. The p95 is calculated per launch. Separate continuous Time Profiler runs illustrate stack paths, not equal amounts of work. The SVG selects four consecutive samples per variant for readable named functions. Columns aren't frames. Rune counts idle skips as keep hits too.

On M1 Max (macOS 15.7.7, `ff21795`, Rune `fdd556d`), crossing frame CPU fell from 162.56 to 59.27 ms per 120 steps, with 119 paints in both. Paint fell from 157.90 to 54.95 ms. Retained stacks show `keep_replay_clean → keep_copy_siblings` alongside ordinary `paint_node_box → paint_leaf_text`. Requested Rust bytes rose from 97,744 to 105,600; stripped arm64 size rose from 12,456,704 to 13,020,928 bytes. This headless test cannot establish native visual correctness, GPU cost, presentation or energy. Retained paint is enabled on main; the diagnostic removes it for the direct control. See [#22](https://github.com/vectorian-rs/rtipp/issues/22) for native follow-up.

## Native stack profiles

Run `mise run profile -- 30` on an unlocked Mac. Close other instances and builds, leave the 1160 × 740 default CPU window uncovered and idle, and repeat under the same power, workload and visibility. The task builds an optimized **unstripped** arm64 diagnostic under `target/profile/build`, outside the shipping build. It starts only its own child, warms for 6.5 s, measures process CPU and endpoint RSS/footprint without tracing for 30 s, then runs macOS `sample` at a nominal 1 ms interval for another 30 s. The argument sets both phases. No process rows, screenshots or app logs are exported. Keep raw diagnostic files local.

Each unique directory in `target/profile/` contains:

- `flame.svg` for people: open locally, read from the bottom up, hover for inclusive counts. Width means sampled wall stacks, not chronological time. Green is rtipp, blue is Rune.
- `summary.json` for agents: revision, source-dirty flag, binary digest, machine, power, untraced usage, counted and excluded observations, hottest leaves and top full paths. Compare resource deltas separately from stack counts; inspect callers before attributing a leaf.
- `stacks.folded` for full weighted paths. Symbols are demangled by Xcode's LLVM tools. Common waits are filtered by leaf name and reported separately; other blocked calls can remain. Sampling perturbs the process. Do not equate percentages of these stacks with CPU usage, GPU execution, power or latency.

Use [Brendan Gregg's flame graph approach](https://www.brendangregg.com/blog/2024-10-29/ai-flame-graphs.html) to locate a candidate stack, change one thing, then repeat. Unlike [GPU flame graphs](https://www.brendangregg.com/blog/2025-05-01/doom-gpu-flame-graphs.html), Metal calls here are host work only. Use Instruments Metal System Trace for GPU scheduling, `mise run scroll` for presentation timing, and `mise run bench` for repeated release measurements. A short profile is not a release benchmark.

### One-second sampling experiment (historical)

M1 Max, macOS 15.7.7, AC, Low Power Mode off, Rust 1.99.1. One run each, 30 s untraced then 30 s sampled, default three-second display updates. Baseline `0720dc8` versus the working tree with one-second collection. Digest prefixes identify the diagnostic executables.

| Full capture | SHA-256 prefix | CPU (% of one core) | RSS (MB) | Footprint (MB) | `__proc_info` / non-wait observations |
|---|---|---:|---:|---:|---:|
| 3 s | `4838e7163c54` | 0.63 | 79.61 | 63.21 | 194 / 315 |
| 1 s | `94a2a221c278` | 1.86 | 80.45 | 63.20 | 330 / 483 |

Both exceed the 0.5% idle goal. In the second profile, 121 observations explicitly include `proc_pidinfo` above `__proc_info`; 207 reach the leaf from the optimized worker without a visible intermediate caller. Don't assign those to a particular API. Next isolate per-process reads versus system telemetry with the same display cadence. No conclusions about power, long-term memory growth or scroll smoothness from this pair.

### From hot stacks to measurable changes

Use `mise run profile:sampler -- 18` to test whether hot process reads are worth changing. This is a separate optimized copy under `target/profile/sampler-*`, without a Rune window. Only that copy prevents inlining at `capture`, `process_rows`, `task_info` and `disk_bytes`. This preserves callers even when the kernel leaf is identical. In `summary.json`, `nearestSamplerFrames` counts each non-wait stack with a visible sampler frame once, at its deepest such frame. Missing frames stay unattributed. Use `stacks.folded` to check the actual callers, not just percentages.

1. Measure thread CPU for capture and disposal without tracing. Compare full collection, no per-process disk reads, and system only (no process enumeration, rows or path resolution). The last two intentionally omit data; neither is a shipping optimization. Use one capture per second. Back-to-back scans favored the second scan in the pilot. Run all six mode orders with one unmeasured baseline capture per block. The argument is the number of measured captures **per mode**, a multiple of six. `cpu.json` records nanoseconds by mode, plus min/median/max milliseconds. Deltas subtract matched positions in the same order block, not simultaneous samples or differences of medians.
2. In a separate process, collect full-only wall stacks for the requested number of seconds. Check whether the named frames agree with the untraced CPU experiments. The probe changes code generation; don't substitute its timings for the shipping app's.
3. Test a behavior-preserving candidate against the original using `mise run profile` and repeated release benchmarks. Preserve counter baselines, verified PID identity, unavailable values and chart density. Use fixed-work Rune checks for presentation changes, not sampler timings.

#### M1 Max sampler results at `48f1c20` with the diagnostic copy

macOS 15.7.7, AC, Low Power Mode off. Median thread CPU ms per capture; the last two columns are medians of matched differences.

| Samples per mode | Full | Without disk | System only | Full − without disk | Full − system only |
|---:|---:|---:|---:|---:|---:|
| 18 | 16.85 | 11.95 | 0.81 | 3.99 | 16.05 |
| 12 | 14.16 | 11.57 | 0.85 | 2.54 | 13.07 |

In the separate full-only traces, `disk_bytes` accounted for 139/215 and 119/176 `__proc_info` observations; `task_info` accounted for the other 76 and 57. But the disk CPU differences included negative pairs in both runs. The hottest wall stack alone is a poor estimate of recoverable CPU. Even the no-disk case exceeds the whole app's 5 ms/s idle CPU budget at one capture per second. Test process enumeration and task reads together before tuning chart rendering. The app subsequently returned to 3/5/10-second collection, with one chart slot per sample. The isolated diagnostic deliberately retains its one-second stress schedule.

## What to borrow

| Source | Useful mechanism | Limit for rtipp |
|---|---|---|
| [Fixed-step simulation](https://gafferongames.com/post/fix_your_timestep/) | Simulation and display have different clocks. Render the last complete state. | Never interpolate process counters or run catch-up OS reads. Use actual elapsed sample time. |
| [Unreal threaded rendering](https://dev.epicgames.com/documentation/en-us/unreal-engine/threaded-rendering-in-unreal-engine) and [Bevy pipelined rendering](https://docs.rs/bevy_render/latest/bevy_render/pipelined_rendering/struct.PipelinedRenderingPlugin.html) | Transfer render-relevant state across an explicit ownership boundary. Overlap work rather than waiting synchronously. | No need for a second world, per-frame copies, or a queue of stale process snapshots. Pipelining can increase latency. |
| [Chromium compositor](https://chromium.googlesource.com/chromium/src/+/main/docs/how_cc_works.md) and [Qt Quick scene graph](https://doc.qt.io/qt-6/qtquick-visualcanvas-scenegraph.html) | Move existing content while preparing changes. Keep synchronization short. Chromium can scroll an active tree before activating a pending tree; Qt synchronizes changed items with the render thread. | The closest analogy, not a claim that Rune runs Chromium's compositor. Newly exposed virtual rows still need real content, hit testing and accessibility. |
| [Metal CPU/GPU synchronization](https://developer.apple.com/documentation/metal/synchronizing-cpu-and-gpu-work) and [variable refresh](https://developer.apple.com/videos/play/wwdc2021/10147/) | Bound outstanding GPU work and pace to the display. | GPU resource buffers, drawable count and process snapshots are different queues. Don't triple-buffer all three or force a 120 Hz timer. |
| [Apple energy guidance](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/Timers.html) | Wake on events and let the display idle. | A real sample deadline is useful; polling for new samples from an animation loop is not. |

## Native diagnostic, not release evidence

Instrumented optimized arm64 copy of `f716e67`, M1 Max, macOS 15.7.7, AC, Low Power Mode off, 1160×740 pt, CPU List, default 3 s sampling, live data. Three launches rotated three 12 s phases: live, paused, and collecting but withholding new results. After 5 s startup, requested Rune frame-paced instantaneous scroll positions at 1,000 pt/s, resetting each phase. Measured the middle 10 s of each phase with actual Metal presentation times, offset observation, row-builder counts and UI-thread stage boundaries. Diagnostic only: this forces motion, records timing per frame, and doesn't reproduce native input or measure uninstrumented energy. Process count wasn't recorded.

Only two of nine windows had complete visible motion traces and active/nonhidden AppKit endpoints. Other phases lost exposure or never presented a full run; **no usable collection-only window**. This is not a matched comparison or evidence that pausing improves FPS.

| One complete window each | Presentations/s | Offset changes/s | Interval p95 / max | Longest UI redraw |
|---|---:|---:|---:|---:|
| Live | 113.6 | 113.5 | 16.67 / 16.67 ms | 25.68 ms |
| Paused | 119.9 | 119.8 | 8.33 / 16.67 ms | 5.86 ms |

In the live window, the four worker captures took 3.22–9.16 ms wall time **off the UI thread**. UI poll including acceptance and ordering took 0.175–0.259 ms on these updates. The frames containing these polls were more expensive:

| Live presented frames | Count | Row builder calls per frame | Rune runtime wall time | Runtime >8.33 ms |
|---|---:|---:|---:|---:|
| No row builds | 1,082 | 0 | ~0.58 ms median | 2 |
| Row builds without a sample update | 50 | 4–7 | ~7.3 ms median | 15 |
| Sample update | 4 | 40–47 | 12.60–15.46 ms range | 4 |

A row builder call isn't necessarily a unique row. Runtime includes other work, not just row building. The 25.68 ms redraw included 9.54 ms in drawable acquisition. Encoding and display overlap; a long redraw is not a presentation gap of the same duration. Neither complete trace showed sustained presentation rates in the teens. The displayed label itself was not recorded. **Investigate ordinary virtual-row mounts as well as refresh commits**, not just the sampler. Comparable motion with no sample updates also had different baseline timings across launches, so repeat before changing architecture.

## Where to experiment, in order

1. **Find out which frames miss deadlines.** Join [Rune stage, encoded and presented callbacks](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-host/src/app/observability.rs) by sequence for drawn frames. Track actual viewport changes, submit-to-present delay, skipped presentations and input times separately. A slow frame can affect adjacent presentations. `Runtime` includes nested stages: don't sum parent and child timings. Use a short Instruments trace for GPU/WindowServer waits. Compare the FPS readout enabled and disabled; it measures **all** window presentations, not scroll events.
2. **If row mounts dominate**, split commit/layout, text, glyph atlas, paint and accessibility costs before adding caches. Compare a static table with changing values in fixed order and with real reordering. Count row builds and key calls. [Rune's row APIs](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-el/src/el/virtual_rows/builders.rs) offer `virtual_rows_key_with` for short stack-formatted keys and `virtual_rows_version` to skip key enumeration *only when key order is unchanged*. Neither avoids building changed content. Never declare a sorted table append-only. Preserve `(pid, start)` semantics, selection, theme, zoom, pins, tree, sorting, paths and accessible names. Don't eagerly format thousands of offscreen rows.
3. **If only refresh commits hitch**, test a short bounded delay for automatic snapshot adoption during real viewport motion. Keep drawing the previous consistent snapshot, including its timestamp, until the first quiet opportunity or a hard deadline (try 100 ms from first pending result, never extend it on another scroll). Keep sampling and history uninterrupted. Never delay first load, pause, errors, search, selection, explicit sorting or inspection. A deadline must wake the UI even if scrolling stops. This shifts work; it doesn't solve continuous-scroll cost. Reject if it just moves a hitch or hides fresh data.
4. **Only if measured**, shorten lock scope by moving retired values out before dropping them. Don't substitute `try_lock` without guaranteed redelivery. Move derived work to the existing worker only if it is expensive and independent of interactive state; asynchronous sorting needs versioning and must not make typing wait on OS reads.
5. **Leave presentation to Rune.** Its [automatic drawable policy](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-host/src/window/surface/launch_drawables.rs) can promote from two to three under motion. Forcing two may reduce throughput. [Independent presentation](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-present/src/content.rs) is an opt-in single-direct-layer pose path, not a general virtual-table renderer. It cannot populate unseen rows or re-sort them. Stage instrumentation itself disables that path, so don't benchmark it using those hooks.

## Headless integration check

Use `mise run agent:all` to run the scroll report tests and these checks **sequentially**. Let builds and other benchmarks finish first. The suite does not launch a native window. Individual commands:

| Command | Checks |
|---|---|
| `mise run agent` | Pointer, wheel, keyboard selection and viewport geometry |
| `mise run agent:a11y` | Focus, Tree disclosures and visible keyboard selection at normal and maximum zoom |
| `mise run agent:interaction` | Hover on/off, scrolling, jumps, reversals, edges, selection and Tree; 120 fixed steps each |
| `mise run agent:refresh -- 700 current` | [R0–R9 and scroll control](../scripts/agent/refresh.md), including allocations. The suite also runs `legacy` and `version` at 700 rows. |
| `mise run scroll:work` | Fixed displacement, value-only and reordered updates with default and reduced overscan |

Native only: `mise run scroll` measures presentations; `mise run agent:refresh -- 700 current native` profiles refresh stages with an exposed window. Do not compare runtime frames to native presentations.

Run `mise run agent` to replay pointer moves, a 340 pt wheel input and keyboard selection on 2,000 invented rows. The isolated debug copy enables Rune tooling, replaces the sampler setup and seeds both state constructors. It checks contiguous visible rows, expected identities, selection in the accessibility tree and Rune warnings at four virtual times. The printed local directory contains the input script, trees and final replay trace. The shipping build is unchanged.

This is a functional check. Rune can force diagnostic frames at rest, and the virtual clock does not measure display cadence. Use `mise run scroll:work` for fixed-work CPU and counts, and the native application for presentation gaps and idle redraws.

### Combined handoff check

The toolbar measures app presentation FPS during scrolling, not offset changes per second. Match encoded and presented callbacks by sequence (up to 32 pending offsets). Only actual, increasing [presentation timestamps](https://developer.apple.com/documentation/metal/mtldrawable/presentedtime) advance the frame count. A change on either table axis records the timestamp and cumulative count. Divide the difference in counts by elapsed seconds, as in [Apple's presentation example](https://developer.apple.com/documentation/metal/mtldrawable/addpresentedhandler(_:)). Never count a discard or substitute a display-link target. A rate is not a [hitch measurement](https://developer.apple.com/videos/play/tech-talks/10855/); keep presentation gaps and movement gaps separate.

Five changes confirm motion. A stationary presentation inside the window counts, but cannot publish or postpone Last. After more than 200 ms without motion, intervening stationary presentations indicate a break; without them we retain the slow-frame confirmation path. A full second always resets the window. This infers activity from visible changes, not physical gesture phases. In a recorded 200 ms window, eight moving frames out of 22 presentations gave 35 changes/s but 105 presented FPS. The regression test preserves that distinction.

With the smaller overscan and stack keys together, the 700-row runtime fixture built 19 rows and formatted 152 fields for 13 visible rows on identical and offscreen-only updates (22/176 on the worker's original base). R6 with five-digit PIDs used 401 vs 1,801 Rust allocation requests and 20,578 vs 37,378 requested bytes for stack vs legacy keys. Version hashing removed key callbacks but not row builds or allocations. These are not retained bytes or a demonstrated CPU speedup.

One optimized 120-step pointer check took 162.3 ms of thread CPU crossing rows vs 2.26 ms with row hover disabled, both with zero commits, rebuilds and row constructions. This isolates a cost associated with hover, not its exact rendering stage. Hover remains enabled; the control is diagnostic only.

## Repeating the foreground comparison

Run `bun test scripts/scroll` for the report checks. For the native run, quit rtipp, finish other builds, use AC with Low Power Mode off, and run `mise run scroll`. Leave the Mac unlocked and the default 1160×740 pt window exposed and untouched for about four minutes after compilation. Don't switch Spaces or move the window. No Accessibility permission is needed. The task builds an instrumented copy under `target/scroll-XXXXXX/`, not the shipping app. Each source insertion requires exactly one match. A unique Cargo binary target prevents reuse of an earlier copy. Keep the local settings, per-launch traces and JSON together; do not share live process data.

Three rounds rotate five independent launches: Rune defaults with live updates (`baseline`), reduced overscan with live updates (`live`), normal pause (`paused`), collection continuing without publication (`collect`), and live updates with the FPS counter disconnected but its space reserved (`no-fps`). Compare baseline to live for overscan; compare the other three to live for attribution. Pause and withholding start after four seconds. The probe requests 1,000 pt/s for seven seconds; the report uses presentations from 5.5 to 11.5 seconds after initialization. The probe alone schedules diagnostic wakes. It records counts, not process names, paths or identities.

The runner checks power, lock, other builds, main display scale and maximum Hz at launch boundaries. Native focus events, presentation coverage, observed table offsets and expected capture/update counts gate each window. A failure stops the series; inspect the trace, especially any gap over 250 ms, rather than silently dropping a possible stall. These checks cannot prove full exposure or exclude interference between checks. Inspect process counts and host conditions before comparing runs.

- Presentation intervals and redraw-end-to-presentation delays are in ms. The latter is not input latency. The report joins presentations to the last draw attempt for that sequence. It separates frames containing a UI update from other frames with row builds and reports nested stage times separately. An absent stage contributes zero observed time, not proof the underlying work was free. `label` records changed Rune LiveText at draw time, not a screenshot or proof of display.
- CPU is percent of one core over an approximately aligned six-second host interval measured from process spawn. CPU ms per viewport change is approximate. RSS and footprint are endpoint bytes, not idle memory. Compare medians and ranges; don't infer power, actual trackpad latency or GPU time from this script.

### Investigating a low FPS label

For a single-page review and agent JSON, run `mise run performance:view -- <numbered-run-directory>` after a scripted run. See the [evidence chain, worked example and tooling priorities](PERFORMANCE.md). The report distinguishes movement intervals, all presentations and scanout counters. Keep gestures separate.

Use the same foreground conditions as `scroll`. The following tasks build **diagnostic copies only**. Keep the local `target/frames-*/` directory private: Instruments can record other system activity. Do not compare traced timings to untraced timings.

| `mise run scroll:frames -- …` | Question |
| --- | --- |
| `gesture` | Scroll continuously, then flick, reverse, and try short separated bursts. Repeat with sampling paused. Quit with ⌘Q within three minutes. Does a low `publish` window contain repeated long intervals or one gap? |
| `script` | Can a fixed 1,000 pt/s path reproduce it without trackpad input? Check the middle six seconds, not launch or rest. |
| `trace` | Which **running** main-thread stacks fall inside redraws ending in normal (≤12.5 ms) vs late (≥25 ms) presentation intervals? |
| `trace-paused` | Repeat with sampling paused during scripted motion. Verify the mode and focus before comparing with `trace`; native validation is pending. |
| `metal` | Same scripted motion with Time Profiler and Metal System Trace. Inspect matched command buffers separately from presented frames. |
| `compare double` | Does explicitly limiting Rune to two drawables change acquisition delays, misses and movement cadence? |
| `compare damage` / `compare large` | Does partial damage activate, first with the default backing cap, then with large backings allowed? Check `partialWhole` and fallback reasons before interpreting cost. |

Each comparison runs four alternating pairs against the shipping configuration. Check exposure, effective frame latency after launch, row counts, power and display mode. Focus checks cannot prove the window was uncovered. Inspect `events.log` by sequence and `report.json` for actual movement gaps, label windows, refresh associations, stage times (µs), and counter deltas between first and last observations. Missing telemetry is not zero. Scroll notifications are not physical gesture boundaries. A long movement gap can include stationary presentations; an isolated 33 ms interval is not sustained 30 FPS.

Poll can finish before redraw starts. Mark the first successfully presented draw ending after an update as a refresh, even if stationary; a discard does not consume it. This is a timing association, not proof the update caused a gap. For movement frames, `betweenDraws` runs from the preceding presented draw’s end to this redraw’s start. For the first scroll dispatched in that interval, `dispatchToRedraw` measures from Rune dispatch completion to redraw start; `inputToDispatch` needs a usable platform timestamp. These are not measurements of physical input latency.

In one real gesture recording before the FPS correction, 50 movements followed a presentation interval ≥24,999 µs with a movement gap ≤50 ms. Two followed updates, 19 spent over 8.33 ms in Paint, and nine of those 19 built no rows. Of the 11 intervals over 33 ms, nine had 30.77–52.47 ms between draws but only 0.56–2.70 ms of redraw. Dispatch finished 0.15–0.62 ms before those redraws; the recording lacks platform input timestamps. The other two redraws took 24.53 ms (17.52 ms Commit after an update) and 22.93 ms (13.99 ms Paint without an update). This mixed-size session cannot establish a controlled rate or identify individual functions.

For an interactive view, [open the trace in FlameScope](PERFORMANCE.md#inspect-a-time-range-in-flamescope).

`timeline.json` contains symbolicated samples in Instruments time (ns); divide by 1,000 and add `clock.offsetUs` for probe time. Two 16 ms CPU markers outside motion estimate that offset. Reject weak or inconsistent markers. Exclude samples within 1 ms of redraw boundaries; short redraws can have no eligible samples. Sampling misses blocked time, and work queued earlier can delay a later presentation. Never add nested stages or infer a cause from stack frequency alone. Confirm with a repeated single-change comparison and the expected change in the suspected mechanism.

### Overscan in 0.1.0

The pinned [implementation](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-el/src/el/virtual_list.rs#L340-L358) uses 0.75 viewport per side with a 0.35 edge, despite older builder prose. rtipp uses 0.5 and 0.1: same nominal 0.4 travel between refills, less margin on fast reversals. In the 2,000-row Rune test at 1160×740, the first midpoint jump settled with 32 → 26 mounted process rows and 738 → 630 layout nodes. Cumulative commits after jumps to indices 1000, 1980, 20 and 1000 were 20 → 9. `VirtualFill::Lazy` didn't further reduce those counts and was omitted. These are headless work counts, **not** speed or power results. Check fast reversals and keyboard navigation on hardware before accepting the smaller margin.

## Fixed work and native cross-check · PR #18

`mise run scroll:work` runs the optimized instrumented copy **without a native window**. Quit other builds first. It alternates defaults (A) and the smaller overscan (B) in AB/BA/AB pairs, with fresh Rune runtimes at 1160×740, 2× and 2,000 invented processes. Start 10,000 pt down the table, warm up for 30 frames, then drive exactly one frame per input. The scroll case sends 360 wheel steps of 8 pt. The other cases apply 32 captures each, changing values in fixed CPU order or rotating that order by 17 positions each time. Input construction is outside the measurement; application, retirement of old data, sorting and Rune frame work are inside it. The fixture checks distance, final order and that commits and row builds occurred.

Use the operation counts first. `CLOCK_THREAD_CPUTIME_ID` measures CPU consumed on the calling thread, not elapsed time waiting for scheduling, the sampler, other threads, Metal or the display. Frequencies, core placement and instrumentation can still change CPU cost. Node counts are end snapshots, not total visits. Neither a fixed simulation step nor the CPU times below are FPS.

| Fixed workload | Row builds A → B | Commits A → B | Final layout nodes A → B | Median total thread ms A → B (range) |
| --- | ---: | ---: | ---: | ---: |
| 2,880 pt scroll | 80 → 80 | 80 → 80 | 650 → 542 | 175.3 (175.2–183.8) → 155.2 (154.3–155.5) |
| Values only | 1,024 → 832 | 32 → 32 | 740 → 632 | 90.2 (89.5–93.2) → 85.6 (83.1–86.3) |
| Reordered | 1,152 → 1,024 | 32 → 32 | 812 → 740 | 148.3 (147.0–148.9) → 140.7 (140.1–145.5) |

First three pairs on M1 Max, macOS 15.7.7. A second three pairs with stricter workload assertions repeated the counts; median total thread ms were 177.9 → 155.5, 89.9 → 84.4 and 146.4 → 142.7 respectively. The smaller buffer reduced work per refresh, not the number of refresh commits. Reordering remained more expensive than changing values. No additional application thread, row cache, delayed adoption or change in sampler cadence is justified by these data.

### What the user can see

- [15 foreground launches](https://github.com/vectorian-rs/rtipp/pull/18#issuecomment-8148917430) at `8aed42a`, before the FPS change: median presentations/s 104.2 → 105.0, with overlapping ranges. Each setting had one gap >33 ms across its three live windows. Ordinary mount runtime p95 improved, but the median slower refresh runtime per launch went from 12.81 to 19.50 ms (only two updates per launch). Lower fixed-work CPU does **not** establish a smoother refresh or lower power.
- In a separate trackpad trace, grouping wheel events ≤50 ms apart into bursts lasting ≥500 ms gave five bursts, three with gaps >33 ms. Six such gaps in total, worst 41.67 ms. None of the frames ending these gaps built rows; five changed the vertical offset by at most one point. These included near-stationary input, not six proven visible stalls. Earlier frames and presentation scheduling can also matter. Check the [0.1.0 goals](PLAN.md#working-bounds-and-stopping-rules) with real input, not only the script.
- Replaying the same 1,778 presentation timestamps through both counters produced five changes to 15–17 FPS before and none after. Three followed ~208 ms gaps. Four intervals spanning more than the rolling window now need another window of sparse presentations before publication. This distinguishes isolated gaps from sustained low cadence without a minimum FPS. It delays slow readings and is still a timestamp heuristic, not gesture detection. A synthetic 80 ms cadence still reports 13 FPS. Replay is not a native verification of the new label.

## Decision rule

At 120 Hz a nominal interval is 8.33 ms; at 60 Hz it's 16.67 ms. [Apple's roughly 5 ms main-thread guideline](https://developer.apple.com/documentation/xcode/improving-app-responsiveness) is a diagnostic target, not a guarantee. Report p95/p99 and maximum intervals, [hitch time per second](https://developer.apple.com/videos/play/wwdc2020/10077/), and input-to-visible latency, not just average FPS. Use actual expected presentation deadlines when available, not a universal 8.33 ms threshold on an adaptive display.

Repeat with an identical motion path, live vs paused vs collect-without-publishing, then real trackpad scrolling. Use three or more complete foreground runs per condition and rotate order. Verify display mode, focus, exposure, lock and power. Compare process CPU time per second **and** per moving presentation, GPU active time, wakeups, RSS, footprint and return to idle. Stop at stable available cadence if a change costs more energy or complexity without a repeatable user benefit. See [working bounds](PLAN.md#working-bounds-and-stopping-rules).
