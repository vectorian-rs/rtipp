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

Record each criterion separately for human readers and agents. Cite the answers or actions. **Fail** if any required answer is wrong or missing, or a required constraint is violated. **Pass** only if all required checks for that criterion succeed. Otherwise record **Not tested**. Keep the author’s self-review separate from independent results.

| Criterion | Human: evidence of a pass | Agent: evidence of a pass |
| --- | --- | --- |
| Accuracy | Explains the behavior using the correct values and units. | Selects commands and settings that match the repository. |
| Completeness | Identifies prerequisites, exceptions and limits. | Identifies affected files, checks and mandatory constraints. |
| Discoverability | Finds the current answer from the index. | Reaches current guidance from [AGENTS.md](../../AGENTS.md) without following obsolete instructions. |
| Clarity | Explains the mechanism in their own words without looking ahead for definitions. | States the required steps in order without adding unrelated work. |
| Application | Chooses the next action and explains why. | Proposes a safe procedure and a way to verify or reject the result. |
| Uncertainty | Distinguishes evidence from speculation. | Flags missing evidence instead of inventing a result. |

**Independent human review (optional):** Ask readers to answer the fixed questions using only the documents and their links. Record where they got stuck. Use different readers for each version. If a reader sees both, record the order and do not claim improvement.

**Agent probe (optional):** Define a realistic task, acceptable actions and constraints. Withhold the answer key. Ask for a plan starting from the task and AGENTS.md. Allow linked reading and source inspection. Run about three fresh sessions per version with the same model, tools and prompt. Report every run, including retries. One failed run fails the affected criterion unless you document a cause outside the documentation. Exclude such runs from the assessment, not the report. These trials can expose large defects, not prove improvement or successful execution.

## Measure the change

Run from the repository root with Git, mise and Bun. Use the same tool version for both sides.

| Command | Result |
| --- | --- |
| `mise run docs:check` | Tests the tools and checks root and `docs/` Markdown for one H1, heading order, local files, images and in-scope Markdown anchors. Reports unreachable pages and repeated paragraphs for review. |
| `mise run docs:metrics` | Per-page and total counts for `docs/**/*.md` in the working tree, including non-ignored new files. |
| `mise run docs:compare -- <revision>` | Compares that revision with the working tree. Positive savings mean fewer words. See the [initial baseline](../evidence/documentation-baseline.md). |

**Source words** are whitespace-separated tokens, including Markdown syntax. **Prose** counts paragraph and list text, including inline code and link labels, but not headings, tables, code blocks or image descriptions. English sentence segmentation estimates mean length and the share over 30 words. Reading time assumes 200 prose words per minute. These estimates cannot measure clarity.

`docs:check` follows Markdown links from either README. It accepts non-ignored untracked files as link targets. Verify that new targets are committed or repeat the check in a clean checkout. Repetition means identical rendered paragraphs of at least 12 words after whitespace normalization. Check conceptual duplication, external links, commands and unusual GitHub anchors manually.

## Accept or revise

Require a **fact inventory** and a labelled **self-review** in the PR. For each required fact, cite its source and where the rewrite preserves or corrects it. Verify commands, values and units. Answer the fixed questions against both versions and apply the rubric to the rewrite. The self-review must pass every applicable criterion. It does not establish independent comprehension or agent performance.

Run `mise run docs:check`, review warnings and resolve conflicting definitions. Report revisions, findings and untested areas. Independent reviews may be **Not tested**. Fix any failures found and repeat the affected checks before accepting the rewrite.

Report before and after word counts for context only. Include archived pages and identify additions separately. Moving content into tables, images or other files does not reduce the work a reader must do.
