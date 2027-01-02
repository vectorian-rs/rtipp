# Performance decision explorer

**Proposal for the offline report.** Help a reviewer or agent decide whether to keep the control, reject a candidate, or run one more experiment. Do not start with a machine-wide dashboard. Start with one change in one workload and say what would change the decision.

## First screen: one decision in ten seconds

Illustrative copy, not a benchmark result:

```text
Keep the map. Retest the sized arena only for large batches.
Path storage · 2,000 verified paths · 3 matched runs · headless

Build, read and drop     240 → 202 µs thread CPU    −38 µs (−16%)
Counterexample           1 path: 75 → 121 ns         +46 ns (+61%)
Unknown                  Cost of getting the final size in the sampler

[Compare workloads]    [Inspect evidence]    [Next: test full capture]
```

Show the control, scope, strongest relevant effect, most important objection and one next check. Use the preselected primary workload, not the largest percentage. If none was declared, ask the reader to choose. A filter must not hide a regression elsewhere from the recommendation. Skip resource gauges, composite scores and unexplained traffic lights.

**Usability test:** after ten seconds, can a first-time reviewer state the action, its magnitude and the caveat? Can they reach the underlying launches in two selections, return without losing context and explain what is still unknown? Test keyboard-only, screen reader, 390 px and desktop. Record failures; this is a target, not a tested result.

## P0: compare, then inspect

1. **Compare N candidates with a fixed control.** Rows are candidates, columns are workloads. Default to the primary metric. Each heatmap cell gives a signed absolute delta and a relative delta, with a text status. Use one scale per metric, centered on zero. Show control and candidate values on focus. On narrow screens show one workload across candidates. Keep the control visible.
2. **Locate trade-offs.** For the selected workload plot thread CPU delta horizontally and retained heap delta vertically, both increasing right/up. The origin is the control; lower left is better for both. Label points, include run spread and offer the same data as a table. Let readers switch to peak or cumulative requests explicitly. No retained measurement means no retained point, not zero.
3. **Inspect one cell or point.** Open the same detail panel: matched run pairs, individual launches, absolute units, counter changes, excluded data and reasons. Preserve selection in the URL fragment. Link to the exact recording, phase and code when available. Otherwise state which probe would answer the question. No trace collection on page load.

### Evidence before recommendations

