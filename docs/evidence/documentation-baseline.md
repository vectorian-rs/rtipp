# Documentation baseline

At `f7e0e6d`, the 13 Markdown pages under `docs/` contained **24,233 source words** and **17,268 prose words**. This is the starting point for the documentation review, not a quality score.

## Scope and method

Measured with Bun 1.3.10 and the tools at `644e288`. That commit added tooling without changing the documents. The baseline includes the new index but excludes this report, the review standard, root files, non-Markdown assets and the separate profiling changes in PRs #27–34.

| Page at `f7e0e6d` | Lines | Source words | Prose words |
| --- | ---: | ---: | ---: |
| `RENDERING.md` | 220 | 5,446 | 4,422 |
| `PLAN.md` | 211 | 4,262 | 3,245 |
| `PERFORMANCE.md` | 200 | 2,891 | 1,779 |
| `EXPERIMENTS.md` | 120 | 2,884 | 1,913 |
| `SPEC.md` | 88 | 2,048 | 1,784 |
| `RUNE.md` | 103 | 1,206 | 815 |
| `memory/README.md` | 62 | 1,195 | 898 |
| `landscape.md` | 66 | 1,191 | 524 |
| `initial.md` | 44 | 1,104 | 857 |
| `BASELINE-0.1.0.md` | 51 | 920 | 482 |
| `memory/2026-12-27-result.md` | 48 | 512 | 195 |
| `README.md` | 33 | 308 | 103 |
| `BUILD.md` | 24 | 266 | 251 |
| **Total** | **1,270** | **24,233** | **17,268** |

Estimated reading time was 86.3 minutes. Of 1,490 estimated sentences, 17 exceeded 30 words (1.1%). The mean was 11.6 words. The checker found no heading or local link errors, unreachable pages or exact paragraph repetitions across the baseline and three root Markdown files.

## Interpretation

The four largest pages contain 63.9% of source words. Size alone does not establish a problem. For example, `PLAN.md` combines assignments, release history, checks and measurement instructions. A reader looking for the current protocol must distinguish it from past work. Exact text matching cannot detect that problem or repeated ideas in different words.

Use the [review standard](../reference/documentation.md) to score each topic before editing. Reader comprehension and qualitative scores have not been measured. No subject has been selected or rewritten.

## Reproduction

Run `mise run docs:compare -- f7e0e6d` and read the **before** row. For the original per-page breakdown, run `mise run docs:metrics` at `644e288`. Use the parent of each future rewrite for its individual comparison so unrelated additions do not count against it.
