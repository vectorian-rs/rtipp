# rtipp documentation

[Build and run](BUILD.md) · [Application behavior](SPEC.md) · [Rendering](RENDERING.md) · [Performance](PERFORMANCE.md) · [Release baseline](BASELINE-0.1.0.md)

## Where to look

The directories below are the agreed structure. The links point to the current documents until each topic moves.

| Directory | Reader’s question | Examples today |
| --- | --- | --- |
| `reference/` | What exactly does it do or measure? | [Tooling](reference/tooling.md), [controls](SPEC.md#window), [checks](PLAN.md#checks), [native walkthrough](PLAN.md#native-walkthrough), [measurement protocol](PLAN.md#measurement-protocol), [explorer review rubric](reference/explorer-review.md) |
| `explanation/` | How does it work, and why? | [Rune](RUNE.md), [scrolling and sampling](RENDERING.md) |
| `evidence/` | What did we measure, under which conditions? | [v0.1.0 baseline](BASELINE-0.1.0.md), [experiments](EXPERIMENTS.md), [memory measurements](memory/README.md) |
| `decisions/` | What did we choose, which alternatives did we consider, and why? | [Original platform decision](initial.md#decision) |
| `roadmap/` | What are we working on next? | [Performance decision explorer](roadmap/decision-explorer.md), [0.2.0 workstreams](BASELINE-0.1.0.md#020--two-workstreams) |
| `assets/` | Where are the illustrations and examples used by these pages? | [Rendering pipelines diagram](landscape-pipelines.svg) |
| `archive/` | What did we explore or plan in the past? | [Early research](initial.md), [technology landscape](landscape.md) |

## Repository root

| File | Purpose |
| --- | --- |
| [README.md](../README.md) | Introduce rtipp and get it running. |
| [CHANGELOG.md](../CHANGELOG.md) | Describe changes by release. |
| `CONTRIBUTING.md` (planned) | Explain how to prepare, check and submit a change. |
| [AGENTS.md](../AGENTS.md) | Define instructions for coding agents. |
| [LICENSE](../LICENSE) | State the license terms. |

## Adding documentation

Use the [review standard](reference/documentation.md) to plan and assess one topic. The [documentation baseline](evidence/documentation-baseline.md) records the starting measurements.

Move or add one topic at a time. Create its directory with the first page, update this index and fix incoming links in the same change. Give each fact one home and link to it elsewhere.

For example, define a timing metric in **reference**, explain the rendering stages in **explanation**, record a benchmark in **evidence** and link to that result from the **decision** it informed. Keep historical measurements intact when plans change.
