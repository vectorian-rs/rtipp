# Build and run rtipp

This is a live prototype. It targets macOS 15.0 and has been tested on 15.7.7. Compatibility with 15.0 is unverified.

On an M-series Mac, install Apple’s Command Line Tools, native arm64 Rust with `rustfmt` and `clippy`, and [mise](https://mise.jdx.dev/). From the repository root, run:

```sh
mise run app
```

If prompted, review [mise.toml](../mise.toml) and run `mise trust` before retrying. The task checks formatting, runs tests and Clippy, builds the release, then signs, verifies and opens `target/rtipp.app`. Use `mise run check` to do everything except launch the app.

See the [specification](SPEC.md) for intended behavior and the [project plan](PLAN.md) for release checks and measurements.
