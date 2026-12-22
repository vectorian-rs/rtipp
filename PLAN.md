# topppp — MVP plan

## Assignments

**User approved moving past 0A to a live prototype.** Run 0B and Phase 1 in parallel. Target a native demo within 2–3 hours of kickoff, not a release. Stop performance investigations for now. Keep the [baseline](#results); revisit static redraw, CPU, RSS and size before release. [SPEC.md](SPEC.md) still defines the MVP.

Start both worktrees from the same planning commit. No Git remote is configured: these are local reviews, not hosted PRs. Verify your branch before committing. Do not edit the other worktree or merge into main.

- **Worker 1 — UI** · `feat/process-ui` in `../topppp-ui`. Own src/main.rs, src/view.rs and Rune features in Cargo.toml/Cargo.lock. Get a scrollable summary and table on screen with invented rows first. Then search, sort, selection, keyboard and pause controls. Keep the existing Metal build; add only needed features. Use a temporary local fixture matching the contract below. PM removes it at integration.
- **Worker 2 — readings** · `feat/live-sample` in `../topppp-sample`. Own `src/sample.rs` and sysinfo in Cargo.toml/Cargo.lock. Implement the synchronous sampler and tests below. Temporarily add `mod sample;` to your local main.rs for `cargo test --locked`; remove it before handoff. No UI, scheduler or live data in output.
- **PM — integration on main.** Review sample first, then UI. Keep both dependency changes, regenerate the combined lockfile with Cargo if necessary and inspect the diff. Replace the fixture with a single interruptible worker, wire pause/resume and shutdown, and run [checks](#checks) and the native demo. Do not merge investigation builds. Workers report commit SHA, checks, gaps and blockers at handoff; flag blockers immediately.

**Shared contract** (`src/sample.rs`, public fields, std types). `Sampler::new()`, `Sampler::capture(&mut self) -> Result<Capture, String>`; recreate on resume. Bytes, seconds, CPU percent; unknown CPU is `None`. Agree changes with PM first.

```rust
struct Capture { at: SystemTime, cpu: Option<f32>, used: u64, total: u64, rows: Vec<Row> }
struct Row { pid: u32, start: Option<u64>, name: String, status: String, cpu: Option<f32>, rss: Option<u64>, runtime: Option<u64> }
```

**Checkpoints from kickoff:** 45 min — show fixture and verify two reads independently. 90 min — hand off runnable slices, integrate live rows first. 2–3 h — demonstrate search by name/PID, memory sort, selection across three refreshes, pause/search/resume and clean quit. If behind, show the live read-only table first and list missing interactions. Defer fixture stress tests, performance comparisons and release verification, not privacy or correctness.

## 0A — measure Rune before building the table

- [x] Create one root Cargo binary with only `src/main.rs` and a lockfile. The PM initialized `main` and excluded `/target/` and the local `neohtop/` reference from Git.
- [x] Open a native window with one label. Only dependency: [Rune](https://github.com/anomalyco/rune/tree/fdd556d06cf154b9c5667f1b04d272b6dcada424) pinned to `fdd556d06cf154b9c5667f1b04d272b6dcada424`. Disable defaults; try `metal-backend`, `uber-shaders` and `accessibility`. Check the pinned `examples/launch-floor` for startup and fonts. Add only proven needs.
- [x] Run [checks](#checks). Record stripped bytes, launch to first paint, idle RSS/CPU, resolved features and native Metal activity under [results](#results). Mark unavailable measurements explicitly. No table, simulated data or `sysinfo` yet.
- [x] User reviewed the baseline and prioritized a working prototype over further tuning.

## 0B — prove the UI

- [ ] Add `text-edit` and `virtual-list` as needed. Build the summary and controls, then the table.
- [ ] In `src/main.rs` and `src/view.rs`, render the specified window with 2,000 deterministic invented rows. Include long and non-ASCII names, ties, zeros, unknown values and a multi-core process. Use Rune’s `virtual_rows`. Wire search, sort, selection, pause and 3-second simulated changes. Do not design a provider interface around fake rows.
- [ ] Exercise the fixture with Rune’s development-only `--tree`, `--snap` and `--script` support. Verify focus, search, sort and scrolling across a refresh. Check VoiceOver, keyboard navigation, font coverage and Metal presentation on the real Mac. Do not ship the fixture or headless tools.
- [ ] Measure the stripped native window using the protocol below. Compare Rune defaults with the lean build on the same fixture and release profile. The defaults build is a temporary comparison only. Inspect resolved features rather than guessing what ships.

**Prototype decision:** integrate as soon as the table and sampler work. The full fixture and native checks remain MVP follow-up. No second renderer or Rune fork.

## Phase 1 — live readings

- [ ] In `src/sample.rs`, use `sysinfo` with only the required system features. Check the reference version (0.35.2) against macOS field semantics and refresh options before pinning. Avoid broad refreshes that request command lines, environment, disk or network data. Keep CPU baselines across readings, not across pauses or PID reuse.
- [ ] Replace simulated changes with one interruptible worker in `src/main.rs`. Follow Rune’s `examples/background` handle update pattern. Verify delivery under a stalled UI, discard obsolete results, wake on pause/resume/quit and avoid waiting on the UI during shutdown. Remove production fake data.
- [ ] Wire loading, unavailable, stale, recovery and paused states. Compare readings against Activity Monitor or `ps` over equivalent windows. Distinguish resident bytes from memory footprint and one-core CPU from system CPU. Investigate disagreements rather than adjusting readings to match unlike metrics.
- [ ] Verify first and second samples, a new process, process exit, pause during capture, rapid resume, sleep/wake and quit while waiting. Use small deterministic tests for PID reuse, missing-last sorting in both directions, ties, query matching and late results; simulate failures without requiring privileged processes.

**Done:** follow a busy process across at least three live refreshes, keep sorting and searching while paused, then resume without a stale update or selection jump.

## Phase 2 — verify the release candidate

- [ ] Run the checks below. Exercise the full [spec](SPEC.md) with the native release build, including narrow windows, keyboard-only use and VoiceOver. Confirm no privileged prompts, outbound traffic, live data in logs or worker surviving close.
- [ ] Repeat measurements with live data. Compare NeoHtop on the same Mac, workload and interval if a comparable release build is available. Report differences in enabled functionality. Confirm the deployment floor on the oldest supported macOS available; list any unverified versions.
- [ ] Record results and unresolved limits below. Review license notices for reused code and shipped dependencies. Keep existing installations and preferences untouched. Distribution, signing and replacing another application require a separate decision.

## Checks

From the root **after the Cargo package exists**, using the native arm64 toolchain:

```sh
export MACOSX_DEPLOYMENT_TARGET=15.0
rustc -vV
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release --target aarch64-apple-darwin
cargo tree --locked --target aarch64-apple-darwin -e normal,features
bin=target/aarch64-apple-darwin/release/topppp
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

**0A · 1a31448 · static label · [history](benchmarks.jsonl).** M1 Max, macOS 15.7.7, 50 Hz, low power off, Rust 1.99.1, stripped release. Rune defaults off; `text-system` enables native text instead of the lean no-op glyph path. No CPU boot renderer or runtime WGSL compiler in the resolved features.

- 12,468,544 bytes (passes). After 30 s warm-up, 60 s mean: 77.22 MB RSS and 8.30% of one core (both miss). No sampler or process rows.
- Separate 5 s Instruments Metal System Trace: 149 command buffer submissions and 149 presentation callbacks for topppp during seconds 2–5 (~50/s). First presentation callback at trace +1,063 ms includes 923 ms of instrumented process creation. Not a cold launch measurement. Raw trace stays local at `target/baseline.trace`.
- WindowServer confirmed an on-screen window. Label appearance, manual close and energy usage remain unchecked. Next proposed experiment: isolate the recurring redraw, then repeat the same idle run and trace before adding UI.
