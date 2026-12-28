# rtipp performance review in 128 lines

## 1. What counts as improvement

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

## 2. Phase 1 — Trustworthy snapshots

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

## 3. What to read first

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

## 4. Phase 2 — Function-level attribution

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

## 5. What the allocation counters establish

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

## 6. Native code and inlining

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

## 7. Phase 3 — Allocation and resource lifetimes (proposal only)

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

## 8. Phases 4 and beyond (proposals only)

- Phase 4: remove measured application churn one owner at a time.
- Test reusable name storage without weakening identity or UTF-8 correctness.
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
