# Tooling

rtipp uses Rust and native Metal. [Cargo.toml](../../Cargo.toml) pins [Rune](../RUNE.md) to a Git revision and selects its features explicitly. Keep Rune’s default features disabled.

Run `mise tasks` from the repository root to discover available tasks. Check [mise.toml](../../mise.toml) for the commands they run.

Reuse existing [scripts](../../scripts/). Write new automation in TypeScript under `scripts/`, run it with Bun and expose repeatable tasks through mise. Do not add shell scripts.

`mise run check` does not run TypeScript tests. After changing scripts, run `bun test scripts/<area>` for each affected test suite, for example `bun test scripts/profile scripts/scroll`. If no suite covers the change, add a focused test or run the affected task and verify its output.
