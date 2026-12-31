# Tooling

rtipp uses Rust and native Metal. [Cargo.toml](../../Cargo.toml) pins [Rune](../RUNE.md) to a Git revision and selects its features explicitly. Keep Rune’s default features disabled.

Run `mise tasks` from the repository root to discover available tasks. Check [mise.toml](../../mise.toml) for the commands they run.

Reuse existing [scripts](../../scripts/). Write new automation in TypeScript under `scripts/`, run it with Bun and expose repeatable tasks through mise. Do not add shell scripts.
