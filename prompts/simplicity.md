# Simplicity rubric

Use this with `simplify.md` to compare a change with its base. Review one complete behavior, including helpers and callbacks, not just the function that got shorter. Do not turn a score into a finding in `code-review.md`.

## First, preserve behavior

A refactor must preserve outputs, error and unavailable states, privacy, accessibility, and relevant timing and ownership guarantees. Run the tests and compare the affected behavior. Record missing checks as unknown, not passes. A better score cannot excuse a regression.

## Find candidates, not failures

Use the same toolchain, target, features and production scope on both revisions. Clippy can measure Rust functions without a new parser. For an exploratory run, use a temporary `clippy.toml` outside the repository containing:

```toml
cognitive-complexity-threshold = 9
too-many-lines-threshold = 79
```

```sh
CLIPPY_CONF_DIR=/path/to/temporary/directory cargo clippy --locked --bin rtipp --no-deps --message-format=json -- -W clippy::cognitive_complexity -W clippy::too_many_lines
```

Use separate Cargo target directories for different worktrees, or verify each revision was actually checked. Lower both thresholds to 1 for a more detailed comparison. Missing diagnostics do not imply zero complexity. Inspect closures separately.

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
