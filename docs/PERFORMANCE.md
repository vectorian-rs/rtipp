# rtipp performance engineering

**Start with a user-visible symptom.** Trace it through measurements to a short list of experiments. A proposed fix needs a control, a predicted change in the suspected mechanism and a better user outcome. A faster kernel call, fewer allocations or a narrower stack alone is not a win.

## Fast feedback

Before editing, check [previous experiments](EXPERIMENTS.md) and open PRs. Rank plausible opportunities by evidence and expected user benefit. For each, state the mechanism, competing explanation, trade-off and smallest test that could distinguish them. Leave unsupported speedup estimates unknown. [Verify activation](PLAN.md#measurement-protocol) before judging the result.

Read the JSON summary first, then relevant metrics, selected stacks and only then the full trace. Stop when the evidence answers the question.

Before editing, name one symptom, the case that should change, the mechanism and a case that must not regress. For example: “Avoid rebuilding visible rows on offscreen updates (R4); expect fewer row builds and less UI CPU without stale cells on R5 or slower scrolling.” Run the unchanged tree once for context, then run after each edit.

```sh
mise run performance:quick
open target/quick/index.html
```

Only the first command is needed for automation. No window, administrator prompt, Instruments session or long-running monitor is required. The first build needs the v0.1.0 Git object and locked Rust dependencies. Refresh the browser after each successful task; on failure the index still shows the last completed run. Keep the printed `run-*/performance.html` for a specific comparison.

**Edit → probe tests → build both → replay A B B A → inspect deltas → revise or verify.**

- **Every iteration:** compare frozen v0.1.0 source (A) with the working tree (B) using the same current [refresh harness](../scripts/agent/refresh.md), 700 invented rows, R0–R9 and scroll. The table shows both ranges of UI-thread CPU (µs) and candidate-minus-control median deltas for CPU, allocation calls including reallocations, requested bytes and row builds. Each launch summarizes five laps. See `target/quick/run-*/` for four CSVs and `comparison.json`.
- **Only for a question the quick run cannot answer:** replay saved evidence first. Request matched native runs for visible scrolling, sampler cost, GPU or scheduling. Verify promising changes on the uninstrumented release before claiming an improvement. The quick task does not replace correctness or release checks.
- **Separate investigations, never a dependency of the quick task:** memory soaks, energy studies, extended matrices and interactive traces. An interrupted soak leaves the stability question open, not the next edit blocked.

Both diagnostics share an incremental Cargo cache separate from release builds, with LTO off and 16 codegen units. A successful exit checks the harness and evidence, not a speed threshold. The reference stays v0.1.0, **not the previous edit**. To isolate one edit on an already changed tree, retain its before and after reports and compare the candidate columns under matching conditions.

### Read the dashboard and decide

Green means lower CPU, red higher CPU. Gray means identical observed CPU ranges or an unchanged counter, not proof of equivalence. Amber marks overlapping but different ranges, mismatched viewports and changes in counters or stack shares whose performance impact is inconclusive.

Read one row across. Each circle (A) or square (B) is one launch, not one lap. CPU plots share a zero-based scale. The table shows exact launch ranges and signed deltas. The four linked CSVs and `comparison.json` contain the underlying values. Do not add nested stage times, subtract unrelated cases or pick the best of eleven rows after the fact.

| Observation | Next action |
|---|---|
| `Check viewport` or unexpected work | Discard the comparison. The displayed viewport medians differ or are invalid; deltas are null. Restore equivalent input, visible content and scroll positions. Matching bounds alone do not prove correctness. |
| `Overlap` or direction changes on repeat | No reliable CPU direction. Check the predicted work counters. If the decision matters, repeat unchanged on a quiet machine. Otherwise stop and keep the simpler code. |
| `Higher CPU` or `Lower CPU` | The two ranges are disjoint, not a significance test. Repeat before acting. Check controls and raw stages: R0–R2 poll/dashboard, R3–R6 row/field, R7–R8 keys/order, R9 and scroll runtime frame. Revise a repeating regression; investigate a repeating improvement. |
| Fewer builds or allocations but no CPU gain | Verify content, selection and accessibility with `agent:all`. Requested bytes measure allocation volume, not retention. Do not trade correctness or complexity for an isolated counter win. |
| Repeated signal with the predicted mechanism | Select **one** [tool below](#tool-guide) for the remaining question. For scrolling, run matched untraced scripts first. If slow frames persist, locate them in the timeline, select the same recording and time window in FlameScope, then inspect stacks or GPU/scheduler evidence. Verify on release before accepting. |
| Symptom outside the harness | Skip irrelevant quick measurements. For sampler, idle, native presentation, energy or long-term memory questions, go directly to the applicable probe. Never wait for an unrelated study. |

**Noise check:** on M1 Max at `bf67be8`, three warm tasks including tests and dashboard generation took **2.986–3.002 s**. Cold builds and edits cost extra. Both sides had identical `src/`. Work counters matched across all 33 comparisons, yet R6 CPU deltas were +84.3, −54.6 and −93.8 µs. The last run alone said `Lower CPU`; the correct decision was **no demonstrated improvement**.

### Compare multiple alternatives

```sh
mise run performance:quick -- paths
mise run performance:quick -- paths map sized trie
mise run performance:quick -- refs v0.1.0 main HEAD
open target/quick/index.html
```

The first arm is the control. `refs` builds trusted, locally available commits with the current refresh harness. `paths` compares storage algorithms, not Git revisions. Without arguments the original two-build ABBA task is unchanged. For N arms, the matrix rotates through N starting positions and mirrors each block (2N launches per arm, 2N² total). For paths each launch pairs an uninstrumented thread CPU executable with a separate allocation-counting executable.

Filter by workload or decision and expand a row to inspect every launch. The cards summarize the worst decision, not an average across workloads. Disjoint CPU ranges with an absolute median change of at least **both** 5% and 10 ns (paths) or 1 µs (refresh) trigger a screen. Slower means **Reject** for a universal replacement. Otherwise increased counters mean **Review**, a faster screen means **Retest**, and the rest are **Unresolved**. These thresholds guide triage, not statistical inference. Check absolute cost and repeat before making a decision.

For automation read `target/quick/matrix-*/comparison.json` (`rtipp.quick.matrix.v1`). Check `control`, `workload`, `unit`, `settings` and `refs` before comparing `comparisons[].rows[]`. Each row includes raw values, median, range, CPU delta and percent, increased/decreased counters and decision. `launches` preserves execution order. Unmatched work aborts the run.

#### Explore saved decisions

For layout experiments and usability checks, use the [explorer review rubric](reference/explorer-review.md).

Run `mise run performance:explore -- target/quick/matrix-*` to inspect saved `comparison.json` files without compiling or collecting. Each directory name is a public run ID. Use distinct simple names such as `run-1`; use SHAs rather than slash-containing ref aliases. The default is descriptive: select a workload and metric to explore, not to change the decision. For an explicit decision, define the policy **before measuring**. Example `target/policy.json` for two invented path runs:

```json
{
  "primary": {"workload":"large", "metric":"cpu", "unit":"ns", "absolute":10, "percent":5},
  "guardrails": [{"workload":"one", "metric":"cpu", "unit":"ns", "maxIncrease":10}],
  "requiredChecks": ["identity"],
  "checks": [
    {"run":"run-1", "candidate":"sized", "name":"identity", "passed":true},
    {"run":"run-2", "candidate":"sized", "name":"identity", "passed":true}
  ],
  "weights": {"source":"Invented scenario", "ratesPerSecond":{"empty":0,"one":1,"sparse":0,"shared":0,"distinct":0,"large":1}}
}
```

```sh
mise run performance:explore -- --policy target/policy.json target/quick/run-1 target/quick/run-2
open target/explorer/performance.html
```

Use actual matrix directories and check results, not the example attestations. `--out DIR` changes the output directory. The offline page, `decision.md` and `decision.json` (`rtipp.decision.v1`) use the same [report](../scripts/profile/explorer/model.ts). Keep the original inputs and policy. A malformed policy or unreadable file stops generation. Check exclusions even after success. No usable runs produces an exclusions report and a nonzero exit.

- **Read the decision first.** The selected workload shows one row per candidate on a shared zero-centered scale. Dots mark median paired changes, lines span the observed minimum and maximum, and ticks show individual changes for up to eight runs. Large ns values can display in µs. Open a row, matrix cell or scatter point for paired launches in the original units, history and provenance. The lead prioritizes candidates ready for verification, then the lowest primary change. That order cannot override a veto. Lower is better for these metrics. CPU uses ns per path cycle or µs per refresh; memory uses requested bytes, not RSS. Compare counts only for equivalent work.
- **Check repetitions.** Each execution contributes one candidate median minus control median. The reported change is the median of those differences, not necessarily the difference of displayed arm medians. Percentages use each paired control; a zero control makes the aggregate percentage unavailable. Ranges are observed extrema, not confidence intervals. Laps are not runs. Verify independent collection yourself.
- **Respect boundaries.** History separates revisions, probes, builds, tracing, hardware, software, power, workloads and metric coverage. Dirty or incomplete provenance and legacy ABBA runs stand alone. Duplicate run IDs or timestamps, missing matrix definitions and mismatched launches are excluded. Never combine cohorts to increase the sample count.
- **Decide.** Each candidate needs all required checks on every execution and at least two compatible executions, each improving by both thresholds, to warrant matched end-to-end verification. Undeclared checks block advancement. A failed check rejects; one guardrail breach needs review, two reject. Mixed directions need investigation. No result authorizes shipping.
- **Inspect trade-offs.** The CPU/retained frontier compares observed ranges including the control. Overlapping evidence may leave dominance uncertain. Optional rates must cover every workload, including zeros. Sum rate × paired CPU change in ns/s; sensitivity varies each rate independently by ±50%. Scenarios never waive guardrails.

For code attribution, place sanitized source or an existing standalone FlameScope or timeline under the output directory. Add a policy field such as `"links":[{"run":"run-1","candidate":"sized","workload":"large","label":"Read loop","href":"evidence/source.html#L42","association":"inferred"}]`. Include `scope`, `thread`, `interval`, `unit`, `samples`, `clockUncertainty` and `sourceRevision` when available. Use `recorded` only for an observed association. Local links are checked for containment, not causal relevance or fragment validity. No automatic trace joins or new collectors. Samples are not calls; stack depth is not cost. A CPU gap alone cannot identify I/O. Use matched counters for locality and timed hardware evidence for accelerator claims.

#### Path storage screen

[The probe](../scripts/profile/path-work.rs) starts with invented, already verified identity/path pairs. It builds an owned store, reads every full path once and drops the store. A checked warmup verifies all strings and a missing identity. This isolates representation cost; the existing sampler does **not** make a second copy of every verified path. The probe excludes kernel calls, identity verification, sorting, UI rendering and overlapping snapshots. Live requested heap after construction is not RSS. Peak includes temporary indexes and reconstruction scratch; cumulative bytes include full realloc requests.

Three five-arm runs on M1 Max, macOS 15.7.7, AC, low power off, rustc 1.99.1 `-O`, ten launches per arm per run. Below: **700 paths, 35 distinct**, range of run medians for thread CPU, and per-cycle heap deltas versus `map`. The control used 73.6–75.5 µs and retained 88,292 B.

| Arm | CPU (µs) | Δ requested (B) | Δ retained (B) | Δ peak (B) |
| --- | ---: | ---: | ---: | ---: |
| Packed arena | 65.1–65.7 | +80,626 | +17,188 | +12,790 |
| Packed, exact byte and node capacity | 62.7–63.3 | −24,304 | −7,984 | +426 |
| Interned arena | 84.8–86.1 | −65,002 | −57,692 | −47,162 |
| Component trie with scratch reconstruction | 268.0–271.5 | −65,328 | −60,124 | −47,482 |

**Keep the current map.** The trie saved only 2,432 B beyond interning here. The exact-sized arena deserves a separate large-batch test: at 2,000 paths (250 distinct), CPU fell 14.2–16.6%, retained bytes fell 41,536 and peak fell 60,608 B. But one path cost 120–122 ns instead of 75–76 ns, with an extra allocation. Sizing presumes the verified set is already available; do not reserve by requested count or assume a second pass is free in the sampler.

## Optional investigation

![Performance loop: compare the same work on two builds, inspect differences and verify the outcome before merging.](performance-loop.svg)

The diagram shows the deeper investigation workflow. Select only the evidence needed for the hypothesis. The unified dashboard is a mockup with invented numbers. Today, [snapshot comparisons](RENDERING.md#native-performance-snapshots), frame reports and FlameScope are separate offline views.

[Technique status](#performance-techniques) · [Agent plan](#agent-plan) · [Tool guide](#tool-guide)

## Compare CPU stacks

- **Idle:** [record matched snapshots](RENDERING.md#native-performance-snapshots), run `mise run performance:compare` and open `target/performance/comparison/report.html`. Check warnings and repeated launch metrics first. The separate traces supply `stackSummary` in `comparison.json`. Follow the differential flame graph for caller paths and raw count changes.
- **Scrolling:** run `mise run performance:scope -- A B` with two trace directories. Open `flamescope-pair.html` in A. Check workload, duration and recording mode. The overview covers both whole recordings; select comparable intervals below to investigate a specific hitch.

Bars compare the share of running CPU samples by recorded stack depth and by leaf function. Each chart has its own scale. Depth counts frames including recursion, not execution cost. The eight largest absolute leaf-share changes are in percentage points (B − A). Check counts too: 10 of 100 samples becoming 10 of 50 doubles the share without adding a sample. Neither view attributes native stacks to the headless quick run.

## Review a recording

Start with the [0.1.0 baseline](BASELINE-0.1.0.md). The summary below works with scripted frame logs. To inspect CPU stacks, record a `trace` or `metal` run and use [FlameScope](#inspect-a-time-range-in-flamescope).

1. Use an existing [scripted frame run](RENDERING.md#investigating-a-low-fps-label) or run `mise run scroll:frames -- script` on a quiet, unlocked Mac. Use `trace` or `metal` separately for attribution. Keep the entire printed run tree together.
2. Run `mise run performance:view -- target/frames-YLcyaG/0-default` (substitute your own numbered run directory). Open **`performance.html`** beside `events.log`; give agents **`performance.json`**. Both are local, regenerated together from the same data. The example directory is not distributed. No server, network, JS runtime in the page or application changes.
3. Optionally add `--idle` after the directory to include the [baseline and candidate snapshots](RENDERING.md#native-performance-snapshots) in `target/performance/`. This reuses the comparison checks, requires the clean default frame revision to match the idle candidate, and preserves control warnings. Same source does not mean same binary, launch or workload. Never attribute a frame to an idle metric. Omit the flag if those snapshots aren't available.

The Bun [view generator](../scripts/profile/view.ts) replays the [frame parser](../scripts/scroll/frames.ts) against `events.log`, not the old HTML. It reads the unique sibling `<variant>-*/settings.json`, checks scripted input, viewport, focus, coverage and updates, and leaves original reports alone. No Instruments re-export is needed. It rejects gesture runs: pauses would pollute the tail. Verify exposure manually. A failed rerun does not refresh existing files; discard stale output. Test with `bun test scripts/scroll scripts/profile`.

### Inspect a time range in FlameScope

Run `mise run performance:scope -- <run-directory>` and open `flamescope.html` in that directory. The interactive page runs locally in the browser. Choose a late frame or select a region in the heatmap to see only the stacks sampled in that range. Align rows by capture start to compare refreshes, or by second to look for unrelated bursts. Inspect callers and the number of eligible samples before interpreting a percentage.

A CPU trace alone cannot show Metal execution. A recording without synchronized application events cannot establish a frame’s critical path. For a side-by-side comparison, pass two directories; `flamescope-pair.html` appears in the first. Each recording has its own clock and selection. Match workload and recording mode before comparing. Keep traces and generated pages local.

### Evidence contract

`rtipp.evidence.v1` is one **diagnostic**, not an automated verdict. Follow `a → b → d → tests[]`. The letters mark evidence steps, not the two builds. Join a test's `frames` to `d[].seq` **within that run**. Use raw numbers, never parse the HTML. Unknown or absent means unmeasured, not zero. Keep native traces, logs and local identifiers private.

| Field | Observation or decision | What not to infer |
|---|---|---|
| `source`, `limits` | Revision, binary hash, dirty flag, mode, variant, machine, display and power | Trace overhead is not release cost. A dirty build cannot establish a revision comparison. |
| `presentations` | All presentations in the six-second window: FPS, median/p95/p99/max interval in ms, >33 ms count, skipped and stationary frames, separate scanout counter deltas | Scanout late ≠ interval ≥25 ms ≠ hitch >33 ms. The latter is a review threshold, not a universal display deadline. |
| `a`, `movementIntervalsUs` | Presentation intervals ending in movement, in order, and counts ≥25 ms and >33 ms | Not movement-to-movement gaps. The first movement can reference a preceding presentation outside the window. |
| `b` | Refresh-associated movements and long subset; long redraws overlapping collection counted separately | Poll, sampler and render are not the same event. A stationary presentation can consume an update. |
| `d[]` | Each ≥25 ms movement's sequence, row builds and stage durations in µs, including draw end to present | Nested stages overlap. GPU duration is not queue wait. No sampled stack does not prove idle. |
| `tests[]` | Conditional questions, supporting sequences, discriminating test and acceptance criterion | Hypotheses can overlap. Empty means no rule matched, not release approval. |
| `comparison` | Optional separate idle medians, ranges, deltas, warnings and identities; otherwise `null` | No energy, leak, significance or production claim. Use `comparison.json` for full stack deltas. |

### Worked review · `frames-YLcyaG/0-default/frames.html`

`6926e3c`, M1 Max, macOS 15.7.7, AC, Low Power Mode off, 2×/120 Hz, 1160×740 pt, **one scripted Time Profiler run**. The original page plots intervals, redraw and GPU by sequence. Keep those separate; sequence order is not a synchronized waterfall. This local artifact is an example, not a committed fixture or a measurement of the generator.

- **A:** 108.7 presented FPS, p95 16.666 ms, maximum 41.667 ms. Scanout deltas 589 on time / 63 late / 0 dropped. Three of 652 movements followed intervals **≥25 ms**, only one **>33 ms**. Do not silently drop the exact 25.000 ms sample or substitute the scroll control's `over25ms` counter.
- **B:** 2/2 movements associated with refresh and 1/650 other movements reached or exceeded 25 ms. None of the three redraws overlapped collection. Two updates are not enough to estimate a long-run hitch rate.
- **D:** Look at the actual sequences before suggesting fixes:

| Sequence | Interval ms | Refresh | Builds | Redraw ms | Commit ms | Layout / text ms | GPU ms | End → present ms |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| 121 | 25.000 | yes | 51 | 23.647 | 15.610 | 6.214 / 4.044 | 0.980 | 17.928 |
| 453 | 41.667 | yes | 57 | 35.318 | 35.294 | 17.276 / 12.997 | 1.050 | 22.874 |
| 647 | 29.166 | no | 0 | 0.529 | 0 | 0 / 0 | 1.002 | 45.196 |

| Possible outcome | Smallest discriminating experiment | Decision |
|---|---|---|
| **X · reduce refresh commits** (#121, #453) | Repeat untraced; separate identical, value-only and reordered updates with `agent:refresh` and `scroll:work`. Compare builds, commit, layout, text and paint at equal work. | Change only the stage that repeats. Reject stale values, selection jumps or a shifted hitch. Don't revive rejected [memo/name experiments](EXPERIMENTS.md) on these two frames. |
| **Y · shorten presentation tails** (#647) | Inspect neighboring submissions and GPU completion in `scroll:frames -- metal`; only then try `compare double` if queueing repeats. | Require lower tail latency without more drops, memory or slower motion. The 45.196 ms spans earlier work too. |
| **Z · isolate gaps independent of updates** (#647) | Compare live, collect-only and paused motion via `mise run scroll`; check input/dispatch and paint separately on real gestures. | Fix dispatch, invalidation or pacing only if its signal and recurring gaps fall together. Preserve hover, cadence and keyboard behavior. |

## What to invest in

Use the existing TypeScript/Bun probes, static HTML and inline SVG. No profiler in the shipping app, dashboard service, telemetry database, new chart library or second trace collector. The [visualization article](https://medium.com/performance-engineering-for-the-ordinary-barbie/surfacing-performance-issues-with-effective-visualization-of-profiling-data-7ac4430950d3) distinguishes aggregate cost, callers, chronology and bursts. Choose the cheapest view that can disprove the proposed fix.

## Performance techniques

✅ Implemented means the tool exists, not that a candidate won. 🟡 marks incomplete evidence or functionality. ⚪ marks a proposal. Each open item links to its acceptance test.

| Technique | What it reveals | Status |
|---|---|---|
| Stack sampling | Which functions were on the CPU stack at sample time | ✅ Implemented |
| Flame graphs | Which call paths account for the most samples | ✅ Implemented |
| Differential flame graphs | Which paths gained or lost samples between builds | ✅ Implemented |
| Self and inclusive profiling | Samples at a function’s leaf versus anywhere in its call chain | ✅ Implemented |
| Caller analysis | Which callers contribute to a hot function | ✅ Implemented |
| Timeline visualization | When operations occur and overlap | ✅ Implemented |
| FlameScope | Where brief bursts occur in a recording | ✅ Implemented |
| Refresh-aligned FlameScope | Which bursts recur around each process capture | ✅ Implemented |
| Scoped flame graphs | Which stacks were sampled in a selected time range | ✅ Implemented |
| Frame-level profiling | Where one frame spent time from redraw to presentation | ✅ Implemented |
| Paired recording analysis | How two independent recordings differ side by side | ✅ Implemented |
| Frame interval and tail analysis | Which gaps average FPS hides | ✅ Implemented |
| CPU/GPU correlation | Time from command buffer commit to first observed GPU activity | ✅ [Validated on M1 Max](#1-cpugpu-correlation) |
| Critical-path analysis | Which snapshot reached a presentation and what time remains unexplained | ✅ [Validated on M1 Max](#2-critical-path-analysis) |
| Fixed-work benchmarking | Whether the same operations cost less | ✅ Implemented |
| Allocation profiling | How many Rust allocations and requested bytes a scope produces | ✅ Implemented |
| Allocation lifetime analysis | What survives replacement, eviction and release | 🟡 [Snapshot replay; soak pending](#3-allocation-lifetime-analysis) |
| Call graphs | How different paths reach the same functions | ✅ [Scoped call graphs](#4-call-graphs) |
| Scatter plots | How cost varies with workload size | ✅ [Refresh scaling](#5-scatter-plots) |
| Off-CPU profiling | When threads are blocked or ready but not running | 🟡 [Scheduler control verified; frame check pending](#6-off-cpu-profiling) |
| Energy profiling | How much energy a workload consumes | ⚪ [Planned](#7-energy-profiling) |
| Performance snapshots | Before-and-after costs, run conditions and build identity | ✅ Implemented |
| Machine-readable performance evidence | Which observations support each follow-up test | ✅ Implemented |

## Agent plan

Work on **one assigned gap per PR**. Steps 1 and 2 passed. Steps 3–7 are independent. If the required workload, permissions or hardware are unavailable, report the blocker to the PM and leave the status unchanged. This list is not an assignment.

1. State the question, control, expected signal and what would disprove it. Reproduce the symptom before adding a view. If the existing report answers the question, show the evidence and stop.
2. Extend the nearest tool under [scripts/profile](../scripts/profile/) or [scripts/scroll](../scripts/scroll/). Keep collection diagnostic-only and replay offline. Preserve raw inputs and old recordings. Add an invented positive case and a missing or ambiguous case; missing evidence must stay unknown.
3. Run `bun test scripts/profile scripts/scroll` and replay an older recording. For a new probe, run the [measurement protocol](PLAN.md#measurement-protocol) in an exclusive window. Compare against a no-probe control to quantify overhead. Do not mix traced and untraced costs.
4. Hand off the revision, commands, workload, accepted and rejected runs, per-run results, limitations and the decision the measurement supports. Share invented examples only. Update the table and [tool guide](#tool-guide) when the acceptance test passes; otherwise leave the gap open. The PM assigns the next iteration.

### 1. CPU/GPU correlation

Run `mise run scroll:frames -- metal`, then `mise run performance:scope -- <run-directory>`. In `flamescope.html`, select a buffer by ID. The amber lane spans **commit to first observed active GPU interval**. It is not GPU execution time or a direct measurement of queue contention. A buffer ID is not a frame ID.

[The parser](../scripts/profile/native.ts) filters to the target process and subtracts the end of the host interval from the earliest active stage with the same buffer ID. Both use the Instruments clock. `toGpuNs` is `null` for missing activity, duplicate submissions or reversed timing. An export without a valid pair fails. Joining to application events separately requires two consistent clock markers.

**Native check passed** at `5390bf0` on M1 Max, macOS 15.7.7, Xcode 26.3, AC, Low Power Mode off, 1160 × 740 pt, 1×/50 Hz. One focused recording contained 700 submissions and 1,051 active GPU intervals. All 700 calculated gaps agreed to the nanosecond with the corresponding duration field in a separate Instruments XML export of the same trace. For example, 5,410,627,458 − (5,410,096,000 + 24,666) = 506,792 ns. This checks the calculation, not timing accuracy. The two application clock markers gave an offset of 1,979.419 ms with a half-spread of 0.564 ms.

Across the **whole recording**, the gap median was 0.767 ms, p95 1.307 ms and maximum 3.594 ms. These are diagnostic results, not a comparison with the 120 Hz baseline. Two earlier recordings remain excluded: one lost focus despite 888 matches; the other had no target submissions.

### 2. Critical-path analysis

Record `mise run scroll:frames -- trace` and `mise run scroll:frames -- trace-paused` on AC. Open both with `mise run performance:scope -- <live-directory> <paused-directory>`. Select a **Snapshot → #frame** button in the live pane and an unrelated late movement in the paused pane. Inspect the path and neighboring frames, then use **Full frame context** for sampled stacks. Compare within each recording’s clock, not across absolute timestamps.

The diagnostic copy carries the capture start (µs) through publication and successful UI adoption to the first Rune Submit end. `submitted <seq> <id>` links that snapshot to the redraw and presentation by frame sequence. `skip <id>` records a superseded reading or adoption. Discarded and stationary frames do not pass their links to later movements. The displayed duration runs from capture **start** to presentation and requires a complete Submit span. Legacy logs retain timing associations only. Earlier presentations outstanding at redraw start are context, not proven blockers. Neither the post-redraw gap nor the aligned Metal timeline identifies which GPU work delayed a frame.

**Native replay at `7a0841d`** (M1 Max, macOS 15.7.7, AC, Low Power Mode off, 1160 × 740 pt, 2×/120 Hz). One live and two paused six-second Time Profiler windows passed with the same diagnostic binary. Clock half-spreads were 0.637, 0.519 and 0.567 ms respectively. Four other attempts lost focus and one failed clock alignment.

- Live: both refreshes linked. Capture start → presentation took 71.504 ms (#119) and 51.677 ms (#450), but the corresponding presentation intervals were only 16.667 and 16.666 ms. None of the four intervals ≥25 ms carried a new snapshot.
- Paused: zero linked refreshes. The first run had no intervals ≥25 ms; the second had three. On #510 the interval was 29.166 ms, redraw 1.155 ms and Rune GPU duration 1.199 ms. Frames #507–509 were still outstanding at redraw start. Redraw end → presentation rose from 32.196 ms on #509 to 52.880 ms on #510. The trace does not establish why.

**Marker overhead check.** Eight fresh untraced launches at 2×/120 Hz, in `A B B A B A A B` order. A was the diagnostic before the new markers (`5390bf0`), B included them (`7a0841d`). Both ran the same live script without Instruments. Medians and ranges across four launches per build:

| Per-launch metric | A · without ID links | B · with ID links |
|---|---:|---:|
| Presentations/s | 107.00 (105.50–108.00) | 108.17 (106.50–109.50) |
| Redraw p95, ms | 10.424 (10.064–10.890) | 9.671 (9.218–10.527) |
| Presentation interval p99, ms | 25.000 (16.667–25.000) | 16.667 (16.667–16.667) |

Both refreshes linked in every B run. No consistent slowdown was apparent; overlapping ranges do not establish zero cost or a speedup. This checks only the incremental markers, not total diagnostic overhead versus release. Excluded an earlier batch with seven focus losses and a restart interrupted by a competing build. WebKit selection checks confirmed the live #119 and paused #510 paths in both standalone and paired reports. Supersession and discard were checked with fixtures, not induced on hardware.

**Pass:** on live and paused traces, follow one refresh and one unrelated late frame. A skipped capture must not inherit the next frame. Show only demonstrated dependencies; never sum nested or parallel stages.

### 3. Allocation lifetime analysis

Run `mise run profile:lifetimes` for the [snapshot ownership replay](EXPERIMENTS.md#snapshot-ownership-replay). For a post-warmup series, use `mise run profile:lifetimes -- 480` on AC with Low Power Mode off. Keep the Mac awake. One eight-hour run includes the 10- and 60-minute checkpoints; `10` or `60` also works for shorter runs. Inspect `memory.jsonl` in the printed directory. Compare RSS and physical footprint separately at the same post-release boundary. A partial series cannot establish long-term stability.

**Pass:** reconcile known allocations, reallocations and frees, including one deliberately retained object. Check post-warmup trends at 10 minutes, 1 hour and 8 hours on hardware before drawing long-term conclusions.

### 4. Call graphs

In `performance:scope`, select a range and thread, then expand a function. `here` means the expanded symbol. Incoming and outgoing arrows show adjacent frames, including recursion. **Self** counts stacks ending at the symbol. **Inclusive** counts stacks containing it. The original caller ranking considers only the outermost occurrence; the graph includes every distinct edge. One stack can contribute to multiple edges, so don't add them or interpret samples as invocation counts.

Verified against independently deduplicated adjacent pairs in raw Time Profiler stacks from [6, 9) seconds, all threads. Live: 1,138 samples / 1,455 distinct edges. Paused: 1,012 / 1,319. Legacy live: 884 / 1,240. Both directions and every self count matched. These are replay checks, not a performance comparison. Edges are computed offline only when a function is expanded; capture is unchanged.

**Pass:** replay two callers sharing one leaf plus a recursive path. Count each distinct edge at most once per sample. Verify counts against the selected raw stacks and preserve the existing rankings.

### 5. Scatter plots

Run `mise run performance:scatter -- DIRECTORY` to write `scatter.html` beside saved [headless refresh CSVs](../scripts/agent/refresh.md). Each point is one launch’s R6 UI-thread CPU in µs (median of five laps), not five independent launches. Every invented row updates without changing order. The baseline is the legacy key mode, **not** release v0.1.0; the candidate is current keys in the same diagnostic.

For new data, create a fresh directory under `target/`. Save stdout from `mise run agent:refresh -- 700 legacy` as `legacy700.csv` and the matching `current` run as `current700.csv`. Repeat at 100 and 5,000 rows, alternating launch order. Keep repeats as `legacy700-2.csv`, `current700-2.csv`, etc. Keep revision, machine and settings fixed: the old CSVs don’t encode them or the mode. Do not mix live or native runs. The plot checks the filename size against R6 key scans and lists omissions below the chart.

Archived replay, UI-thread CPU in µs:

| Rows | Legacy | Current |
|---:|---:|---:|
| 100 | 2,922.8 | 3,147.6 |
| 700 | 3,090.8 | 2,927.3 |
| 700, reversed order | 3,043.0 | 3,139.1 |
| 5,000 | 3,750.4 | 3,479.5 |

All eight WebKit-rendered coordinates matched the CSVs at recorded precision. Two unsized files were omitted. The direction reversed on the 700-row repeat; there is no consistent CPU win here. This offline replay adds no collection hooks.

**Pass:** reproduce the plotted coordinates from the raw records, retain repeated sizes and outliers, and report omitted points with missing values. Compare like sizes rather than dividing whole-app CPU by row count.

### 6. Off-CPU profiling

Use `mise run scroll:frames -- scheduler-paused` in the same exclusive foreground conditions as `trace-paused`, then `mise run performance:scope -- <run-directory>`. The System Trace export supplies `thread-state` intervals and running CPU stacks from the same recording. The selected frame shows main-thread state totals from redraw end to presentation, clipped after clock alignment. Check the anchor half-spread before interpreting short overlaps. These are elapsed intervals, not a breakdown of the presentation gap between successive frames. The main thread can be doing unrelated work or sleeping normally while earlier submissions are outstanding.

`Blocked` is distinct from `Runnable` (ready but not executing) and `Running`. Other Instruments labels, including `Preempted` and `Interrupted`, stay separate. Uncovered time is unknown. A Time Profiler capture alone has no scheduler durations, even if a stack looks like a wait. Do not subtract nested work or infer cause from overlap.

**Control verified, foreground check pending.** M1 Max, macOS 15.7.7, Xcode 26.3. A five-second System Trace of a Bun process alternating 35 ms of busy work and 120 ms of synchronous sleep contained 31 main-thread blocked spans ≥120 ms, each followed by a runnable interval (2.250–762.292 µs). One sequence was 122.367166 ms blocked → 8.542 µs runnable → 17.750 µs running before interruption. The first launch through a tool shim lacked an identifiable target main thread and was excluded. The paused app attempt changed size and lost focus; reject it. WebKit replay of the older paused #510 correctly showed unknown scheduler durations. A valid foreground System Trace and matched tracing-cost check are still needed.

**Pass:** distinguish a controlled blocked interval from runnable delay using scheduler events. A capture without scheduler data must show unknown duration, not zero or a guessed cause.

### 7. Energy profiling

Use a supported native power instrument alongside the visible benchmark protocol, not CPU percentage as a proxy. Record measurement scope, units, duration and background load. Compare live, paused and hidden states separately, with AC and battery in separate groups.

**Pass:** repeat matched runs and report ranges against an idle-system control. Distinguish machine-wide readings from app attribution. If only a relative energy score is available, label it as such and leave joules unknown.

**Stop rule:** if the problem does not repeat outside tracing, retain the simpler implementation. If it does, change one owner, confirm both the mechanism and the user-visible outcome on the release, publish ranges and rejected alternatives. Build only the next missing measurement.

## Review checklist

### 1. What counts as improvement

- Reduce CPU work and resource churn without hiding work or dropping readings.
- Keep sampling at the selected 3, 5 or 10 second interval.
- Keep chart spacing independent of that interval, with 121 reusable slots.
- Never add interpolated readings to conceal gaps.
- Preserve PID plus start-time identity, counter baselines and unavailable values.
- Keep scrolling and search responsive while the worker is collecting.
- Budget less than 5 ms of whole-app CPU per second at visible idle.
- Measure hidden and paused states separately; they are not cheaper visible runs.
- Prefer fewer allocations, not fewer observations of allocations.
- Report negative results and regressions alongside wins.
- Treat every number below as scoped evidence, not a release claim.

### 2. Phase 1 — Trustworthy snapshots

- Start with a clean committed revision and the same diagnostic harness on both sides.
- Use the same hardware, OS, power source, display, window and workload.
- Keep the CPU view uncovered, stationary and free from incidental input.
- Run `mise run performance:snapshot -- baseline` before the change.
- Run `mise run performance:snapshot -- candidate` after the change.
- Run `mise run performance:compare` to read the deltas in the terminal.
- The default measures five fresh launches for 30 seconds each after warmup.
- CPU comes from process time divided by wall time, as percent of one core.
- RSS and physical footprint are distinct, sampled once a second.
- Check capture counts, row counts, redraws and encoded frames before comparing.
- Missing updates invalidate a visible run; the window might have been covered.
- Keep the separate Instruments trace out of the CPU and memory measurements.
- Repeat on the normal release before accepting a diagnostic improvement.

### 3. What to read first

- Compare `target/performance/{baseline,candidate}/snapshot.json` before inspecting traces.
- The [snapshot schema](../scripts/profile/snapshot.schema.json) defines the record.
- A Git revision identifies source; SHA-256 identifies the measured executable.
- Inspect context, raw runs and operation counts before trusting the median.
- Compare CPU percentage points, RSS bytes and footprint bytes separately.
- Read candidate minus baseline; a negative cost delta means less work.
- Do not interpret overlapping ranges as proof of equality.
- Disjoint ranges are a descriptive signal, not a statistical guarantee.
- Treat same-build trials as controls for noise, never as an improvement.
- The human report shows absolute and relative changes, including zero baselines.
- The machine report retains per-function differences for further analysis.
- Keep local traces private; system activity can reveal unrelated processes.
- Archive each pair together so that later comparisons retain provenance.
- See [the operating instructions](RENDERING.md#native-performance-snapshots).

### 4. Phase 2 — Function-level attribution

- Time Profiler samples executing threads and unwinds their native stacks.
- Symbols and Rust demangling turn addresses into readable names.
- Self counts a sample only at the leaf; inclusive counts it once per function.
- Never sum inclusive counts across a call chain.
- The closest recognized subsystem receives each observation once.
- A flame graph groups stacks; width is sample count, not chronological time.
- A timeline preserves order, thread lanes and concurrent GPU activity.
- Match CPU submission and hardware execution using the command buffer ID.
- Vertex and fragment intervals are not shader function call stacks.
- Differential green means fewer samples; red means more at that path.
- A moved or inlined function can change colors without saving any CPU.
- CPU sampling can miss short calls, including frequently repeated allocations.
- Use scoped counters for call counts and untraced runs for absolute costs.

### 5. What the allocation counters establish

- Count alloc, zeroed alloc, realloc and dealloc at the Rust allocator boundary.
- Zeroed allocations contribute to alloc; realloc is a separate kind of call.
- Requested bytes are not retained bytes, RSS, or physical footprint.
- Instrument the process loop after initial container reservations.
- A local diagnostic scan observed 680 Rust allocations across 856 rows.
- That same loop observed no reallocations or frees; releases may occur later.
- Investigate Row::set_name and owned UTF-8 conversion before blaming syscalls.
- The count alone does not establish that one function caused every allocation.
- Compare the loop with its enclosing capture, but do not add their totals.
- Rune redraw, layout, text, paint and atlas scopes can overlap as well.
- Counters follow the calling thread, not work handed off to another thread.
- A zero means no calls observed in that scope for that workload.
- Native frameworks, VM mappings and Metal resources require separate evidence.

### How much executable path data is repeated?

Run `mise run profile:paths` to test a packed, interned path store against invented paths. Add `--live` for one read-only full-path capture. Only aggregate JSON goes to stdout. The live probe uses the sampler’s PID/start checks, not a second list of process names. This is not the default paths-off workload.

Compare `totalBytes` with `uniqueBytes` for exact duplicates. The gap from `uniqueBytes` to `radixBytes` is the additional prefix-sharing opportunity: sort distinct UTF-8 byte strings and subtract each common prefix with its predecessor. Prefixes can end inside a code point; this models byte edges, not independently displayable strings. The diagnostic checks every packed lookup against its verified original and drops the temporary interning index.

These are payload bytes, **not** memory savings. Map buckets, ranges, capacity, temporary storage, trie nodes and reconstruction costs are excluded. Compare allocation, teardown, sorting and rendering on matched inputs, including denial and identity churn, before considering a shipping change.

### 6. Native code and inlining

- Rust compiles to native arm64 instructions; there is no runtime Rust interpreter.
- LLVM can replace a call with the function body at the call site.
- This can remove call overhead and expose constant folding or dead code.
- It can also duplicate instructions and increase instruction cache pressure.
- Link-time optimization can optimize across crate boundaries, including Rune.
- An inlined call need not have its own physical stack frame.
- Keeping symbols helps name retained functions; it cannot recreate every frame.
- Matching debug information may describe inlined call sites to a capable profiler.
- Diagnostic no-inline hints preserve selected sampler boundaries for attribution.
- Do not copy those hints into release code just to improve graph readability.
- Compare generated assembly, executable bytes and measured CPU before tuning.
- Prefer measured changes to ownership and reuse over blanket inline directives.
- Never treat fewer frames alone as a performance improvement.

### 7. Phase 3 — Allocation and resource lifetimes (snapshot replay only)

- Define a steady-state budget of zero avoidable heap calls inside hot loops.
- Separate startup, first use, stable refresh, changing rows and capacity growth.
- Use deterministic invented rows to hold content and workload constant.
- Follow allocation and release sites across the complete lifetime of a snapshot.
- Include deallocation of replaced tables, cache eviction and worker handoff.
- Check native malloc/free, VM allocation, file descriptors and Mach resources.
- Track Metal buffer, texture, pipeline and drawable creation and destruction.
- Identify resources owned by the application, Rune, the driver or the OS.
- Never reuse an object before its owner or GPU has finished with it.
- Distinguish unavoidable API acquisition from wasteful resource reconstruction.
- Require a reason, bound and release condition for every retained cache.
- Verify memory stabilizes after repeated growth and shrink cycles.
- Fail controlled loop tests on unexplained calls, not on sampling noise.

### 8. Phases 4 and beyond (proposals only)

- Phase 4: remove measured application churn one owner at a time.
- Reopen name storage only on new end-to-end evidence; preserve identity and UTF-8 correctness.
- Compare unchanged text, changed text and changed row order independently.
- Phase 5: give Rune maintainers a small reproducer using invented data.
- Isolate text shaping, layout cache trimming, paint and resource recycling.
- Propose upstream fixes with before/after counts and representative workloads.
- Apply the same evidence standard to other dependencies; avoid private forks.
- Phase 6: correlate GPU work with actual presentation and missed deadlines.
- Measure scrolling at the hardware refresh rate, not just encoded frames.
- Phase 7: repeat release tests on battery and AC, including long idle sessions.
- Check accessibility, input latency, memory growth and energy before merging.
- Keep only changes that preserve behavior and improve the measured outcome.
- Publish the evidence, remaining risks and rejected experiments together.

## Tool guide

Pick the question first. Run the named tasks with `mise run`. Start with the smallest measurement that could change the decision.

| Question | Tool and output | How to read it |
|---|---|---|
| Did this edit change refresh or scroll work? | `performance:quick` → `target/quick/index.html` | Use the [decision table](#read-the-dashboard-and-decide). Compare matched cases and repeat before escalating. |
| Did idle cost change? | `performance:snapshot -- baseline`, then `performance:snapshot -- candidate` on the other revision; `performance:compare` → `target/performance/comparison/report.html` | Check workload counts, warnings, medians and ranges before reading the differential flame graph. Red means more samples, not necessarily more time. |
| Did scrolling improve? | `scroll:frames -- script` on each build, then `performance:view -- <run-directory>` → `performance.html` and `performance.json` | Alternate launch order. Compare at least three launches per condition. Report median, p95, p99, maximum and gaps >33 ms per run. Separate presentations from movements and real gestures from scripts. |
| What ran during the hitch? | `scroll:frames -- trace`, then `performance:scope -- <run-A> [run-B]` → single or paired FlameScope | Select the frame, check eligible samples, then inspect callers. Align by refresh to find recurring bursts. A narrow or empty selection may have too little evidence. |
| Was it the GPU or a wait? | `scroll:frames -- metal`, then `performance:scope -- <run-directory>` → [buffer timeline](#1-cpugpu-correlation) | Check match coverage and compare the amber gap with the active GPU lanes. A short GPU interval does not rule out a long wait. |
| How does refresh CPU vary with row count? | `performance:scatter` → `scatter.html` | Compare R6 launch medians at the same invented size. Check repeats and omissions. |
| Was the main thread blocked or runnable? | `scroll:frames -- scheduler-paused`, then `performance:scope` | Inspect [main-thread states](#6-off-cpu-profiling) in the selected post-redraw window. Missing events are not zero wait. |
| What survives dropping a snapshot? | `profile:lifetimes` → `phases.jsonl` | Compare outstanding requested bytes after eviction and final release. The diagnostic uses invented rows, not the live application. |
| Did we actually do less work? | `scroll:work`, `agent:refresh` and `profile:combined` | Hold row count, updates and movement fixed. Compare CPU, builds and allocations. Headless results cannot establish presentation rate or energy. |

**Decision:** reproduce the change on the uninstrumented release. Verify correctness, responsiveness and resource budgets before merging. Reject or revise regressions. If the result is inconclusive, repeat or keep the simpler implementation. Use the unresolved difference as the next hypothesis.
