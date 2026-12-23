# Simplify rtipp

Refactor the Rust code to make it easier to understand on first read and safer to maintain. Preserve behavior. If a change is merely different, leave the original alone. Prefer deletion over abstraction, explicitness over cleverness, and local simplicity over architectural purity.

## Review before editing

1. Read the project guide, specification, and current assignments. Work on the assigned PR branch and stay within the assigned files.
2. Establish a passing baseline with `cargo test --locked`. Report any existing failures before proceeding.
3. Read each candidate alongside its callers and tests. Search for repeated patterns and check affected fixtures, configuration, exports, and documentation.
4. For each candidate, identify what makes the code hard to follow, the proposed simplification, its benefit, and its regression risk. Prioritize clear wins. Skip marginal style changes.
5. Add characterization tests before changing complex behavior that existing tests do not cover. Use invented process data.

## Simplify control flow

- Use guard clauses, `let ... else`, `if let`, and `?` to make the main path easy to follow. Preserve error handling and cleanup on every exit.
- Aim for at most three levels of control-flow nesting. Treat this as a signal to review, not a hard limit. Declarative Rune layout is not control flow.
- Name complex conditions when the name explains the decision. Prefer exhaustive `match` expressions for enums and lookup tables for simple data mappings.
- Choose explicit loops or iterator methods according to which reads more clearly. Do not trade nested loops for a dense chain of adapters.

## Keep related logic together

- Remove redundant code first. Extract a function when it gives a meaningful name to a distinct operation, isolates a deeply nested callback, or removes repeated logic.
- Treat comments describing *what* a block does as possible function names. Keep comments explaining *why*, especially safety invariants, macOS layouts, and measurement semantics.
- Give each function one clear responsibility. Avoid pass-through wrappers and helpers that make readers jump between files to understand a simple operation.
- Parameterize genuinely repeated behavior. Keep similar code separate when sharing it would couple unrelated modules or hide important differences.
- Do not introduce dependencies, speculative abstractions, or new layers. Use traits, generics, macros, or wrapper types only when they materially simplify existing code.

## Use clear, idiomatic Rust

- Replace ambiguous single-letter names and abbreviations with domain terms. Keep conventional names such as `i`, `cx`, `tx`, PID, and RSS where the meaning is clear.
- Name functions for what they return or do. Name booleans and predicates as questions (`is_paused`, `has_selection`, `can_pin`, `should_refresh`). Keep action names for functions that perform work and return a boolean.
- Prefer standard library operations and clear `Option` or `Result` handling over custom equivalents. Borrow values where practical and accept slices instead of `&Vec<T>` when only a slice is needed.
- Avoid unnecessary clones, conversions, allocations, and intermediate collections. Do not complicate ownership or lifetimes for an unmeasured optimization.

## Preserve rtipp's guarantees

- Keep monitoring local and read-only. Never collect command lines or environment variables, log live process data, or bypass macOS access restrictions.
- Preserve process identity across refreshes, PID reuse protection, selection, pinning, and executable-path verification. Keep unavailable readings distinct from zero.
- Preserve the three-second refresh interval, pause/resume behavior, latest-result delivery, and rejection of stale replies. Keep sampling off the UI thread and out of rendering.
- Preserve sorting, filtering, scroll anchoring, keyboard navigation, accessibility, and layout at supported font sizes.
- Keep `unsafe` invariants, ABI assertions, safety documentation, and hardware-specific measurement logic intact. Document unavoidable domain complexity rather than hiding it.
- Do not add work to rendering or sampling hot paths. Check for extra allocations, locks, and system calls.

## Verify and commit

1. Make one kind of simplification per commit. Keep unrelated fixes and formatting out of the diff. Report bugs separately rather than silently changing behavior.
2. Run the full suite with `cargo test --locked` after each simplification and before committing. Compare behavior with the baseline, including failure paths. Revert your change if it does not improve readability or preserve behavior.
3. For UI changes, inspect Rune previews with invented rows and verify affected native interactions on hardware. Do not infer native behavior, speed, or power use from headless output.
4. Before publishing, run `mise run check` and `git diff --check`. Review the complete PR diff for unintended changes.
5. Summarize what became easier to follow, code-size changes, test coverage added, checks run, and any skipped checks or remaining risks. Do not claim performance improvements without measurements.
