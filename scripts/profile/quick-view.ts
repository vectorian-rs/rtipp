import type { compare } from "./quick";

const labels: Record<string, string> = {
  R0: "Identical snapshot", R1: "Timestamp", R2: "Dashboard", R3: "First visible row", R4: "Offscreen row",
  R5: "Visible rows", R6: "All rows · stable order", R7: "Reverse rank", R8: "Replace four identities",
  R9: "Scroll + refresh", scroll: "Scroll only",
};

export function dashboard(run: { head: string; dirty: boolean; rows: number; files: string[]; results: ReturnType<typeof compare> }) {
  const esc = Bun.escapeHTML;
  const max = Math.max(1, ...run.results.flatMap(r => r.cpu));
  const outcome = (r: typeof run.results[number]) => {
    if (r.signal === "Lower CPU") return "positive";
    if (r.signal === "Higher CPU") return "negative";
    return r.signal === "Overlap" && r["base µs"] === r["head µs"] ? "unchanged" : "inconclusive";
  };
  const summary = { positive: "Positive", inconclusive: "Inconclusive", unchanged: "No change", negative: "Negative" };
  const changed = run.results.filter(r => r["Δ rows built"] || r["Δ alloc"] || r["Δ bytes"]).length;
  const signed = (n: number) => n > 0 ? `+${n}` : String(n);
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>rtipp · Quick comparison</title><style>
body{background:#101827;color:#eff5ff;font:16px/1.5 system-ui;max-width:1180px;margin:2rem auto;padding:0 3%;font-variant-numeric:tabular-nums}a,h2,.head{color:#91bdff}.positive{color:#78e6a3}.negative{color:#ff9797}.unchanged{color:#acb9cd}small,p{color:#bed0e6}h1{font-size:1.75rem;margin:.5rem 0}h2{font-size:1.1rem}div{overflow:auto}table{width:100%;text-align:right;white-space:nowrap;border-collapse:collapse;font-size:.92rem}th,td{padding:.45rem;border-bottom:1px solid #354258}th:first-child{text-align:left}tbody th{font-weight:500}tr:hover{background:#1b2b42}svg{display:block;background:#18253a}strong,.inconclusive{color:#ffcb87}code{color:#fff}summary{cursor:pointer}
</style></head><body>
<small>RTIPP / QUICK · v0.1.0 → ${esc(run.head.slice(0, 9))}${run.dirty ? " + local edits" : ""} · ${run.rows} invented rows · headless · <a href="comparison.json">JSON</a></small>
<h1>Where did the work change?</h1>
<p>CPU signals · ${Object.entries(summary).map(([key, label]) =>
    `<b class="${key}">${label} ${run.results.filter(r => outcome(r) === key).length}</b>`).join(" · ")} · ${changed} with changed work counters</p>
${run.results.some(r => r.signal === "Check viewport") ? "<strong>Viewport changed. Discard flagged comparisons and restore matched work before interpreting timings.</strong>" : ""}
<p>UI-thread CPU · <b>● A baseline</b> / <b class="head">■ B working tree</b> · two launches each, median of five laps per launch. Same scale, 0–${max} µs. Deltas are B − A.</p>
<div><table><thead><tr><th>Workload</th><th>Launch medians</th><th>A µs</th><th>B µs</th><th>Δ µs</th><th>Δ alloc</th><th>Δ bytes</th><th>Δ rows built</th><th>CPU ranges</th></tr></thead><tbody>
${run.results.map(r => {
    const plot = r.cpu.map((v, i) => {
      const x = 5 + v / max * 170;
      return i === 0 || i === 3 ? `<circle cx="${x}" cy="${i ? 11 : 5}" r="3" fill="#eff5ff"/>`
        : `<rect x="${x - 3}" y="${i === 1 ? 15 : 21}" width="6" height="6" fill="#91bdff"/>`;
    }).join("");
    const status = outcome(r);
    const deltas = [r["Δ µs"], r["Δ alloc"], r["Δ bytes"], r["Δ rows built"]];
    return `<tr><th scope="row">${esc(r.case)} · ${esc(labels[r.case] ?? "Unknown case")}</th><td><svg width="180" height="30" aria-hidden="true">${plot}</svg></td>
<td>${r["base µs"]}</td><td>${r["head µs"]}</td>${deltas.map((d, i) => d === null ? "<td>—</td>" : `<td class="${i === 0 ? status : d === 0 ? "unchanged" : "inconclusive"}">${signed(d)}</td>`).join("")}
<td class="${status}">${status === "unchanged" ? "No change" : r.signal}</td></tr>`;
  }).join("")}</tbody></table></div>
<p>Green: lower CPU. Red: higher CPU. Gray: identical observed ranges or zero counter delta. Amber: overlap, invalid comparison or a counter change needing verification.</p>
<h2>What to do next</h2>
<p><b>Start with the case you predicted.</b> Higher or lower means the two launch ranges do not touch, not statistical significance. Repeat <code>mise run performance:quick</code> unchanged. If direction flips or ranges overlap, keep the simpler version unless another measure resolves the question.</p>
<p><b>Check the mechanism.</b> Inspect row and field work for R3–R6, key scans and ordering for R7–R8, and runtime frame time for R9 and scroll. Compare within each case. Requested bytes are not retained memory. Fewer builds require a correctness check.</p>
<p><b>Verify a repeatable change.</b> For a scroll hitch, run <code>scroll:frames -- script</code> on both builds, then <code>performance:view</code>. If the hitch repeats, trace a new run and select a slow frame in that recording’s FlameScope. Headless CPU does not measure FPS, GPU time or energy. <a href="../../../docs/PERFORMANCE.md">Decision guide</a></p>
<p><b>Need code-level evidence?</b> This probe collects no stacks. For matched native idle snapshots use <code>mise run performance:compare</code>. For two traced scroll runs use <code>mise run performance:scope -- A B</code> with their directories. Neither measures this headless workload.</p>
<details><summary>Raw launches · inclusive stages overlap; do not sum them</summary>${run.files.map((file, i) => `<a href="${esc(file)}">${"ABBA"[i]} · ${esc(file)}</a>`).join(" / ")}</details></body></html>`;
}
