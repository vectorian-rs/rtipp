# Review the performance explorer

Can a reviewer decide what to test next, then check the evidence without losing their place? Use this rubric when changing [performance.html](../PERFORMANCE.md#explore-saved-decisions). It evaluates the presentation, not the benchmark result. The sketch is a design reference, not a screenshot.

## Start with the decision

Read across one row for the trade-off, then down for supporting evidence. Stack in the same order on narrow screens. Example values are invented.

```text
Keep the control for now.                         3 paired runs · headless
Large batch: −30 µs (−12%)        Single item: +40 ns (limit +10 ns)
Unknown: setup cost.              Next: repeat with setup.   [Inspect runs]
──────────────────────────────────────────────────────────────────────────
Compare against control             [Large batch ▾] [CPU ▾]
Candidate             Lower  ←      0       →  Higher        Paired change
Arena               ├──●──┤         │                         −30 µs  −12%
Index                               │   ├─●─┤                 +15 µs   +6%
[All workloads]  [CPU vs memory]
```

Keep absolute change prominent and percentage adjacent. Use one unit per axis, tabular digits and right-aligned values. Show exact source units on inspection. Name the control and workload. Keep the primary decision fixed while exploring another workload; label the selection separately. Without a declared primary, offer exploration rather than inventing a winner.

## Choose the view by question

| Question | First view to try | What must remain visible |
| --- | --- | --- |
| How much did each candidate change? | Horizontal dot and range plot, one row per candidate | Shared zero, units, paired median, observed min–max and signed value. Show individual runs when few. Ranges are not confidence intervals. |
| Where else did it regress? | Workload matrix | Candidate names, selected column and direction in text. Use one zero-centered color scale per metric. On narrow screens show one named workload at a time. |
| Did it trade CPU for memory? | Scatter plot, only with both metrics | Origin, labeled axes and a selectable table. Label separated points directly. For collisions, group the hit target and list each candidate without moving measured positions. |
| Did the result repeat? | Dated paired differences and launch table | One row per execution, units, revision and compatibility boundary. Do not connect unrelated cohorts. Put provenance after the values. |

These are alternatives, not four panels to squeeze onto one screen. Start with the selected comparison. Keep the matrix and trade-off view one action away.

## Repeatable review

Use the same inputs, policy, browser, zoom and viewport for both versions. Include a reversal, missing metric, zero control, overlapping points and a last-column selection. Also test a report with no primary. Record revision, fixture ID, viewport, task, elapsed time, actions, wrong answers and evidence. Mark each row **Pass**, **Fail** or **Not tested** separately. Do not average away a misleading result or inaccessible interaction.

| Criterion | Pass condition |
| --- | --- |
| First impression | After ten seconds, hide the report. A new reader can state the action, signed absolute effect with workload and unit, objection, remaining unknown and next check. Record answers verbatim. |
| Two-dimensional spacing | Labels sit closer to their values than to neighboring groups. Comparison rows share left edges, value columns and a zero line. Try 4–8 px within a group, 16 px between groups, 24–32 px between sections. These are starting values, not standards. |
| Responsive layout | At 320, 390, 768 and 1280 CSS px, no page-level horizontal scrolling or clipped controls. A wide matrix may scroll locally, but its selected column and row labels start in view. Check zoom and long labels. |
| Chart reading | Without color or hover, the reader finds the largest saving and a regression, distinguishes unavailable from zero, and can select either overlapping candidate. |
| Evidence access | Within two selections, the first paired values are visible without scrolling past metadata. Escape or Back restores selection, scroll and keyboard focus. |
| Accessibility | Complete the same task by keyboard and with a screen reader. Check visible focus, meaningful names, 4.5:1 normal text contrast, 3:1 essential graphical contrast and 24 × 24 CSS px minimum targets or documented WCAG exceptions. |
| Integrity | Action, evidence IDs, units, signs and limitations agree with the JSON and Markdown. A reader does not mistake a microbenchmark for a native speed claim. |

Use different first-time readers for each version, or report order and familiarity. A screenshot or passing browser test cannot establish comprehension. Change one thing per comparison.

## Baseline and next experiments

At `20bd0ff`, headless Brave, 844 CSS px high, five path arms, six workloads, three runs, large CPU selected:

1. **Fix navigation first.** At 1280 px the selected column began 131 px beyond the scroll area's right edge. At 768 px the page was 1141 px wide. In a temporary browser test, positioning matrix buttons relatively contained their absolutely positioned hidden labels and restored a 768 px page. Test this separately from revealing the selected column.
2. **Move paired values up.** At 390 px the decision ended at y=595, but after opening evidence the first launch cell began at y=1453. Put paired rows before repeated rules and provenance. Measure the first cell again.
3. **Compare two visualizations.** At 1280 px two scatter points differed by only 3 px on each axis. Compare the selected-workload range plot against the current matrix for finding a regression. Retain the scatter for trade-offs. Measure errors before speed.

## V1 and V2 walkthrough

Replaying the same report in Brave, the decision section ended at 377 instead of 506 px on desktop (1280 px wide) and 484 instead of 595 px on mobile (390 px wide). The new comparison started at y=532 and y=675 respectively, versus y=770 and y=968 for the original first matrix row. The matrix itself is now farther down the page. At 768 px the page fits, and the selected column starts in view at all four review widths. Keyboard selection and Escape worked for the new rows. These geometry and interaction checks do not establish comprehension. The evidence dialog still requires scrolling, and overlapping scatter points remain a separate task.

## Research basis

- [IBM Carbon spacing](https://carbondesignsystem.com/elements/spacing/overview/): use consistent spacing on both axes to group related information.
- [ONS chart selection](https://service-manual.ons.gov.uk/data-visualisation/chart-types/choosing-a-chart-type): distinguish deviation, relationship, distribution and time before choosing a chart.
- [UK Analysis Function chart guidance](https://analysisfunction.civilservice.gov.uk/policy-store/data-visualisation-charts/): simplify chart furniture, align numbers and provide text alternatives.
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/): check color, contrast, reflow, keyboard, focus and target size. This rubric is not a conformance audit.
