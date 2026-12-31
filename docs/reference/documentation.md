# Documentation review standard

Improve what a reader can understand and do. Reduce reading effort without losing facts, examples or limits that affect a decision.

## Plan one topic

1. Name the reader, their main question and what they already know. Choose the [section](../README.md#where-to-look) by purpose, not by the name of the old file.
2. Record the starting revision and every affected section. List the required facts, relationships, steps and exceptions. Verify them against the relevant code, specification or measurement. Note corrections separately.
3. Set questions before editing. Include recall (“Which thread collects data?”), understanding (“Why can scrolling continue between samples?”) and application (“What would you inspect if scrolling stalls while paused?”). Keep the same questions and expected answers for both versions.
4. Include a question the evidence cannot answer, such as “What caused the stall?” Record what remains unknown. Review the original before rewriting. If the topic spans several pages, include them all. Identify unrelated changes and count transferred material at its destination.

## Write in increasing depth

Answer the main question first. Introduce prerequisites, explain the mechanism, then show an example and its limits. Put a warning before the step it affects. Let readers stop once they have their answer.

Use concrete subjects, active verbs and consistent terms. Describe current behavior in the present tense. Give instructions as numbered steps. Use tables for comparisons and diagrams for relationships. Define a concept once and link to it. Keep measurements, interpretations and plans distinct.

## Review rubric

Record **Pass**, **Fail** or **Not tested** for each criterion, separately for humans and agents. Cite the answer or action that supports each finding. Neither perspective substitutes for the other.

| Criterion | Human: evidence of a pass | Agent: evidence of a pass |
| --- | --- | --- |
| Accuracy | Explains the behavior using the correct values and units. | Selects commands and settings that match the repository. |
| Completeness | Identifies prerequisites, exceptions and limits. | Identifies affected files, checks and mandatory constraints. |
| Discoverability | Finds the current answer from the index. | Reaches current guidance from [AGENTS.md](../../AGENTS.md) without following obsolete instructions. |
| Clarity | Explains the mechanism in their own words without looking ahead for definitions. | States the required steps in order without adding unrelated work. |
| Application | Chooses the next action and explains why. | Proposes a safe procedure and a way to verify or reject the result. |
| Uncertainty | Distinguishes evidence from speculation. | Flags missing evidence instead of inventing a result. |

**Human review:** Ask a reader to answer the fixed questions using only the documents and their links. Record where they got stuck. Label self-review explicitly; it does not demonstrate another reader’s comprehension.

**Agent review:** Occasionally test a realistic task, especially after navigation changes. Define acceptable actions and constraints in advance. Use fresh sessions with the same model, tools and prompt for both revisions. Provide only the task and AGENTS.md, allow linked reading and source inspection, and ask for a plan. Record detours. A plan does not demonstrate successful execution.

## Measure the change

Run from the repository root with Git, mise and Bun. Use the same tool version for both sides.

| Command | Result |
| --- | --- |
| `mise run docs:check` | Tests the tools and checks root and `docs/` Markdown for one H1, heading order, local files, images and in-scope Markdown anchors. Reports unreachable pages and repeated paragraphs for review. |
| `mise run docs:metrics` | Per-page and total counts for `docs/**/*.md` in the working tree, including non-ignored new files. |
| `mise run docs:compare -- <revision>` | Compares that revision with the working tree. Positive savings mean fewer words. See the [initial baseline](../evidence/documentation-baseline.md). |

**Source words** are whitespace-separated tokens, including Markdown syntax. **Prose** counts paragraph and list text, including inline code and link labels, but not headings, tables, code blocks or image descriptions. English sentence segmentation estimates mean length and the share over 30 words. Reading time assumes 200 prose words per minute. These estimates cannot measure clarity.

`docs:check` follows Markdown links from either README. Repetition means identical rendered paragraphs of at least 12 words after whitespace normalization. Check conceptual duplication, external links, commands and unusual GitHub anchors manually.

## Accept or revise

Preserve required facts or document corrections. Verify commands, values and units against their sources. Resolve conflicting definitions and any loss of previously supported answers. Run `mise run docs:check` and review warnings.

Report the revisions, checks, findings and untested areas in the PR. Fix failures and repeat the affected checks. Optional probes are not merge requirements. Never count an untested result as a pass.

Report before and after word counts for context only. Include archived pages and identify additions separately. Moving content into tables, images or other files does not reduce the work a reader must do.
