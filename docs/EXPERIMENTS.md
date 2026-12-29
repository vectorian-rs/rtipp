# Eight performance experiments

Draft for selection, not a release claim. Target `8508986` (#19, retained paint **on**). Vary one thing at a time; #8 uses an explicit non-recycling control because #19 already includes slot reuse. The already-enabled hover improvement is not a ninth saving. No production changes in this draft.

## Decision matrix

`—` means not measured. Δ = candidate − control; % = 100 × Δ / control (unavailable for a zero control). Negative means lower cost. Rows use different workloads; **do not sum or compound them**. An isolated allocation or CPU change is not an application CPU change.

| # | Opportunity | Priority | Primary measurement | Control | Candidate | Δ | Δ % | Evidence / decision |
|---|---|---|---|---:|---:|---:|---:|---|
| 1 | Process collection: skip sizing call | Very high | Thread ms / capture | 7.830 | 9.512 | +1.682 | +21.5% | No win; noisy |
| 2 | Text shaping reuse | High | Thread ms / stable refresh shaping | — | — | — | — | Stacks only; no isolated pair |
| 3 | Table: version hash | High | Thread ms / identical refresh | 2.841 | 2.765 | −0.075 | −2.7% | Overlap; rows still rebuilt |
| 4 | Metal rendering and submission | High | GPU µs / fragment interval | — | — | — | — | Historical pilot only |
| 5 | Inline process names | Medium | Thread µs / 2,000 names | 77.71 | 88.95 | +11.24 | +14.5% | Slower in 15/16 pairs |
| 6 | CPU and disk counter map reuse | Medium | Thread µs / 850 identities | 42.92 | 43.28 | +0.37 | +0.9% | Overlap |
| 7 | Kernel buffer reuse | Low | Thread µs / enumeration | 151.32 | 149.37 | −1.95 | −1.3% | Repeat reversed sign |
| 8 | History ring buffer | Very low | Thread ns / update | 55.07 | 26.83 | −28.24 | −51.3% | Already in #19; negligible overall |
| Σ | Selected changes together | Pending selection | Visible idle CPU, % of one core | — | — | — | — | New measured pair required |

[Sanitized measurement data](experiment-data.json) · medians and deltas calculated before rounding. Experiments 1 and 3 compare specific approaches, not every possible collection or incremental rendering strategy. These are exploratory probes, not validated native release snapshots. No new optimization selected.

## What the stacks show

**1 · Process collection.** Size query then data read versus one fresh 1,024-record `KERN_PROC_ALL` buffer with the original sized read on error or invalid length. This is not buffer reuse (#7). Both paths keep disk, task, name and identity checks. One full capture including disposal per second, eight alternating pairs, one discarded warmup then two measured captures per arm. This stress cadence is not the shipping interval. Observed 751–754 processes. Ranges 2.77–16.62 vs 5.69–17.89 ms overlap substantially. Separate 10 s wall recordings: 66/92 vs 109/139 non-wait leaves in `__proc_info`, split between `disk_bytes` (40 vs 67) and `task_info` (26 vs 42). Removing a sizing call did not address those reads. A larger table and growth during enumeration still need fallback tests. Do not remove disk reads: the earlier no-disk control is not functionally equivalent.

**2 · Text shaping.** Current mixed refresh: 3 of 5,510 running samples included `shape_single_run` (`layout_with_scratch → shape_analyzed_paragraph_with_recycled → emit_fast_ltr_run → shape_single_run`), versus 336 including `paint_leaf_text`. Painting cached glyphs is different from shaping. This does not isolate native font cost or establish a reuse win. Before adding a cache, compare repeated stable strings with changing values on the same native viewport; keep font, style, text, zoom, wrapping and accessibility correct.

**3 · Table.** Six alternating launch pairs of the existing 700-row `current` and `version` probes in `scripts/agent/refresh.ts`, one warmup lap then median of five transitions per launch. Version hashes ordered `(pid, start)` to skip repeated key enumeration. Identical R0 ranges overlap (2.746–2.895 vs 2.667–2.939 ms). Key callbacks fell 700 → 0 but both still constructed 19 rows and 152 fields. One changed visible row (R3) cost **+4.6%**, offscreen-only (R4) **−3.0%**, scroll plus refresh (R9) **+0.8%**. Do not adopt version hashing as incremental rendering. True row reuse remains untested.

Separate 5 s mixed-workload Time Profiler recordings: `build_row → process` in 433/5,510 vs 341/5,326 running samples. Includes diagnostic `span → boundary → cpu` overhead. Both traces include resets; do not turn these counts into R0 timings. The runtime has no native display or GPU.

**4 · Metal.** Historical native pilot: 76 matched buffers, median creation-to-commit 217.979 µs, vertex 67.354 µs, fragment 1,048.688 µs. 28/766 running samples included `IOGPUMetalCommandQueue`, e.g. `_submitCommandBuffers → IOGPUCommandQueueSubmitCommandBuffers → iokit_user_client_trap`. Not a retained-paint baseline. Need a supported Metal damage path and matched native submissions, GPU execution, actual presentation and visual checks; never add the three intervals as frame latency.

## Isolated replays 5–8

Apple M1 Max, macOS 15.7.7, AC, Low Power Mode off, Rust 1.99.1, arm64 release `z`, LTO, one codegen unit, symbols retained. Two sets of eight alternating pairs, reversing starting order for the repeat. Each launch measured a batch using `CLOCK_THREAD_CPUTIME_ID` after warmup. Matrix uses set one; repeat below. Separate 3 s `/usr/bin/sample` runs per arm, nominal 1 ms; example **leaf observations**, not CPU times. Two diagnostic binaries dispatch the four cases; only the selected case executes. An earlier pilot linked debug dependencies and was discarded. No application CPU, energy or memory claim: another rtipp instance was running.

| # | Set 1 control range → candidate range | Repeat medians | Repeat Δ | Candidate cheaper / 16 | Stack evidence (control → candidate) |
|---|---|---|---:|---:|---|
| 5 | 75.97–107.24 → 87.59–104.13 µs | 75.34 → 87.16 µs | +15.7% | 1 | `_nanov2_free` 389/2,518 → `_platform_memmove` 682/2,549 |
| 6 | 41.95–43.33 → 42.02–44.07 µs | 41.26 → 41.78 µs | +1.3% | 4 | `RandomState::hash_one` 530/2,512 → 471/2,540 |
| 7 | 84.00–313.98 → 99.80–385.28 µs | 89.08 → 100.37 µs | +12.7% | 6 | `sysctl → __sysctl` 67/77 → 114/131 |
| 8 | 53.75–62.05 → 26.47–27.24 ns | 53.31 → 26.07 ns | −51.1% | 16 | `History::expire` 329/2,528 → `History::next` 693/2,515 |

- **5:** 500 batches of 2,000 invented names per launch, through actual `Row::new` and `set_name`, including drop. 80% short ASCII plus equal groups of long, invalid UTF-8 and two multibyte boundary cases. Local candidate `266474f` uses 22 inline bytes. Both rows 184 B. Prior equal-input allocator replay: alloc + realloc 2,101 → 501 (−76.2%), frees 2,001 → 301, reallocations 100 → 200, requested bytes 398,858 → 382,244. Fewer calls did not mean less CPU. No live name recovery or UI in replay.
- **6:** 1,000 updates of 850 synthetic identities, one reused PID each time. Actual `usage` and `disk_rates`; asserted 849 valid CPU deltas after warmup. A fresh map versus two maps alternating clear/reserve/swap. Extra retained storage without demonstrated benefit. Disk reset and exit checks still required before shipping.
- **7:** 12 live enumerations per launch, 752–754 processes; same size query and validation, fresh vs cleared/reserved typed buffer. Overlapping ranges and sign reversal. No row decoding in this scope.
- **8:** One million simulated 3 s ticks after 500 warmups, ten cores, pending and displayed histories, checking the newest value. Old implementation adjusted to 121 points / 360 s versus #19's fixed slots. Includes expiry policy and transfer, not just allocation. At most tens of nanoseconds per scheduled tick here; keep bounded history for behavior, not a CPU target. See [earlier ring and gap checks](RENDERING.md).

## Evidence required for each decision

- Record revision, one-variable patch, executable digest, hardware, OS, power, workload, warmup, sample count, order and raw runs. Alternate control/candidate order. Report medians and ranges; overlap is inconclusive, not proof of equivalence.
- Collect symbolicated stacks separately for **both** builds. Keep folded stacks, searchable timelines, flame graphs and native traces local. Publish only sanitized paths, counts and timing summaries. Sample counts are not call durations. Match Metal command buffers to vertex and fragment intervals; report CPU, GPU and presentation separately.
- Report CPU, tail latency where relevant, Rust allocator calls and requested bytes, RSS, footprint and stripped size. Check correctness, work completed and missing data before claiming a win. Omission of required readings is a diagnostic control, never a candidate.
- Record **keep / reject / inconclusive** with rationale and risks. Wait for user selection before integrating. Rerun the same workloads on a single combined build against the unchanged control. Include refresh while scrolling, presentation gaps, accessible selection, missed readings and idle CPU at 3 s. Confirm on the signed binary.

See [measurement instructions](RENDERING.md) and [the release checks](PLAN.md#checks). Native measurement requires an unlocked Mac, a visible uncovered window and no competing app or build.
