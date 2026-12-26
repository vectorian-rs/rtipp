# rtipp — agent guide

Build a small, read-only process monitor for M-series Macs. Users should be able to spot CPU or memory hogs, find a process and follow it across refreshes without the monitor itself becoming a burden.

**Ponytail mode:** solve the whole task with as little clear code as possible. Be lazy about the solution, never about checking it.

## Tooling and assignments

- Start with [mise tasks](mise.toml): `mise run check` verifies and bundles the app, `mise run app` checks and launches it, and `mise run complexity` compares committed revisions. Reuse the [existing TypeScript tools](scripts/) for benchmarks and syntax analysis.
- If new automation is necessary, use TypeScript with Bun under `scripts/` and expose repeatable tasks through mise. Do not write shell scripts or paste command chains into assignments.
- Give agents the outcome, scope, acceptance criteria and handoff expectations. Let the agent choose the tools and implementation from this guide and the repository.

## Start here

- Read [SPEC.md](docs/SPEC.md) and [current assignments](docs/PLAN.md#assignments). One PM coordinates two workers. If you have no role or your assignment is blocked, ask the PM. Never claim the next unchecked item yourself.
- The PM works directly on `main`. Worker 1 and Worker 2 follow the branching instructions in their individual assignments. Verify your branch before committing.
- PM owns assignments, shared docs, verification and user review. Only the PM updates [PLAN.md](docs/PLAN.md). Workers touch only assigned files and stop at handoff. Report changes, commands and results, missing checks and blockers to the PM. No separate status files.
- Read the touched code. List affected callers, tests, fixtures, config and exports. Check what could break, leak or destroy user data. For a bug, grep every caller before editing and fix the shared cause once.
- `neohtop/` is read-only reference material, not part of our build. Do not copy its app structure, user data or assets. Preserve attribution for reused code.

## Make the smallest complete change

1. Omit unrequested work. For a vague request, deliver the smallest useful end-to-end behavior.
2. Reuse local code and conventions, then `std` or macOS APIs, then an installed dependency. Never add a dependency for a few lines.
3. Otherwise write the minimum clear code. Prefer deletion. Keep native values. A clear one-liner wins; a puzzle does not. When equally simple, choose the option that handles edge cases.
4. Finish every affected caller and check. Preserve validation and error handling when moving code. Never cut security, privacy, accessibility, data-loss prevention, hardware calibration or an explicit requirement.

## Keep it local

- M-series Macs only. One arm64 Rust binary. Rune defaults off, native Metal only. Justify each release feature and pin Rune. No portability layer.
- `src/main.rs`: lifecycle and state. `src/sample.rs`: readings. `src/view.rs`: table and input. These are destinations for edits, not layers. Start with direct calls; aim for one or two app calls after a callback. No pass-through wrappers, service traits, speculative config or code for later.
- Never sample in render, block the UI on collection or log live process data. Use invented rows for shared captures and tests.
- Comment only a non-obvious why, in one line. Document a known compromise as `shortcut: <limit>, <when to upgrade>`.

## Finish

- New nontrivial logic gets a small test or assert-based check beside it. Trivial changes need none. Run the relevant [checks](docs/PLAN.md#checks). Inspect UI changes in Rune and verify native behavior on hardware. Never infer speed or power use from headless output.
- Update the affected documentation, not every file. End your reply with one or two lines naming what you skipped or didn't check and any material risk.
