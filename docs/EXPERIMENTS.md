# Eight performance experiments

Draft for selection, not a release claim. Target `8508986` (#19, retained paint **on**). Vary one thing at a time; #8 uses an explicit non-recycling control because #19 already includes slot reuse. The already-enabled hover improvement is not a ninth saving. No production changes in this draft.

## Snapshot ownership replay

Run `mise run profile:lifetimes` for a separate diagnostic, not one of the eight optimization candidates below. The [replay](../scripts/profile/lifetimes.rs) uses the real Rust capture and row types with 2,000 invented process names. It checks net allocation count and requested bytes against the row vector and string capacities at each boundary. Reallocation releases the old layout and requests the new one, even at the same address.

M1 Max, macOS 15.7.7, optimized arm64 replay at `0e91a2a`. One cycle, bytes:

| Phase | Alloc | Realloc | Free | Requested | Released | Outstanding |
|---|---:|---:|---:|---:|---:|---:|
| Create | 2,001 | 0 | 0 | 396,000 | 0 | 396,000 |
| Reserve for 4,000 rows | 0 | 1 | 0 | 736,000 | 368,000 | 764,000 |
| Shrink to 100 | 0 | 1 | 1,900 | 18,400 | 762,600 | 19,800 |
| Replace | 2,001 | 0 | 101 | 396,000 | 19,800 | 396,000 |
| Evict, keeping one name | 0 | 0 | 2,000 | 0 | 395,986 | 14 |
| Release name | 0 | 0 | 1 | 0 | 14 | 0 |

The 1,546,400 requested bytes are volume, not peak memory. The final zero covers this one single-threaded owner, not allocator caches, other threads, Rune, Metal or the shipping app. The [runner](../scripts/profile/lifetimes.ts) saves phase counts and separate 100-cycle wall times with and without counters. Across four fresh launches each, median wall time per 100 cycles rose from 19.832 ms (19.553–32.003) to 25.217 ms (23.089–27.283). The ranges overlap. Do not treat instrumented time as release cost.

The optional [long run](PERFORMANCE.md#3-allocation-lifetime-analysis) repeats the cycle every three seconds, sampling the child once per minute after release. A missed cycle or a detected power change aborts the run.

## Decision matrix

`—` means not measured. Δ = candidate − control; % = 100 × Δ / control (unavailable for a zero control). Negative means lower cost. Rows use different workloads; **do not sum or compound them**. An isolated allocation or CPU change is not an application CPU change.

| # | Opportunity | Priority | Primary measurement | Control | Candidate | Δ | Δ % | Evidence / decision |
|---|---|---|---|---:|---:|---:|---:|---|
| 1 | Process collection: skip sizing call | Very high | Thread ms / capture | 7.830 | 9.512 | +1.682 | +21.5% | No win; noisy |
| 2 | Rune tabular layout, changing values | High | Thread µs / 19 values | 19.990 | 3.160 | −16.830 | −84.2% | Stable values +155.4%; isolated only |
| 3 | Table: version hash | High | Thread ms / identical refresh | 2.841 | 2.765 | −0.075 | −2.7% | Overlap; rows still rebuilt |
| 3B | Memoize mounted rows | High | Thread ms / identical refresh | 2.985 | 2.667 | −0.318 | −10.7% | All changed +8.4%; fixture only |
| 4 | Metal rendering and submission | High | GPU µs / fragment interval | — | — | — | — | Native backing and presentation unverified |
| 5 | Inline process names | Medium | Thread µs / 2,000 names | 77.71 | 88.95 | +11.24 | +14.5% | Slower in 15/16 pairs |
| 5A | Inline, stable replay | Medium | Thread µs / 850 rows | 115.60 | 118.00 | +2.40 | +2.1% | Overlap |
| 5B | Deferred bytes | Medium | Same | 115.60 | 104.27 | −11.33 | −9.8% | Sorting +56.5% |
| 5C | Shared names | Medium | Same | 115.60 | 137.96 | +22.36 | +19.3% | Slower |
| 5D | Packed string | Medium | Same | 115.60 | 95.18 | −20.42 | −17.7% | Best replay; live benefit unknown |
| 6 | CPU and disk counter map reuse | Medium | Thread µs / 850 identities | 42.92 | 43.28 | +0.37 | +0.9% | Overlap |
| 7 | Kernel buffer reuse | Low | Thread µs / enumeration | 151.32 | 149.37 | −1.95 | −1.3% | Repeat reversed sign |
| 8 | History ring buffer | Very low | Thread ns / update | 55.07 | 26.83 | −28.24 | −51.3% | Already in #19; negligible overall |
| Σ | 5D packed names + 3B row memo | Reject pair | Ticking refresh, thread CPU | 3.391 ms | 3.483 ms | +93 µs | +2.7% | Repeat +2.5%; no rows saved |

[Sanitized measurement data](experiment-data.json) · medians and deltas calculated before rounding. Experiments 1 and 3 compare specific approaches, not every possible collection or incremental rendering strategy. These are exploratory probes, not validated native release snapshots. No new optimization selected.

## What the stacks show

**1 · Process collection.** Size query then data read versus one fresh 1,024-record `KERN_PROC_ALL` buffer with the original sized read on error or invalid length. This is not buffer reuse (#7). Both paths keep disk, task, name and identity checks. One full capture including disposal per second, eight alternating pairs, one discarded warmup then two measured captures per arm. This stress cadence is not the shipping interval. Observed 751–754 processes. Ranges 2.77–16.62 vs 5.69–17.89 ms overlap substantially. Separate 10 s wall recordings: 66/92 vs 109/139 non-wait leaves in `__proc_info`, split between `disk_bytes` (40 vs 67) and `task_info` (26 vs 42). Removing a sizing call did not address those reads. A larger table and growth during enumeration still need fallback tests. Do not remove disk reads: the earlier no-disk control is not functionally equivalent.

**1B · Can one read replace both?** The macOS SDK’s `sys/resource.h` `rusage_info_v2` reports disk bytes, resident size and CPU time, but lacks the thread count, long process name and BSD start-time pair used for identity checks. Conversely `sys/proc_info.h` `proc_taskallinfo` lacks the disk byte counters. Neither alone is an equivalent replacement. This rules out that shortcut, not every possible collection strategy.

**2 · Text shaping.** Current mixed refresh: 3 of 5,510 running samples included `shape_single_run` (`layout_with_scratch → shape_analyzed_paragraph_with_recycled → emit_fast_ltr_run → shape_single_run`), versus 336 including `paint_leaf_text`. Painting cached glyphs is different from shaping. This does not isolate native font cost or establish a reuse win. Before adding a cache, compare repeated stable strings with changing values on the same native viewport; keep font, style, text, zoom, wrapping and accessibility correct.

**3 · Table.** Six alternating launch pairs of the existing 700-row `current` and `version` probes in `scripts/agent/refresh.ts`, one warmup lap then median of five transitions per launch. Version hashes ordered `(pid, start)` to skip repeated key enumeration. Identical R0 ranges overlap (2.746–2.895 vs 2.667–2.939 ms). Key callbacks fell 700 → 0 but both still constructed 19 rows and 152 fields. One changed visible row (R3) cost **+4.6%**, offscreen-only (R4) **−3.0%**, scroll plus refresh (R9) **+0.8%**. Do not adopt version hashing as incremental rendering. See the separate row and cell comparisons below.

Separate 5 s mixed-workload Time Profiler recordings: `build_row → process` in 433/5,510 vs 341/5,326 running samples. Includes diagnostic `span → boundary → cpu` overhead. Both traces include resets; do not turn these counts into R0 timings. The runtime has no native display or GPU.

**4 · Metal.** Historical native pilot: 76 matched buffers, median creation-to-commit 217.979 µs, vertex 67.354 µs, fragment 1,048.688 µs. 28/766 running samples included `IOGPUMetalCommandQueue`, e.g. `_submitCommandBuffers → IOGPUCommandQueueSubmitCommandBuffers → iokit_user_client_trap`. Not a retained-paint baseline. Pinned Rune’s `rune-host/src/window/surface.rs` describes fullscreen blit restoration on Metal. `app/options.rs` documents an 8 MiB Apple Silicon default backing cap. At 1160×740 and 2×, one four-byte texture is 13,734,400 B, above that cap. Compare control, `partial-damage` alone and, separately, `partial-damage` with `retain_large_damage(true)`. Verify actual backing use, memory, matched submissions, GPU execution, presentation and visual correctness. Never add the three intervals as frame latency.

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

## Follow-up probes

Exploratory thread CPU, not release gates. Other work was running on the Mac; discarded a run interrupted by compilation. Raw launch results in `experiment-data.json` → `followup`. Each control belongs to its own experiment.

**2 · Rune text.** Compared `layout_rich` against `layout_live_tabular_into` with one slot per value. SystemMono 14/400, 2×, 19 five-character percentages, 10 warmup and 100 timed batches, eight balanced launches per arm. Stable: **1.072 → 2.739 µs** per batch; both shaped zero new layouts. Cycling 1,000 values: **19.990 → 3.160 µs**, 810 → 0 new layouts over 1,900 calls. The candidate used 1,900 tabular slots. This measures a partly cold ordinary layout cache versus an already verified digit template. Not a general cache win: normal text also warms up. Separate 3 s looping profiles were predominantly warm (`_platform_memcmp` 733/2,540 vs 326/2,527 non-wait leaves; `layout_live_tabular_into` 303/2,527). Neither path measures drawing, accessible updates or native font behavior. In the repeated R0 and R6 fixtures below the median new layout count was zero. Do not convert the table to live text based on this probe.

**3B · Genuine incremental refresh.** 700 rows, six permutations of current / Rune `memo` per row / `memo` per cell. One warmup lap, median of five transitions per launch. Fixed default view, synthetic changes only. Row key uses PID; version includes position, start, name, status and fixture metrics. Cell variant still formats and clones the value for its version. Neither is a general invalidation scheme.

| Transition | Current ms | Row ms | Cell ms | Row builds, current → row memo |
|---|---:|---:|---:|---:|
| Identical | 2.985 | 2.667 | 3.039 | 19 → 0 |
| One visible | 1.795 | 1.524 | 1.870 | 19 → 1 |
| Offscreen only | 0.940 | 0.616 | 0.893 | 19 → 0 |
| All changed | 2.543 | 2.756 | 2.868 | 19 → 19 |
| Scroll + refresh | 4.993 | 5.022 | 5.629 | 46 → 27 |

Separate 3 s mixed wall profiles (current / rows / cells): `table::process` appeared in 155/2,367, 48/2,437 and 230/2,452 non-wait stacks; `paint_node_box` in 238, 321 and 268. Not per-transition CPU times.

Identical ranges 2.815–3.019 vs 2.537–2.788 ms. All-changed requested bytes rose 20,400 → 104,796. Per-row instrumentation also disappears on hits. Recheck with realistic counter churn and without that instrumentation. A shipping version must invalidate selection, pins, columns, paths, tree state, styles, handlers and accessible descriptions too. No adoption yet.

**5A–D · Matched process loop.** `mise run profile:names` builds isolated copies; `--live` adds a separate sampler stress check. Ten balanced launches per mode, 120 refreshes each after three warmups. Real row and counter code, invented task/disk records, replacement of old rows, and 19 owned display strings, not Rune drawing. Churn alternates ~5% PID reuse and ~5% same-identity renames. Includes malformed UTF-8, Unicode and long names; asserts decoded output, search, pair ordering and PID reuse. Synthetic records do not exercise truncated basename recovery. Separate allocator builds and separate 3 s stable wall samples.

| Storage | Stable µs | Churn µs | Search µs | Sort µs | Stable alloc / realloc / free | Requested B | `process_rows` leaves / non-wait |
|---|---:|---:|---:|---:|---:|---:|---:|
| `String` | 115.60 | 121.14 | 132.12 | 223.80 | 871 / 43 / 871 | 216,434 | 792 / 2,499 |
| 5A inline 22 | 118.00 | 123.06 | 142.09 | 226.46 | 107 / 43 / 107 | 208,805 | 717 / 2,510 |
| 5B boxed bytes | 104.27 | 108.05 | 123.81 | 350.36 | 871 / 1 / 871 | 208,960 | 758 / 2,506 |
| 5C `Arc<str>` | 137.96 | 144.31 | 154.95 | 252.37 | 107 / 43 / 107 | 218,776 | 1,005 / 2,521 |
| 5D packed UTF-8 | 95.18 | 99.88 | 119.78 | 215.37 | 65 / 43 / 65 | 214,616 | 901 / 2,506 |

Independent rebuild and repeat: stable 113.61 µs → 133.86 / 102.11 / 135.70 / 95.57 µs (5A–D). Inline varied considerably; packed saved 15.9% and deferred sorting regressed 55.9% again. See `namesRepeat` for the same variant order and timing units.

5A’s original +14.5% is a different 2,000-name construction/drop workload. 5B decodes repeatedly on sort (1,304 allocations, 433 reallocations). 5C shares the previous counter lookup and compares bytes, but grows each previous entry from 32 to 48 B. 5D decodes once into a capture-owned string; rows hold byte ranges. Stable ranges 113–120 vs 94–103 µs. About 20 µs saved, not milliseconds. Every consumer must keep the correct capture alive. A four-mode live pilot had no clear packed win; no five-way controlled live result, signed size or footprint comparison. Recheck before taking on that ownership change.

## Combined replay: packed UTF-8 + row memoization

**Reject this pair for the default CPU view.** Runtime is displayed to the second. Advancing time by three seconds invalidated every mounted row even when all other counters stayed flat. Ticking refreshes were slower in 15 of 16 launch pairs. Rust allocation calls (including reallocations) fell 17.4%, but requested bytes rose 26.9% and median launch p95 CPU rose 3.1% / 3.5%. Requested bytes are not retained memory. This comparison does not isolate packed names alone.

| Work per refresh | Current ms | Combined ms | Δ | Repeat Δ | Row builds |
|---|---:|---:|---:|---:|---:|
| Frozen time, unchanged | 1.188 | 1.004 | −15.5% | −16.5% | 19 → 0 |
| Frozen, PID 1 active | 0.874 | 0.694 | −20.7% | −22.8% | 19 → 1 |
| Frozen, PID 850 active | 0.966 | 0.748 | −22.5% | −17.1% | 19 → 1 |
| Runtime advances | 1.588 | 1.632 | +2.8% | +5.2% | 19 → 19 |
| Runtime + rotating 10% active | 3.681 | 3.755 | +2.0% | +0.2% | 19 → 19 |
| Same plus scroll | 4.960 | 5.085 | +2.5% | +3.4% | 26 → 26 |
| **Three ticking scenarios** | **3.391** | **3.483** | **+2.7%** | **+2.5%** | **unchanged** |
| All six equally weighted | 2.200 | 2.144 | −2.5% | −3.0% | 20.2 → 11 |

`mise run profile:combined` · Two sets of eight balanced launch pairs on the same binaries. Median of launch means; 10 warmups then 20 measured transitions per case. Aggregates use measured totals per launch, not isolated deltas. First ticking range 3.360–3.533 → 3.448–3.632 ms; repeat 3.322–3.392 → 3.393–3.620 ms. The frozen cases exaggerate real reuse. Even PID 850 (probe label `offscreen`) sorts into view when active.

850 invented records, actual process loop through publication, sorting, default Rune view and headless frame at 1160×740, 2×. Scroll steps 34 points. Checks names, CPU times, row counts, order and counter digests. Both arms include allocator and row counters, not per-field timers. Separate three-second wall stacks including warmup: `memo::` in 16/2,370 → 199/2,378 non-wait observations; `table::process` 140 → 165. Not CPU durations. See `combinedReplay` in the data file.

One thread, synthetic clock and counters, no kernel reads, history insertion, native Metal, presentation or signed idle measurement. Another rtipp was running. Memo dependencies cover this fixed fixture only. No shipping change.

## Evidence required for each decision

- Record revision, one-variable patch, executable digest, hardware, OS, power, workload, warmup, sample count, order and raw runs. Alternate control/candidate order. Report medians and ranges; overlap is inconclusive, not proof of equivalence.
- Collect symbolicated stacks separately for **both** builds. Keep folded stacks, searchable timelines, flame graphs and native traces local. Publish only sanitized paths, counts and timing summaries. Sample counts are not call durations. Match Metal command buffers to vertex and fragment intervals; report CPU, GPU and presentation separately.
- Report CPU, tail latency where relevant, Rust allocator calls and requested bytes, RSS, footprint and stripped size. Check correctness, work completed and missing data before claiming a win. Omission of required readings is a diagnostic control, never a candidate.
- Record **keep / reject / inconclusive** with rationale and risks. Wait for user selection before integrating. Rerun the same workloads on a single combined build against the unchanged control. Include refresh while scrolling, presentation gaps, accessible selection, missed readings and idle CPU at 3 s. Confirm on the signed binary.

See [measurement instructions](RENDERING.md) and [the release checks](PLAN.md#checks). Native measurement requires an unlocked Mac, a visible uncovered window and no competing app or build.
