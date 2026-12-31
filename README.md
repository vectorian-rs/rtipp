# rtipp

A read-only process monitor for Apple silicon Macs, written in Rust with [Rune](https://github.com/anomalyco/rune) and Metal. Find a process by name or PID, pin it, and follow it as the table reorders. Pause the readings and you can still search, sort and scroll.

The design question was simple: **why should scrolling wait for a process sample, or a scroll gesture trigger another sample?** One worker collects readings every 3, 5 or 10 seconds. The window draws from memory at its own pace. There’s no browser engine, background service or continuous animation loop.

[0.1.1 source release](https://github.com/vectorian-rs/rtipp/releases/tag/v0.1.1) · [Documentation](docs/README.md) · [Changelog](CHANGELOG.md) · [Measurements and limitations](docs/BASELINE-0.1.0.md)

## Run it

Tested on an M1 Max running macOS 15.7.7. The deployment target is 15.0, but that version is unverified. There’s no Intel build or prebuilt download.

Install Apple’s Command Line Tools, native arm64 Rust with `rustfmt` and `clippy`, and [mise](https://mise.jdx.dev/). To build the published version:

```sh
git clone --branch v0.1.1 --depth 1 https://github.com/vectorian-rs/rtipp.git
cd rtipp
mise run app
```

If mise asks for trust, review [mise.toml](mise.toml) first. The task runs the checks, builds and locally signs `target/rtipp.app`, then opens it. [Build details and dependency notices](docs/BUILD.md). rtipp is licensed under the [MIT License](LICENSE).

## What can it see?

- **CPU, Memory and Storage** are process tables. CPU also has a tree view. A process at 100% CPU uses one logical core; the summary treats the whole machine as 100%.
- **Memory** is resident set size (RSS), not physical footprint. Processes can share pages, so adding the rows won’t give total RAM use. Storage reports disk I/O attributed to each task, not whole-device throughput.
- **GPU and network** readings are system-wide. Per-core CPU and network charts keep 121 samples, not a history of every process. A dash means unavailable, including rates that need a second reading.

The monitor runs without elevated privileges. It doesn’t collect command lines or environment variables, send telemetry, save process history to disk or control other processes. It can read executable paths for details, the optional **Full path** column and recovery of truncated names. Clicking the title opens the repository in your browser.

## Try it

Press **⌘F** and enter a name fragment or an exact PID. Click a matching row, choose **Pin to top**, then press **Esc** to clear the search. Sort by memory and watch the next refresh. Selection and pins follow the PID **and start time**, so a reused PID won’t inherit a pin.

Choose **Pause** to inspect a snapshot or click **3s ↻** to change the interval. Use **⌘T** to cycle themes, **⌘+ / ⌘−** to zoom, **⌘0** to reset and **⌘Q** to quit. [Controls and display conventions](docs/SPEC.md#window).

## What does the monitor cost?

Version 0.1.1 updates licensing and documentation only. These measurements are from 0.1.0.

Three launches on AC power, default CPU list, 3-second sampling. Each run had a 31.5-second warmup and a 60-second measurement. The window was **not frontmost at any endpoint**. These are medians of run means, not controlled foreground or battery measurements.

| 0.1.0 | Observation |
|---|---:|
| Idle CPU, as a percentage of one core | 0.3558% |
| RSS | 89.26 MB |
| Physical footprint | 41.51 MB |
| Stripped executable | 13,039,072 bytes |

A separate six-second scripted scroll under Time Profiler averaged **108.7 FPS** on a 120 Hz display. The longest interval was **41.667 ms**. Two late frames involved expensive redraws after a refresh; a third took just 0.529 ms to redraw. That distinction matters more than the average when deciding what to optimize. These are diagnostic results, not a promise about trackpad performance.

[Raw numbers and open checks](docs/BASELINE-0.1.0.md) · [How to reproduce the measurements](docs/PLAN.md#measurement-protocol) · [How to investigate a late frame](docs/PERFORMANCE.md)

## Read the code

1. [Collect](src/sample.rs): `sysinfo` supplies system CPU and memory readings. Direct macOS calls read individual processes without fetching their arguments.
2. [Deliver](src/main.rs): the worker publishes the latest table rather than queuing old snapshots. [Bounded history](src/history.rs) preserves intermediate system readings if the UI skips a table.
3. [Draw](src/view/table.rs): Rune builds the visible rows and a small margin. The [FPS counter](src/fps.rs) matches each presented frame to its scroll offset. Movement defines the measurement window; all presentations within it count. Discarded frames don’t.

For a code walkthrough, [follow a keystroke through Rune](docs/RUNE.md#learn-rune-by-following-a-keystroke). For the engineering trade-offs, see [experiments we rejected](docs/EXPERIMENTS.md), [rendering and GPU timing](docs/RENDERING.md), [memory measurements](docs/memory/README.md) and [how we compare code complexity](prompts/simplicity.md).
