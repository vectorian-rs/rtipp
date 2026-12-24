# rtipp — design decisions and rewrite research

**Background only.** Start with [AGENTS.md](../AGENTS.md). The reference inventory below is not a backlog.

## Decision

Build a read-only process monitor for M-series Macs. Use Rust for both sampling and UI, Rune for rendering and Metal as the only graphics backend. One native window should answer three questions: what is busy, where is a particular process, and how is it changing?

Rune lets us remove the webview and IPC while keeping a custom table and agent-driven visual checks. AppKit or SwiftUI could reduce shipped framework code, but would introduce Rust bindings or a second language. Rune’s size, energy cost and pre-release APIs are the trade-off. Verify them in Phase 0 before building the full monitor. A small source tree is not evidence of a small executable.

## Apple Silicon rendering (decided)

Use **Rune’s native Metal renderer**. Rune builds the UI from Rust; Metal is Apple’s API for drawing it on the GPU. We do not need a second renderer, handwritten shaders or a GPU abstraction. GPU acceleration here means drawing the app, not collecting GPU utilization statistics.

- At [Rune `fdd556d0`, Cargo features](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune/Cargo.toml#L453-L475), `metal-backend` is native and enabled by default. The manifest supersedes older guidance about a wgpu fallback. `direct-metal` is not evidence of a faster path.
- **Release: Metal only, Rune defaults off.** Set `default-features = false`, explicitly enable `metal-backend` and use Rune’s precompiled `.metallib` shaders. Start from the [launch-floor manifest](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/examples/launch-floor/Cargo.toml), not its full list: omit X11 and SVG, retain accessibility, add `text-edit` and `virtual-list`. Verify font coverage and required shaders on device before trimming those. No alternate renderer, CPU boot painter, runtime shader compiler, media, PDF or browser features. Keep headless tooling out of release builds. No Rune fork.
- **Check the result:** inspect `cargo tree --target aarch64-apple-darwin -e normal,features` for features pulled back in by dependencies. Compare stripped release executable and `.app` sizes against the same UI with Rune defaults. Count shipped bytes, not the checkout or `target/`. Other OS backends may already be excluded by target; measure savings rather than assuming them.
- Keep sampling off the UI thread. Rune still does layout and input handling on the CPU. Draw visible rows plus overscan, update on new data or interaction, and let the display pace scrolling. Never poll processes at display refresh rate or run a permanent animation loop. The goal is smooth interaction and nearly no GPU work while unchanged.
- **Prove it on hardware:** the available baseline is an M1 Max running macOS 15.7.7, not a minimum-version claim. Verify the release binary with `file`, then use Instruments’ Metal System Trace to confirm GPU submissions, check frame times while scrolling through a sample update, and look for repeated frames while idle, paused and occluded. Check 60 Hz and ProMotion where available. Compare CPU, GPU and energy use under the same workload. Headless output alone cannot establish acceleration or smoothness.

## What the reference actually does

NeoHtop already has a Rust monitor. The rewrite replaces Svelte, stores, Tauri commands and their serialization boundary with one native Rust UI. It is not a reason to rewrite proven sampling math, nor to copy the whole backend.

| Area and local evidence | Keep first | Explicitly outside the proposed first cut |
| --- | --- | --- |
| `neohtop/src-tauri/src/sampling.rs`, `monitoring/`, `src-tauri/Cargo.toml` | One persistent `sysinfo` sampler (reference uses 0.35.2), CPU and memory totals, process readings, pause/resume, 3 s default | Configurable cadence (reference clamps to 1.5–30 s), bounded trend history, per-core charts, storage, network interfaces, GPU and driver integrations |
| Under `neohtop/src/lib/`: `definitions/default-config.json`, `stores/processes.ts`, `components/process/` | Flat list, name, PID, status, CPU, resident memory, runtime; CPU descending initially; stable selection | User, virtual memory, disk I/O, extra columns, column settings, native icons, pinning and 15-row pagination; use scrolling instead |
| `neohtop/src/lib/utils/index.ts`, `process-tree.js`, `neohtop/src-tauri/src/monitoring/port_monitor.rs` | Literal name and PID search; sortable columns | Comma terms, regex, `:3000` / `port:443`, status and numeric filters, parent context and family totals. If ports return, scan only on explicit port queries. |
| `neohtop/src/lib/components/modals/`, `neohtop/src-tauri/src/commands.rs` | Selection and visible identity; read-only | Full inspector, command lines, environment and process termination. Hidden sensitive columns are not a reason to collect their data. |
| `neohtop/src-tauri/src/{companion,desktop,preferences,telemetry}.rs`, `neohtop/docs/usage.md` | Keyboard navigation, clear focus, close means quit | Tray/menu bar, background mode, preferences, 24 themes, analytics, website and distribution automation. No network calls from the app. |

If scope expands, preserve the tricky behavior, not just the controls. History must distinguish missing samples from zero and mark gaps after pauses. Tree search must retain ancestors without double-counting. A tray must reuse the same sample, never start a second poller. See `neohtop/scripts/{resource-history,process-tree}.test.mjs` and the tests in `sampling.rs` for examples.

## What to learn from the Rune work

- [Rune README](https://github.com/anomalyco/rune/tree/fdd556d06cf154b9c5667f1b04d272b6dcada424) and [app guide](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune/README.md): start from `examples/hello`, not a framework template of our own. Rune is pre-release. Pin a verified `dev` Git revision and commit `Cargo.lock`; use the same source and revision for any Rune companions. Reviewed `fdd556d0`, not yet build-tested here. Use `examples/background` for worker-to-UI updates, not its tray or overlays. Use Rune’s `virtual_rows` for a long table rather than building a pagination or virtualization engine.
- [OpenCode Rune architecture](https://github.com/anomalyco/opencode-rune/blob/015fd91/ARCHITECTURE.md): make the common edit easy to locate and keep unrelated features independent. Their plugins, feature crates, host traits, kernel and separate clients solve problems we do not have. Our equivalent is a three-file map and direct calls. Do not copy their [no-tests policy](https://github.com/anomalyco/opencode-rune/blob/015fd91/AGENTS.md); combine a small logic check with an actual rendered run.
- [OpenCode PR #70567](https://github.com/anomalyco/opencode/pull/70567) is the integration of that rewrite, not a second independent implementation. It replaced Electron and the legacy SolidJS client, preserved contributor history and notices, changed build/CI and asset delivery, and paused desktop releases. Lesson: a running window is not a shipped replacement. Check installation, permissions, upgrade behavior, licenses and rollback separately. Do not inherit their WebGPU browser target, server pairing, Wasm pipeline or release machinery. The PR reports verification, not a performance guarantee for this monitor.
- **Measure rather than assume.** A native GPU UI is not automatically cheaper for an idle monitor. On the same machine and workload compare release builds at the same cadence: launch to usable table, idle CPU and resident memory, scrolling responsiveness and artifact size. Record OS, hardware, process count and warm-up. Check a paused window for unnecessary redraws. No numbers claimed yet.

## Scope boundary

The inventory above explains what we chose not to port. It is not a backlog. Keep the existing NeoHtop installation, data and reference tree untouched. If code is reused, preserve its MIT notice (`neohtop/LICENSE` in the local reference tree); check third-party assets independently.