- Before measuring, record the hypothesis, candidate and control revisions, primary outcome, workload, material absolute and relative thresholds, non-negotiable regressions and correctness checks. Keep default paths-off, inspection and full-column use separate. A missing required check blocks acceptance.
- Import the [quick comparison proposal](https://github.com/vectorian-rs/rtipp/pull/34) and N-way matrices through versioned adapters. Neither is required on `main` to read this plan. Require compatible fixture, work count, viewport where relevant, build flags, probe, units, hardware and power state. Separate traced from untraced runs. Reject duplicates, incomplete pairs and mismatches with a reason; retain the originals.
- Aggregate **within each independent execution** first: candidate launch median minus control launch median for each workload. Show the median and range of those paired differences, run count and direction agreement. Calculate percentages per pair; an all-zero control gets an absolute delta only. Never pool laps as independent repeats or average unlike workloads. A single execution is exploratory; mixed directions require review. Spread is not a confidence interval.
- Propose rejection for failed correctness or a reproducible guardrail breach. Otherwise retain the control if evidence is missing, conflicting or too small. Advance a repeatable gain to matched end-to-end verification, not automatic adoption. Report the rule and evidence IDs. Follow the [performance acceptance checklist](../PERFORMANCE.md#1-what-counts-as-improvement).

## From a symptom to code

Only open the relevant branch below. Carry the selected revision, input, thread, time interval, clock uncertainty, source and sample count through every step. Mark associations as recorded or inferred. An adjacent event is not a cause. Never add nested stages or overlapping device intervals.

| Question | Evidence to show | What would distinguish explanations? |
| --- | --- | --- |
| Did code run more often or cost more per call? | Stack-depth distribution, self and inclusive samples, callers, symbol and revision-pinned source line when resolved. Flag inlining, truncated stacks and missing symbols. | Compare matched stacks with the same unwind settings. Depth is not cost. Samples are not invocations. Count calls separately; divide measured phase CPU by calls only over the same scope. |
| Was the CPU executing or waiting? | Aligned wall time, running thread CPU, runnable delay, blocked intervals, I/O requests, bytes and completion latency. | Compare a replayed input with actual reads. A wall/CPU gap alone does not identify I/O. Distinguish scheduler delay, locks and device service where recorded. |
| Did memory access change? | Working-set bytes, stride, access order, allocations, copies, cycles, instructions and supported cache events per unit of work. | Compare contiguous and pointer-chasing traversal at equal work. Fewer allocations do not establish fewer misses. Report counter definitions, denominators and coverage. |
| Did rendering miss a deadline? | CPU submission, queue delay, measured Metal execution, presentation and frame budget on aligned tracks. | Compare the same scene and display cadence. A GPU duration without a clock anchor cannot locate a stall; utilization is not latency. |
| Was an accelerator involved? | For an actual ML workload only, show observed Core ML operation placement, execution intervals and transfer/synchronization costs where exposed. | A compute plan or permitted device is not measured Neural Engine (NPU) use. No ML workload: **not applicable**. No telemetry: **unavailable**. Do not infer use from idle CPU or GPU. |

**Access-speed context, not a universal latency chart.** If locality is the hypothesis, run a separate opt-in calibration on the same machine and core class. Sweep working-set sizes and strides. Show repeated dependent-load latency (ns/access) beside sequential throughput (GB/s), warm/cold conditions and spread. Compare with measured access patterns for the selected phase. Mark cache boundaries as estimates unless independently confirmed. Never multiply a generic latency by sample counts to predict savings.

**First investigation:** follow [`executables` and `resolve_names`](../../src/sample.rs) through path verification, publication, sorting, display and drop. Compare the map with a sized arena, including the cost of obtaining the size. Check denied paths, reused PIDs, Unicode, overlapping snapshots and the default paths-off case. If the large-batch CPU saving disappears, stop before collecting hardware counters.

## Delivery and acceptance

| Order | Deliverable | Exit test |
| --- | --- | --- |
| P0.1 | Validated independent-run aggregation and one shared recommendation model | Invented fixtures cover zero baseline, missing metrics, duplicate runs, drift, outliers, reversals and a failed correctness check. |
| P0.2 | Executive summary, workload heatmap, CPU/memory scatter and linked drill-down | Replay a small regression against a large win. Verify signs, units, cross-selection, accessible labels and the ten-second task. |
| P0.3 | Code-level navigation using existing traces first | Open a matched [FlameScope selection](../PERFORMANCE.md#inspect-a-time-range-in-flamescope). With no trace, show limits instead of invented attribution. |
| P1 | Pareto frontier and optional workload weights | Compare only complete, matched objectives. Mark dominance uncertain when ranges overlap. Show unweighted cases alongside frequency × cost per operation; disclose weight source and sensitivity. Never weight away guardrails. |
| P1 | Markdown review and versioned decision JSON | Generate both from the same model as HTML. Assert identical action, reason codes, metric units, evidence IDs, unknowns, next test and reproduction inputs. |
| P2 | Historical comparisons | Group compatible runs by revision. Break the series on probe, hardware or workload changes. Never rank incompatible runs. |

Keep collection opt-in and separate from the fast loop. Add a new hardware probe only when a specific unresolved decision needs it. Reuse TypeScript/Bun and local static reports. No shipping hooks, remote assets, process identifiers, real paths, private traces or generated reports in Git.

## Design references

- [FlameScope](https://www.brendangregg.com/flamescope.html) and [Perfetto area selections](https://perfetto.dev/docs/visualization/perfetto-ui#area-selections): select a region before explaining its stacks or events. Keep time heatmaps distinct from workload matrices.
- [Metal counters](https://developer.apple.com/documentation/metal/gpu-counters-and-counter-sample-buffers) and [Metal performance analysis](https://developer.apple.com/documentation/xcode/analyzing-the-performance-of-your-metal-app): distinguish device-specific observations from frame timing.
- [Core ML compute plans](https://developer.apple.com/documentation/coreml/mlcomputeplan): separate expected placement from evidence of execution.
