# Simplicity rubric

Use this with `simplify.md` to compare a change with its base. Review one complete behavior, including helpers and callbacks, not just the function that got shorter. Do not turn a score into a finding in `code-review.md`.

## First, preserve behavior

A refactor must preserve outputs, error and unavailable states, privacy, accessibility, and relevant timing and ownership guarantees. Run the tests and compare the affected behavior. Record missing checks as unknown, not passes. A better score cannot excuse a regression.

## Find candidates, not failures

Before merging, run the comparison after the final commit and paste its Markdown into the PR description. Refresh the table if the PR changes. Compare the recorded SHAs to the current PR. A successful run means measurements and tests ran, not that the change is simpler.

To reproduce locally on an Apple Silicon Mac with Rust, Clippy, Bun and Git, commit your changes first. From the repository root:

```sh
git fetch origin main
mise run complexity
# Or specify a different base branch or SHA:
bun scripts/complexity.ts origin/main
```

The [report script](../scripts/complexity.ts) compares the merge base with committed HEAD, not working-tree edits. It extracts Git snapshots in a temporary directory, shares compiled dependencies, and cleans rtipp between builds. Only run it locally on trusted code: both snapshots build and execute tests.

- Run `cargo clippy --locked --bin rtipp --no-deps --message-format=json` with `cognitive_complexity` and `too_many_lines` warnings, both thresholds temporarily set to 1. This is diagnostic collection, not the normal warnings-as-errors check. Use the same Clippy version for both revisions.
- Count production diagnostics, including closures. Show individual changes only for names unique among diagnostics on each side. Renames, missing scores and ambiguous names require manual inspection. Missing does not mean zero.
- Count physical lines in tracked `src/**/*.rs` files including tests, comments and blanks. Clippy function lengths use its own rules. Count passing tests from `cargo test --locked` on each revision.
- Percent change is (after − before) / before, rounded to one decimal below 10% magnitude and whole percentages otherwise. Tests and changes from zero use absolute differences. Use the report alongside `mise run check`, not instead of it.

Start with changed functions scoring **10+** on Clippy's cognitive complexity estimate, **80+** Clippy-counted lines, or more than **three nested control decisions** on inspection. These are local review prompts, not universal limits or CI gates. Rune layout indentation is not decision depth. Check how often the code changes and whether there is an actual maintenance problem before proposing work.

## Compare before and after

For each dimension, mark **0** for a concrete obstacle, **1** for mixed evidence, **2** for clear evidence of the desired property, or **?** if not assessed. Cite a function, condition or call path. Do not sum the scores.

| Dimension | 0 — obstacle | 2 — desired property |
|---|---|---|
| Purpose | Unrelated concerns interrupt the main path | The entry point reads as a short sequence of domain operations |
| Control flow | Nested decisions hide normal or failure paths | Branches, exits and exceptional states are easy to trace |
| Local reasoning | Understanding one rule requires chasing wrappers or hidden state | The rule and its inputs are visible together; helpers have clear boundaries |
| Ownership | Multiple sites can update the same state without a clear contract | The writer, lifetime and stale-data checks are evident |
| Change cost | One policy change requires editing several copies | One authoritative rule covers the cases that must stay in sync |

Report the behavior, before/after evidence, cost of any new indirection, checks run, and the decision: **keep**, **revise**, or **leave alone**. If only a number improved, leave the code alone.
