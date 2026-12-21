# topppp — MVP plan

## Assignments

**Current: 0A only.** [SPEC.md](SPEC.md) defines the MVP. Both workers may start now. No 0B work before user approval.

- **Worker 1 — build.** Own only `Cargo.toml`, `Cargo.lock` and `src/main.rs`. Complete the first two 0A items. Build stripped arm64 release with the [checks](#checks) below. Verify the label appears and close quits. Report the exact binary path, SHA-256, profile, enabled features and check results to the PM. Freeze that build for measurement; no further edits or rebuilds until requested.
- **Worker 2 — instrumentation.** Own only `scripts/bench.ts`. Audit pinned Rune features and available Instruments tools. Use TypeScript with Bun built-ins and macOS tools, no shell script, packages or app dependencies. `bun scripts/bench.ts <release-binary>` emits one JSON line per run: UTC, build revision, host, SHA-256, architecture, deployment target, bytes, idle CPU and RSS with units per [protocol](#measurement-protocol). Use `null` for unavailable readings. Clean up only the launched child, including on interruption. Include a small self-check. Report how to verify first paint, Metal and energy separately.
- **PM — this planning session.** Review both changes, verify the frozen binary identity, run the benchmark and retain comparable results. Check first paint and GPU activity with Instruments, not process spawn or linkage. Update [results](#results), report gaps and request approval.

## 0A — measure Rune before building the table

- [ ] Create one root Cargo binary with only `src/main.rs` and a lockfile. The PM initialized `main` and excluded `/target/` and the local `neohtop/` reference from Git.
- [ ] Open a native window with one label. Only dependency: [Rune](https://github.com/anomalyco/rune/tree/fdd556d06cf154b9c5667f1b04d272b6dcada424) pinned to `fdd556d06cf154b9c5667f1b04d272b6dcada424`. Disable defaults; try `metal-backend`, `uber-shaders` and `accessibility`. Check the pinned `examples/launch-floor` for startup and fonts. Add only proven needs.
- [ ] Run [checks](#checks). Record stripped bytes, launch to first paint, idle RSS/CPU, resolved features and native Metal activity under [results](#results). Mark unavailable measurements explicitly. No table, simulated data or `sysinfo` yet.
- [ ] **Stop for user review.** Report the baseline and wait for approval before 0B. If the empty window exceeds the budget, investigate before adding more UI.

## 0B — prove the UI

- [ ] Add `text-edit` and `virtual-list` as needed. Build the summary and controls, then the table.
- [ ] In `src/main.rs` and `src/view.rs`, render the specified window with 2,000 deterministic invented rows. Include long and non-ASCII names, ties, zeros, unknown values and a multi-core process. Use Rune’s `virtual_rows`. Wire search, sort, selection, pause and 3-second simulated changes. Do not design a provider interface around fake rows.
- [ ] Exercise the fixture with Rune’s development-only `--tree`, `--snap` and `--script` support. Verify focus, search, sort and scrolling across a refresh. Check VoiceOver, keyboard navigation, font coverage and Metal presentation on the real Mac. Do not ship the fixture or headless tools.
- [ ] Measure the stripped native window using the protocol below. Compare Rune defaults with the lean build on the same fixture and release profile. The defaults build is a temporary comparison only. Inspect resolved features rather than guessing what ships.

**Decision:** proceed if Metal, input, virtual scrolling and accessibility work without continuous redraw. If a requirement fails, stop and report the blocker. If a target is missed, identify the largest measured cost and decide whether to accept it before adding features. Do not silently add a second renderer or fork Rune.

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

Not measured yet. Replace this line with one entry per milestone (0A empty window, 0B simulated, 2 live): build, workload, measurements, limits and decision.
