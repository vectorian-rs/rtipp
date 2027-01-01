# rtipp performance engineering

**Start with a user-visible symptom.** Trace it through measurements to a short list of experiments. A proposed fix needs a control, a predicted change in the suspected mechanism and a better user outcome. A faster kernel call, fewer allocations or a narrower stack alone is not a win.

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

| Priority / method | Already available | Missing capability and when to build it |
|---|---|---|
| **Now · intervals, histogram and tails** | This page, `scroll:frames`, `scroll` and [release goals](PLAN.md#working-bounds-and-stopping-rules) | Repeat ≥3 matched launches per condition, rotating order. Before another UI, summarize per-launch p50/p95/p99/max, >33 ms counts and hitch time per active second. Split scripted motion, real gesture bursts, stationary frames and effective display periods. Add a histogram only if tails differ. |
| **Now · flame and differential graphs** | `profile`, `profile:sampler`, `performance:compare` and searchable `timeline.html` | Use self vs inclusive counts and equal workloads. Inspect paths that moved too. No new graph engine. |
| **Now · timeline and critical path** | Diagnostic capture IDs, publication and adoption markers, sequence joins, CPU and Metal lanes | Verify the new markers on hardware. Join only calibrated clocks. Show uncertainty and missing spans. Never add nested durations. |
| **Now · refresh-aligned [FlameScope](https://github.com/Netflix/flamescope)** | Heatmaps, scoped stacks and paired recordings | Pool comparable refreshes when samples are sparse. Check clock alignment and compare outliers separately. |
| **Conditional · call graph** | Self and inclusive sample rankings with expandable callers | Add a graph only if caller lists cannot distinguish the paths. Samples are not invocation counts. |
| **Conditional · allocation lifetime and memory trends** | Scoped allocator counts, `profile:names`, `profile:combined`, `memory`, `bench:visible` | Follow creation through replacement/drop, capacity growth, eviction and native/Metal lifetimes. Plot RSS and footprint separately after warmup, at 10 min, 1 h and 8 h; repeat after churn. Investigate sustained growth or >5 MB retained. Fewer allocations already lost on CPU in [experiment 5](EXPERIMENTS.md). |
| **Conditional · load scaling / scatter** | Process counts, per-capture units, fixed invented rows | If workload drift confounds results, plot paired per-run process volume vs CPU or allocations. Do not divide whole-app cost by rows and call it process cost. |
| **Conditional · off-CPU and energy** | Sampled running stacks, wait classifications and `bench` | If latency rises without CPU, inspect waits, drawable availability and scheduler traces in Instruments. Measure wakeups and energy separately on AC/battery, visible, hidden and actually paused. No power inference from CPU or headless tests. |
| **Release gates, not new charts** | `check`, `check:lifecycle`, `agent:all`, `bench:visible`, [walkthrough](PLAN.md#native-walkthrough) | Check signed release size and cold start to usable rows, per-view idle, search to paint, actual gestures, zoom, VoiceOver, resume, accuracy and shutdown. Mark untested cases unknown. |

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

### 7. Phase 3 — Allocation and resource lifetimes (proposal only)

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
