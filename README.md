# rtipp

[0.1.0 source release: measured baseline, known limits and 0.2.0 optimization plan](docs/BASELINE-0.1.0.md) · [Build and run](docs/BUILD.md)

rtipp is a read-only process monitor for M-series Macs. Use it to find what's keeping the CPU busy, see which processes occupy the most RAM, and follow a process as its usage changes.

Learning Rust GUI programming? [Follow a keystroke through Rune](#learn-rune-by-following-a-keystroke) to see how a text field updates a table.

## Find and follow a process

Open `rtipp.app`. If you're starting from source, follow the [build instructions](docs/BUILD.md).

Choose **CPU**, **Memory** or **Storage** next to the title or click the matching card to change the process table. In narrow windows, use **↻** to cycle views. On CPU, choose **List** (default) or **Tree** beside Search.

**GPU** and **System & Network** are read-only summaries. Network rates and GPU utilization are system-wide, not per-process.

The CPU and GPU bars show current utilization. Each dot in the per-core CPU and Network charts represents one reading, equally spaced by sample rather than elapsed time. In detailed layouts, the CPU card defaults to **History** per core. Choose **Meters** to see current usage instead. Blue **P** labels identify performance cores and green **E** labels identify efficiency cores. Hover for the logical CPU number, cluster and usage. Neutral **C** labels mean the mapping was unavailable.

Network dots share a scale: blue ↓ Receive above, purple ↑ Send below, separated by a small gap. Pause freezes the charts along with the table.

Click **rtipp** in the title bar to open the [GitHub repository](https://github.com/vectorian-rs/rtipp) in your browser.

1. **Find a busy process.** The table starts sorted by CPU. Click the **Memory** column heading to see the largest processes first, or click the same heading again to reverse the order.
2. **Narrow the list.** Press **⌘F** and type part of a name or an exact process ID (PID). Search filters the table, but the summary still describes the whole Mac.
3. **Follow a process.** Select a row to see its executable path, parent PID and other details. Choose **Pin to top**, then clear the search. The process stays above unpinned rows even as the table reorders. Pins last for the session.
4. **Inspect a moment in time.** Choose **Pause** to freeze the readings. You can still search and sort. Choose **Resume** to start taking fresh samples.

Use **↑/↓** in the table to change selection. **Esc** clears search and returns to the table; press it again to close details. **⌘+** and **⌘−** change text size, **⌘0** resets it, and **⌘Q** quits.

On wider windows, **FPS** beside the status shows how often the app presents frames while the table scrolls. Five visible horizontal or vertical scroll changes establish a measurement. All presentations between the first and last changes count, even when the table stays at the same position for a frame. The rolling window is 200 ms, updated at most every 100 ms. Sustained slow rendering gets a longer confirmation window. **— FPS** means no measurement yet. After a second at rest, **Last 60** means the last measured rate was 60 FPS. Hover and refreshes alone cannot start or extend a measurement. This is not the display refresh rate or the sampling rate.

Click **3s ↻** in the title bar to cycle through **3, 5, and 10 seconds** between samples. Each new reading advances the chart one slot. Changing the interval leaves existing dots in place. At a steady interval, 121 readings span **6, 10, or 20 minutes** respectively. You can change the interval while paused without resuming. It resets to 3 seconds on launch.

Choose **Midnight** (default), **Wheat**, **Graphite** or **Paper** beside Pause. **System** follows macOS, switching between Midnight and Wheat. Press **⌘T** to cycle, or click the **Theme** button in narrow windows. The choice lasts until you quit.

Selection uses a theme-specific highlight (pastel yellow in Paper). Overview meters use the same three bands across themes: normal below 50%, warning from 50% and critical from 90%. These colors indicate utilization, not hardware faults or memory pressure.

## Read the numbers

- **CPU:** In a process row, 100% means one logical core. A process using two cores fully can show 200%. The summary measures the whole Mac, where 100% means all cores are busy.
- **Memory:** The summary bar shows used RAM as a share of total physical memory. Each row shows resident memory (RSS), the process's pages currently in RAM. Shared pages can appear in more than one process, so adding the rows won't give you total system usage.
- **`—` means unavailable**, not zero. CPU usage is calculated from the change in CPU time between two samples, so a new process needs a second reading.

## How rtipp works

**Sampling and drawing run independently.** The worker collects every three seconds by default and publishes the latest table, but scrolling doesn't wait for the next update. Scrolling also doesn't trigger more process reads.

1. **Collect.** A Rust worker thread runs the [sampler](src/sample.rs). [sysinfo](https://docs.rs/sysinfo/0.35.2/sysinfo/) supplies system CPU and RAM readings. For individual processes, rtipp calls macOS APIs directly using [libc](https://docs.rs/libc/) and native bindings. This lets it read process statistics without collecting command-line arguments or environment variables.
2. **Update.** The worker leaves the latest snapshot for the [UI](src/main.rs) rather than queuing every refresh. The table filters and sorts row indices. Selection and pins use PID plus start time, so a new process that reuses a PID doesn't inherit the old process's pin. The [history](src/history.rs) keeps up to 121 system readings in memory, not past process tables.
3. **Render.** [Rune](https://github.com/anomalyco/rune) builds the window and handles text, layout and input. The [table](src/view/table.rs) uses Rune's `virtual_rows`: it builds rows for the visible part of the list instead of laying out every process on each scroll. Rune draws the interface through **Metal**, Apple's GPU graphics API. The GPU renders the window; it doesn't sample processes.

See [the native and browser graphics landscape](docs/landscape.md) for how Metal, WebGPU and WGSL fit together. For the current app, see [how rtipp uses Rune](docs/RUNE.md), [stack profiles and flame graphs](docs/RENDERING.md#native-stack-profiles), [the memory investigation](docs/memory/README.md) and [enabled features](Cargo.toml).

## Learn Rune by following a keystroke

Run `mise run app`, choose **Pause**, and type `rtipp` into search. The table changes even though the sampler is stopped. Here's how to build that interaction.

### 1. Give the window some state

Start at the bottom of [src/main.rs](src/main.rs). This line tells Rune how to create the app's data and how to turn that data into a window:

```rust
AppSpec::new("rtipp", (1160.0, 740.0), State::new, view::window)
```

Notice that `State::new` and `view::window` have no parentheses. We're passing functions for Rune to call, not calling them ourselves. `State` holds the latest readings, the search text and the order of the matching rows.

### 2. Connect an input to that state

In `search_field` in [src/view/controls.rs](src/view/controls.rs), `row()` arranges children side by side and `col()` stacks them vertically. The search row contains a text input and a label. Look for these two lines on the input:

```rust
.on_edit(|state: &mut State| &mut state.query)
.on_input_change(filter)
```

The first line tells Rune where to edit the text. The `|state: &mut State|` syntax introduces a closure, a small anonymous function. Here it borrows the state mutably (`&mut State`) and hands Rune just the editable `query` field. The second line calls `filter` in [src/view.rs](src/view.rs) when the text changes:

```rust
fn filter(s: &mut State, tx: &mut Tx) {
    s.reorder();
    tx.scroll_to_instant(TABLE, 0.0, 0.0);
}
```

The two lines have different jobs. `s.reorder()` changes the app's data. `tx.scroll_to_instant(...)` asks Rune to move the viewport so the first match is visible.

### 3. Draw the result

Imagine the snapshot contains `[editor, rtipp, worker]`. Searching for `rtipp` leaves `s.order` equal to `[1]`. The first visible row is now the second process in the snapshot. No process record moved.

In [src/view/table.rs](src/view/table.rs), `virtual_rows` takes the row count, row height, a function that identifies each row, and `process`, the function that builds one row. `process` takes `&State`, not `&mut State`: it only needs to read the result. That's a useful pattern for your own GUI: **handle input by changing state, then describe what the screen should look like from that state.**

### Try a small change

In `search_field`, find `format!("{} found", state.order.len())` and replace it with:

```rust
format!("{} matches for {}", state.order.len(), state.query.text.trim())
```

Quit the app, run `mise run app` again, and type a short query. Watch the label change with each edit. Clear the query and the `⌘F` hint returns. You changed the view without adding an event handler or touching the sampler.

## Measuring code simplicity

The [simplicity guide](prompts/simplicity.md) explains how we use Clippy and Bun to compare a pull request with its starting point and how to interpret the results. See [PR #2](https://github.com/vectorian-rs/rtipp/pull/2#issue-embedded-title) for a before-and-after example.
