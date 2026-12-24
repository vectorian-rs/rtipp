# Rust syntax atlas

From the repository root with Bun and Rust nightly:

```sh
bun scripts/ast-map/map.ts 84c3d89  # omit the revision for committed HEAD
open target/ast-map/index.html
```

Each run replaces the offline chart (includes source) and `target/ast-map/summary.json` (counts, file locations, commit and compiler only). `cargo clean` removes both outputs, not the generator. Save both revisions’ JSON separately if comparing. Use the same compiler and script and compare by file and function, not line number.

The seven selected functions are not a crate total. Nodes count statements and expressions before macro expansion. Depth starts at zero at the function. Structure hides repetitive receivers in method chains; controls count `if`, `match`, `for`, `while` and `loop`, not all branches or exits. Check: at `84c3d89` with nightly `0d885462f`, `filter` has 9 nodes, depths 3/1/0 (syntax/structure/control) and no closures. The extractor assumes rustfmt-style function boundaries and nightly debug formatting; recheck after toolchain changes.

## Optimization agents

| Evidence | Get it | Keep and use it |
|---|---|---|
| Syntax | Atlas and `mise run complexity` | Compare JSON and Clippy reports for changed functions and helpers. Review outliers, don't sum scores. |
| Semantics | rust-analyzer references, types, HIR or MIR as needed | Record only relevant ownership, copy and caller findings in the PR. |
| Runtime | `scripts/bench.ts` and Instruments on a release build | Keep raw profiles local. Save anonymous aggregates with revision, hardware, interval and workload in `benchmarks.jsonl` or the PR. |
| History | `git log --numstat` and relevant fixes | Cite commits in the PR; frequent changes are a review signal, not proof of defects. |
| Contracts | `AGENTS.md`, `docs/SPEC.md`, `mise run check` and native checks | Record pass/fail and unverified behavior in the PR. Never log live process data. |

Start with a measured problem. Trace the relevant code, change one thing, repeat the same workload, and keep the change only if the gain is reproducible and contracts hold.
