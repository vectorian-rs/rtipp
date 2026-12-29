# rtipp — 0.1.0 specification

**Goal:** open a window, identify what is consuming CPU or memory, find a process and follow it across refreshes. The monitor is read-only. It runs locally without elevated privileges, network access or persistent state.

**0.1.0 acceptance:** in one native window, find a busy process by name or PID, sort by memory, and follow the same selection across three live updates. Pause, search and sort frozen readings, resume without a stale update, then quit. This must work by keyboard as well as pointer.

## Platform

- M-series Macs only. One native Rust executable targeting `aarch64-apple-darwin`. No Intel slice, Rosetta, webview or alternate graphics backend. Proposed deployment floor: macOS 15.0. Validate before claiming compatibility; a run on 15.7.7 alone does not establish 15.0 support.
- Rune with defaults disabled, native Metal and precompiled shaders. Keep development tools out of the shipped build. Metal rendering and GPU monitoring are separate: renderer activity is not a measure of system GPU utilization.

## Window

One resizable window, high-contrast palettes, compact rows and aligned numeric columns. Example with invented values:

```text
rtipp  [CPU] Memory Storage   — FPS   Live [3s ↻]  [Midnight | Wheat | Graphite | Paper | System]  [Pause]
CPU 23%    Memory 29%    Storage 70%    GPU 14%    System & Network
[ Search name or PID     ⌘F ]  [List | Tree]    2 processes   Updated 14:02:06 UTC
Name                 PID   Status        CPU ↓   CPU time   Threads   Memory   Runtime
example-worker       314   Running       152%    00:01:23.00     12   218 MiB  00:04:13
example-editor        42   Sleeping        2%    00:00:12.00      4    86 MiB  01:12:07
example-editor        42   Sleeping         2%     86 MiB   01:12:07
```

- Show muted presentation FPS in a fixed-width slot beside status when space permits. Measure app presentation cadence during table scrolling. Use five or more presented horizontal or vertical offset changes to establish the window, counting all actual presentations between its endpoints, never discarded frames; mark the last reading as Last after one second at rest and show — only before the first measurement. Do not start a redraw loop or tie this to sampler pause.
- Choose Midnight (default), Wheat, Graphite or Paper beside Pause. System follows macOS, using Midnight or Wheat. Cycle with ⌘T or the compact Theme button in narrow windows. The choice lasts for the session.
- Share semantic colors within the dark and light theme pairs. Keep selection distinct from utilization (pastel yellow selection in Paper). Overview meters change bands at 50% and 90%; these indicate utilization, not faults or memory pressure.
- Select CPU, Memory or Storage from the title bar or a matching visible card. Both highlight the same metric, initially CPU. Cycle only these three views in compact windows. Switching views resets sorting to the destination default and scrolls to the top. Preserve search, matching selection, pins, optional columns and pause state. Refreshing or reselecting the active view keeps the user’s sort.
  - CPU: CPU % descending, cumulative user + system CPU time, threads, RSS and elapsed runtime.
  - Memory: RSS descending, share of physical RAM, CPU % and runtime. RSS is not footprint.
  - Storage: read/s descending, write/s and cumulative bytes read and written. Show task-attributed disk I/O, not logical file operations or whole-device throughput. Keep startup volume capacity separate.
- GPU and System & Network are informational, not process selectors. Pair each summary heading with a small outline icon. Place GPU after Storage, or after Memory when Storage is hidden. Show system utilization, model, cores and shared memory where available; never add shared memory to RAM usage. Show aggregate receive/send rates for eligible interfaces, uptime and 1/5/15-minute load averages together. Align load values with uptime when they fit. Neither GPU nor network activity is attributed to processes.
- Use matching horizontal usage meters for CPU and GPU, and for Memory and Storage in the detailed summary. Show dot histories for individual CPU cores and aggregate receive/send when space permits. Mirror receive above and send below a gap without a divider, with a shared peak scale and matching colored labels. Use 121 fixed sample slots per buffer. Advance one slot per capture regardless of elapsed time and overwrite the oldest when full. Freeze on pause and leave one blank slot after a pause or failed run. Draw a separate dot for each available reading, without connecting lines. Missing values break only the affected series; measured zero is valid. No continuous animation or per-process history.
- The rtipp title links to the repository in the default browser only on explicit activation. Keep native window controls clear of the draggable title and pause button. Show per-core CPU, RAM and startup volume space in detailed layouts. Default per-core graphs to History, with a Meters switch independent of table navigation and List/Tree. Color only the core labels by type (blue P, green E). Fall back to neutral logical IDs when topology cannot be verified. Condense summaries before sacrificing the process table. Read local counters only; no network requests.
- Summary and table share one capture. Search and sort affect only the table. Show system CPU as a percentage of the whole machine, memory as used/total. For processes, 100% CPU means one logical core; do not cap at 100%. Show resident memory in binary units and elapsed runtime without wrapping at 24 hours. Explain CPU units in accessible labels or help text.
- Show a loading state until the first capture. Display available rows immediately; show `—` for unavailable data, including CPU before a valid interval for each process. Real zero stays zero. Never present an unreadable value as measured.
- ⌘F focuses search. Trim the query. Match a case-insensitive literal name substring **or** an exact numeric PID, never a partial PID. No regex. Escape clears search and returns focus to the table. Empty search restores all rows. Show “No matches” only for a successful filtered result with no matches.
- Default sort: CPU descending. Activate a header to sort that column, again to reverse. First sort text ascending and numbers descending. Compare raw values, not display strings. Missing values always last, ties by PID ascending. Preserve query and sort on refresh.
- Start at the top, including when CPU readings first become available. Once the user scrolls down, preserve the reading position. Use subtle vertical dividers only between column headers and underline the active sort header. Offer independently sortable Parent PID and Full path columns, both off by default. Allow horizontal scrolling at narrow widths.
- On CPU only, offer List (default) and Tree beside Search. Use neutral disclosure chevrons, semibold parents and regular leaves. Expand and collapse by keyboard or pointer. Sort siblings by the active column. Search shows flat matches; clearing restores the hierarchy. Preserve expansion by process identity, never PID alone. Pinned processes appear once as independent roots. Missing, invalid or cyclic parents must not hide rows. Show individual process values, not family totals.
- Select with a click or arrow keys. Track the pair (PID, start time), not row index. Clear selection if the row exits, is filtered out or changes identity. If start time is unavailable, do not carry selection across captures. Do not steal focus or reset scroll on refresh.
- Group actions beside the selected process name (below on compact layouts) and label the executable path Full path. Keep the name and path wrapping and selectable. Show PID, parent PID, effective user ID, status, CPU, RSS and runtime below the table. Expose executable paths only for the selection unless Full path is enabled. Read paths only on the worker, verify start times after lookup and mark inaccessible paths unavailable. Escape with an empty query closes details from the table.
- Pin selected processes to the top for this session by (PID, start time). Keep the active sort within each group. Filtering hides nonmatches without unpinning; exit or a changed identity removes the pin. Offer a shortcut to open Activity Monitor, without sending it any process data or controlling processes.
- Tab reaches all controls. Support keyboard activation, visible focus, and accessible names, roles, sort direction and selection. Check Retina scaling, narrow windows and long names. Never rely on color alone.

