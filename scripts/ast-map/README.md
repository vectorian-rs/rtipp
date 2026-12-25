# Rust syntax atlas

From the repository root with Bun and Rust nightly:

```sh
bun scripts/ast-map/map.ts --self-check
bun scripts/ast-map/map.ts                # snapshot of HEAD, or pass a revision
bun scripts/ast-map/map.ts --compare      # PR: merge base of origin/main and HEAD → HEAD
open target/ast-map/index.html
```

Use `--compare [base [head]]` with committed revisions, not working-tree edits. Fetch the base first. For an example with changes, run `bun scripts/ast-map/map.ts --compare 84c3d89 dfb64cf`. Both sides use the same Rust nightly. The script reads Git blobs, not a checkout or build of either revision.

Each run replaces two local outputs under `target/ast-map/`:

- `index.html` embeds the source. Pick a function or click a summary row. Before/After switches between available revisions. Changed values show before → after.
- `summary.json` contains compiler, full revision and head function metrics without bodies. Comparison adds the merge-base SHA and `changes` with available sides and signed deltas (after minus before). The terminal table shows deltas only in comparison mode.

Match unique file + scope + function names. Line movement alone is ignored. Moves across files or scopes and renames appear as removal plus addition; ambiguous identities stay unpaired. Missing is not zero. Unchanged means identical metrics, not necessarily identical code.

All tracked `.rs` files outside `neohtop/` are parsed before macro expansion or conditional compilation. Include function bodies, methods, nested functions and tests, not foreign declarations or macro-generated functions. Nodes count body statements and expressions. Depth starts at zero at the function. Structure hides repetitive receivers in method chains; controls count `if`, `match`, `for`, `while` and `loop`, not all branches or exits. Check: at `84c3d89` with nightly `0d885462f`, `filter` has 9 nodes, depths 3/1/0 (syntax/structure/control) and no closures. The extractor uses compiler spans and unstable nightly debug formatting; rerun the self-check after toolchain changes.

## Optimization agents

| Evidence | Get it | Keep and use it |
|---|---|---|
| Syntax | Atlas and `mise run complexity` | Compare JSON and Clippy reports for changed functions and helpers. Review outliers, don't sum scores. |
| Semantics | rust-analyzer references, types, HIR or MIR as needed | Record only relevant ownership, copy and caller findings in the PR. |
| Runtime | `scripts/bench.ts` and Instruments on a release build | Keep raw profiles local. Save anonymous aggregates with revision, hardware, interval and workload in `benchmarks.jsonl` or the PR. |
| History | `git log --numstat` and relevant fixes | Cite commits in the PR; frequent changes are a review signal, not proof of defects. |
| Contracts | `AGENTS.md`, `docs/SPEC.md`, `mise run check` and native checks | Record pass/fail and unverified behavior in the PR. Never log live process data. |

Start with a measured problem. Trace the relevant code, change one thing, repeat the same workload, and keep the change only if the gain is reproducible and contracts hold.
