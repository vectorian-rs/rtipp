# Build and run rtipp

Version 0.1.1 is a source release for Apple silicon. It was tested on macOS 15.7.7. The deployment target is 15.0; compatibility with that version is unverified.

On an M-series Mac, install Apple’s Command Line Tools, native arm64 Rust with `rustfmt` and `clippy`, and [mise](https://mise.jdx.dev/). From the repository root, run:

```sh
mise run app
```

If prompted, review [mise.toml](../mise.toml) and run `mise trust` before retrying. The task checks formatting, runs tests and Clippy, builds the release, then signs locally, verifies and opens `target/rtipp.app`. Use `mise run check` to do everything except launch the app.

The local signature is not Apple notarization. For the optional [headless rendering suite](RENDERING.md#headless-integration-check), install [Bun](https://bun.sh/) and run `mise run agent:all`. It uses invented processes, does not open a window and runs CPU workloads sequentially.

See the [specification](SPEC.md) for intended behavior, the [release baseline](BASELINE-0.1.0.md) for measured results and the [measurement protocol](PLAN.md#measurement-protocol) for repeat runs.

## Source-release notices

rtipp is distributed under the [MIT License](../LICENSE). The source tree references dependencies through Cargo; it does not vendor them or include a built app. The locked arm64 normal/build graph contains 43 distinct dependencies. All offer MIT terms, with two also requiring additional notices. See Rune’s pinned [MIT license](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/LICENSE) and [third-party notices](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/THIRD_PARTY_NOTICES.md):

- `rune-svg`: [BSD-3-Clause](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-svg/LICENSE-BSD-3-CLAUSE) in addition to MIT.
- `rune-text-fonts`: SIL OFL 1.1 in addition to MIT. See the [Inter](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-text-fonts/assets/Inter-LICENSE.txt) and [IBM Plex Mono](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-text-fonts/assets/IBMPlexMono-LICENSE.txt) notices.

NeoHtop was a [design reference](initial.md), not a bundled dependency. Before distributing binaries, verify the icon’s provenance and include applicable copyright and license texts for the shipped code and assets. These links are not a binary notice bundle.