## Sampling and lifecycle

- Capture at launch and every 3, 5 or 10 seconds (default 3) on a monotonic clock. Publish after each capture. Changing the interval in the title bar reschedules collection without clearing history, moving existing dots or resuming a paused session. Reuse one sampler, request only needed fields, skip missed ticks and never overlap reads. Keep only the latest process snapshot. Preserve intermediate system readings in bounded history when the UI skips a snapshot.
- During capture, the worker may also read an executable path transiently when a nonempty name reaches its source buffer’s byte limit and the process start time is known. After verifying identity, use only a strictly longer basename that matches the original byte prefix; otherwise keep the reported name. Cache name results, not paths, by PID, start time and observed prefix. Resolve names before publishing the capture so display, search, sorting and accessible labels agree.
- Disk rates require consecutive readable counters for the same verified process identity. Use actual monotonic elapsed time for disk and network rates. A first observation, counter reset, invalid interval or lost baseline yields “—”, not zero.
- Pause stops periodic sampling and freezes the last capture; explicit selection or enabling Full path may still resolve verified executable paths; search and sort still work. Reject an in-flight result from before pause even if resume happened before delivery. Resume immediately with a fresh baseline; do not average CPU over the pause.
- On a reported capture failure, retain the last successful data and timestamp, mark it stale and retry on the next tick. Without prior data, show an error instead of an empty table. Clear the warning on recovery. One inaccessible process must not break the rest.
- Close or ⌘Q quits and stops the worker. No tray or background mode. Do not collect command lines or environment variables. No analytics, settings migration, process actions or live data in logs, test assets or shared screenshots.

## Architecture

One binary, one window, one owner of each kind of state. These are file responsibilities, **not layers**.

```text
src/main.rs           Rune startup, UI state, worker lifetime and sample delivery
src/fps.rs            presented frame intervals and last measured rate
src/history.rs        timestamped system points, expiry and capacity limits
src/sample.rs         native readings, timing and warm-up
src/sample/gpu.rs     system GPU readings
src/sample/registry.rs shared IOKit and CoreFoundation property access
src/sample/topology.rs startup CPU type and cluster mapping
src/view.rs           window composition, input, ordering and shared styles
src/view/controls.rs  metric selector, title bar, search and toolbar
src/view/overview.rs  system panels, per-core meters and network rates
src/view/table.rs     headers, virtual rows and selected-process details
src/view/theme.rs     palettes, appearance selection and contrast checks
src/view/tree.rs      parent validation, expansion and visible tree order
```

```text
worker tick  → Sampler::capture → Latest::publish → wake UI
UI delivery  → State::poll → accept current generation, drain points and apply latest reading
input        → change UI state directly; recompute visible order if needed
Rune view    → summary + visible rows from memory
```

Keep the normal path readable in one or two app calls after the callback. A file boundary does not require an interface. The worker owns `System`; the UI owns the latest readings, query, sort and selection. Use a single standard-library worker with an interruptible wait for pause/resume/quit. Verify Rune’s delivery and shutdown semantics before choosing any extra synchronization. No system calls in render, no per-frame sampling or full-table cloning. Compute order when inputs change, not on a scroll. Keep checks beside the logic they cover.

Use Rune and `std` for the UI; add `sysinfo` only for live sampling. No workspace, webview, IPC, JSON round-trip, async runtime, event bus, service/repository split, generic provider, global store or custom widget kit. Extract a helper only if it removes real repetition or makes a rule easier to see. If reusing NeoHtop code, retain its MIT notice (`neohtop/LICENSE` in the local reference tree) and check third-party assets separately.

## Acceptance boundary

The reference [feature inventory](initial.md#what-the-reference-actually-does) lists intentional omissions, including termination, port search and custom themes. Only the bounded system trends above are in scope. No installer or auto-updater in this scope. The native Metal path, usable keyboard navigation, correct readings and no continuous redraw when unchanged are requirements. Size and timing numbers in [PLAN.md](PLAN.md#measurement-protocol) are evaluation targets, not measured results.
