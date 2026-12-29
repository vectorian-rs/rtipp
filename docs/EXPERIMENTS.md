# Eight performance experiments

Draft for selection, not a release claim. Target `8508986` (#19, retained paint **on**). Vary one thing at a time; #8 uses an explicit non-recycling control because #19 already includes slot reuse. The already-enabled hover improvement is not a ninth saving. No production changes in this draft.

## Decision matrix

`—` means not measured. Δ = candidate − control; % = 100 × Δ / control (unavailable for a zero control). Negative means lower cost. Rows use different workloads; **do not sum or compound them**. An isolated allocation or CPU change is not an application CPU change.

| # | Opportunity | Priority | Primary measurement | Control | Candidate | Δ | Δ % | Evidence / decision |
|---|---|---|---|---:|---:|---:|---:|---|
| 1 | Process collection | Very high | Thread ms / full capture | 14.16–16.85 | — | — | — | Historical attribution only |
| 2 | Text shaping reuse | High | CPU / stable text refresh | — | — | — | — | Isolate shaping from glyph emission |
| 3 | Incremental table refresh | High | CPU / identical refresh | — | — | — | — | Check identical and one-cell changes |
| 4 | Metal rendering and submission | High | GPU µs / fragment interval | — | — | — | — | Match host submissions and GPU execution |
| 5 | Inline process names | Medium | Rust alloc + realloc / 2,000 names | 2,101 | 501 | −1,600 | −76.2% | Isolated replay only |
| 6 | CPU and disk counter map reuse | Medium | CPU / baseline update | — | — | — | — | Verify process exit and PID reuse |
| 7 | Kernel buffer reuse | Low | CPU / enumeration | — | — | — | — | Earlier CPU result inconclusive |
| 8 | History ring buffer | Very low | CPU ns / update | — | — | — | — | Match retention, check gaps |
| Σ | Selected changes together | Pending selection | Visible idle CPU, % of one core | — | — | — | — | New measured pair required |

## Evidence required for each decision

- Record revision, one-variable patch, executable digest, hardware, OS, power, workload, warmup, sample count, order and raw runs. Alternate control/candidate order. Report medians and ranges; overlap is inconclusive, not proof of equivalence.
- Collect symbolicated stacks separately for **both** builds. Keep folded stacks, searchable timelines, flame graphs and native traces local. Publish only sanitized paths, counts and timing summaries. Sample counts are not call durations. Match Metal command buffers to vertex and fragment intervals; report CPU, GPU and presentation separately.
- Report CPU, tail latency where relevant, Rust allocator calls and requested bytes, RSS, footprint and stripped size. Check correctness, work completed and missing data before claiming a win. Omission of required readings is a diagnostic control, never a candidate.
- Record **keep / reject / inconclusive** with rationale and risks. Wait for user selection before integrating. Rerun the same workloads on a single combined build against the unchanged control. Include refresh while scrolling, presentation gaps, accessible selection, missed readings and idle CPU at 3 s. Confirm on the signed binary.

See [measurement instructions](RENDERING.md) and [the release checks](PLAN.md#checks). Native measurement requires an unlocked Mac, a visible uncovered window and no competing app or build.
