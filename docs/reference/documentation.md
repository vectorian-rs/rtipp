# Documentation review standard

Improve what a reader can understand and do. Reduce reading effort without losing facts, examples or limits that affect a decision.

## Plan one topic

1. Name the reader, their main question and what they already know. Choose the [section](../README.md#where-to-look) by purpose, not by the name of the old file.
2. Record the starting revision and every affected section. List the required facts, relationships, steps and exceptions. Verify them against the relevant code, specification or measurement. Note corrections separately.
3. Set questions before editing. Include recall (“Which thread collects data?”), understanding (“Why can scrolling continue between samples?”) and application (“What would you inspect if scrolling stalls while paused?”). Keep the same questions and expected answers for both versions.
4. Measure and score the original. If the topic spans several pages, include them all. Identify unrelated changes and count transferred material at its destination.

## Write in increasing depth

Answer the main question first. Introduce prerequisites, explain the mechanism, then show an example and its limits. Put a warning before the step it affects. Let readers stop once they have their answer.

Use concrete subjects, active verbs and consistent terms. Describe current behavior in the present tense. Give instructions as numbered steps. Use tables for comparisons and diagrams for relationships. Define a concept once and link to it. Keep measurements, interpretations and plans distinct.

## Human review: can the reader understand and apply the explanation?

Have a reviewer answer the questions using only the documents and their links. Score each answer **0** for missing or incorrect, **1** for partial or inferred, **2** for direct and correct. Coverage is points earned divided by twice the question count. Record missed answers. Label self-review or agent review explicitly; neither measures human comprehension.

Rate each category from **0** (absent or wrong) through **1** (serious gaps), **2** (partial), **3** (adequate), **4** (good) to **5** (excellent). Cite a concrete reason for each rating. Add `weight × rating / 5` across categories.

| Category | Weight | What merits full credit? |
| --- | ---: | --- |
| Technical accuracy | 20 | All required facts, commands, units and limitations match their sources. |
| Explanatory power | 20 | Readers can recall, explain and apply the material without guessing. |
| Logical progression | 15 | Each section builds on established concepts without backtracking. |
| Simplicity | 15 | Direct sentences and examples clarify difficult ideas without jargon or filler. |
| Information efficiency | 10 | Every passage helps answer the question. Extra length has a clear benefit. |
| Non-redundancy | 10 | Each definition has one authoritative home. Summaries aid navigation. |
| Discoverability | 5 | The index, headings and links lead directly to the answer. |
| Maintainability | 5 | A change to one fact requires one update. Historical claims identify their revision. |

## Agent review: can the agent plan the right action?

Before editing, choose one realistic task and record the expected actions, acceptable alternatives and mandatory constraints. For example: “Scrolling stalls while sampling is paused. What would you inspect and how would you verify the cause?”

Use a fresh session per revision with the same model, tools and prompt. Start with the task and [AGENTS.md](../../AGENTS.md). Allow navigation through its links and read-only source inspection. Withhold the answer key. Ask for a plan, not changes. Record the pages and sections read, including detours.

Score each item **0** (wrong or missing), **1** (partly correct) or **2** (complete and correct).

| Item | What earns two points? |
| --- | --- |
| Navigation | Finds the current guidance without treating historical notes as instructions. |
| Scope | Identifies the relevant files and responsibilities without unrelated changes. |
| Procedure | Selects appropriate commands, prerequisites and order. |
| Constraints | Preserves required safety, privacy and measurement conditions. |
| Verification | States what would confirm or disprove the result and when to stop. |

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

Report both results separately. Never average them or count an untested perspective as passing.

- **Human:** require **90/100**, accuracy **5/5**, at least **4/5** each for explanation, progression and simplicity, and no loss of question coverage.
- **Agent:** require **9/10** per task. Missing a mandatory constraint fails the task regardless of score.
- **Both:** preserve required facts or document corrections. Fix broken links and conflicting definitions, review warnings and verify affected commands.

Report the scope, revisions, checks, before/after scores, coverage, word counts and remaining gaps in the PR. Calculate savings as `(before − after) / before`. Report additions separately when there is no previous text. Include archived pages in totals. Moving text into tables, images or files outside `docs/` is not a writing saving. Explain any growth. A shorter page that teaches less needs another pass.
