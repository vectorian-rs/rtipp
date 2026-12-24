# rtipp

A read-only process monitor for M-series Macs. Find out which processes are using CPU or memory, then pin one to follow it as the table refreshes every three seconds by default. The app runs locally and uses Rust, Rune and Metal.

## Build and run

This is a live prototype. It targets macOS 15.0 and has been tested on 15.7.7. Compatibility with 15.0 is unverified.

Install Apple’s Command Line Tools, native arm64 Rust with `rustfmt` and `clippy`, and [mise](https://mise.jdx.dev/). From the repository root, run:

```sh
mise run app
```

If prompted, review [mise.toml](mise.toml) and run `mise trust` before retrying. The task checks formatting, runs tests and Clippy, builds the release, then signs, verifies and opens `target/rtipp.app`. Use `mise run check` to do everything except launch the app.

Click **3s ↻** in the title bar to cycle through **3, 5, and 10 seconds**. You can change the interval while paused without resuming. It resets to 3 seconds on launch.

Choose **Midnight** (default), **Wheat**, **Graphite** or **Paper** beside Pause. **System** follows macOS, switching between Midnight and Wheat. Press **⌘T** to cycle, or click the **Theme** button in narrow windows. The choice lasts until you quit.

## Follow a process

1. Press **⌘F** and enter part of a process name or an exact PID.
2. Select a row to inspect its details. Choose **Pin to top**, then clear the search to see it alongside other processes. Pins last for the session.
3. Click **Memory** to sort by resident memory. Click again to reverse the order.
4. Choose **Pause** to search and sort a frozen snapshot, then **Resume** for fresh readings.

Process CPU uses one logical core as 100%, so a busy process can exceed 100%. The system summary measures CPU across the whole machine. A dash (`—`) means a reading is unavailable, not zero. CPU needs two samples before it can be shown.

See the [specification](SPEC.md) for intended behavior and the [project plan](PLAN.md) for measurements and outstanding checks.

## Measuring code simplicity

The [simplicity guide](prompts/simplicity.md) explains how we use Clippy and Bun to compare a pull request with its starting point and how to interpret the results. See [PR #2](https://github.com/vectorian-rs/rtipp/pull/2#issue-embedded-title) for a before-and-after example.
