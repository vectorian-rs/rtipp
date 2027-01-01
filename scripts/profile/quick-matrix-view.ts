import type { matrix } from "./quick-matrix";

type Report = {
  mode: string;
  arms: string[];
  comparisons: ReturnType<typeof matrix>;
  unit: string;
  policy: string;
  floor: number;
  started: string;
  head: string | null;
  dirty: boolean;
  chip: string | null;
  refs: string[];
  os: string | null;
  rust: string | null;
  settings: unknown;
};
const e = Bun.escapeHTML;
const fmt = (n: number) => n.toLocaleString("en-US", { maximumFractionDigits: 2 });
const signed = (n: number) => (n > 0 ? "+" : "") + fmt(n);
const badge = (s: string) => `<b class="tag ${e(s)}">${e(s)}</b>`;
const descriptions: Record<string, string> = {
  empty: "No verified paths",
  one: "One verified path",
  sparse: "Seven distinct paths",
  shared: "35 distinct paths",
  distinct: "All paths distinct",
  large: "250 distinct paths",
  R0: "No changes",
  R1: "Timestamp",
  R2: "Dashboard",
  R3: "First visible row",
  R4: "Offscreen row",
  R5: "Visible rows",
  R6: "Stable order",
  R7: "Reverse rank",
  R8: "Replace identities",
  R9: "Scroll and refresh",
  scroll: "Scroll only",
};

export function matrixView(r: Report) {
  const paths = r.mode === "paths",
    base = e(r.arms[0]);
  const launches = r.comparisons[0].rows[0].base.cpu.values.length;
  const columns = paths
    ? ["alloc", "realloc", "bytes", "retained", "peak"]
    : ["alloc", "bytes", "rows", "keys"];
  const range = (s: { min: number; max: number | undefined }) => `${fmt(s.min)}–${fmt(s.max!)}`;
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>rtipp · ${paths ? "Path storage" : "Refresh"} comparison</title><style>
:root{color-scheme:dark;--muted:#a9bad0;--line:#2a384e;--accent:#8cc9ff}*{box-sizing:border-box}body{margin:auto;max-width:1320px;padding:3vw;background:#0b111c;color:#ecf4ff;font:15px/1.55 system-ui;font-variant-numeric:tabular-nums}a,small,summary{color:var(--accent)}p,aside,footer{color:var(--muted)}header,h2,.bar,.cards{display:flex;align-items:center;gap:12px;flex-wrap:wrap}header{justify-content:space-between;letter-spacing:.08em}h1{font-size:clamp(26px,4vw,40px);margin:.5em 0 0;letter-spacing:-.04em}h2{font-size:21px;margin:0 0 12px;overflow-wrap:anywhere}p{max-width:98ch}section,.card,details{background:#121d2e;border:1px solid var(--line);border-radius:14px;padding:18px;margin:14px 0}.card{flex:1 1 220px;text-decoration:none;color:inherit;margin:0;overflow-wrap:anywhere}.card:hover,details[open]{border-color:var(--accent)}.card strong{display:block;font-size:19px;margin-bottom:8px}.tag{font-size:12px;letter-spacing:.02em;border-radius:6px;padding:4px 8px;background:#23334a;color:#c1d0e6}.Reject,.Slower{color:#ffaaa4;background:#462831}.Review{color:#ffcf80;background:#473623}.Retest,.Faster{color:#8ce7c0;background:#143d38}.bar{margin:22px 0}select,button{padding:9px 12px;background:#18263c;color:inherit;border:1px solid #526480;border-radius:8px}summary,select,button{cursor:pointer}.scroll{overflow:auto}table{width:100%;border-collapse:collapse;text-align:right;font-size:14px;white-space:nowrap}th,td{border-bottom:1px solid var(--line);padding:10px 8px}thead th{color:var(--muted);font-weight:500}th:first-child{text-align:left}tbody tr:hover{background:#1b2c43}td details{background:transparent;text-align:left;margin:0;padding:12px;white-space:normal}summary{font-weight:600}small{display:block;font-weight:400}svg{display:block;margin-left:auto}footer{margin:28px 0}pre{white-space:pre-wrap;overflow-wrap:anywhere}section[hidden],tbody[hidden]{display:none}@media(max-width:600px){section{padding:10px}.card{flex-basis:100%}td,th{padding:8px 5px}body{font-size:14px}}
td details table{table-layout:fixed}td details th,td details td{white-space:normal;overflow-wrap:anywhere}td details th:first-child,td details th:last-child{width:14%}.scroll>table>tbody>tr:last-child>td{max-width:0}.scroll>table>tbody>tr:last-child details{width:100%} @media(max-width:700px){.scroll>table,.scroll>table>tbody{display:block}.scroll>table>thead{display:none}.scroll>table>tbody[hidden]{display:none}.scroll>table>tbody>tr:first-child{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));align-items:center}.scroll>table>tbody>tr:first-child>td{white-space:normal;text-align:right}.scroll>table>tbody>tr:first-child>td[data-label]:before{content:attr(data-label);float:left;color:var(--muted);font-size:12px}.scroll>table>tbody>tr:last-child,.scroll>table>tbody>tr:last-child>td{display:block;max-width:100%;padding:0}.scroll>table>tbody>tr:last-child details{text-align:left;padding:8px}td details table{font-size:12px}td details th:first-child,td details th:last-child{width:20%}}
</style></head><body><header><small>RTIPP / QUICK LAB</small><a href="comparison.json">Evidence JSON ↗</a></header>
<h1>${paths ? "Executable path storage" : "Snapshot refresh & scroll"}</h1>
<p>Control <strong>${base}</strong> · ${launches} launches per arm · ${e(r.chip ?? "Unknown chip")} · ${e(r.started)}<br>${paths ? "Invented verified inputs → build → read each full path → drop. CPU and heap measured separately. No system calls for path lookup or live process data." : "700 invented rows · UI thread · five laps per launch · matched viewport. Not native frame or GPU timing."}</p>
<div class="cards">${r.comparisons
    .map(
      (c, i) =>
        `<a href="performance.html#arm${i}" class="card"><strong>${e(c.arm)} ${badge(c.decision)}</strong>${c.reject} reject · ${c.review} review · ${c.retest} retest · ${c.unresolved} unresolved<small>${c.rows
          .filter((row) => row.decision === c.decision)
          .map((row) => e(row.name))
          .join(
            " · ",
          )}</small><small>CPU ↓ ${c.rows.filter((row) => row.signal === "Faster").length} · CPU ↑ ${c.rows.filter((row) => row.signal === "Slower").length} · overlap ${c.rows.filter((row) => row.signal === "Overlap").length}</small></a>`,
    )
    .join("")}</div>
<details><summary>Decision rule & measurement limits</summary><p>${e(r.policy)} Floor: ${r.floor} ${r.unit}. Worst case takes precedence. Range separation is a screening heuristic, not statistical significance. Repeat independently and inspect relevant workloads before deciding.</p>
<p>${paths ? "Map = owned strings. Packed = contiguous bytes. Sized = packed with exact byte and node reservation after verification. Interned = one copy per distinct path. Trie = component edges with scratch reconstruction. Retained is requested live heap after construction, peak includes temporary indexes and scratch, bytes counts cumulative requests including full realloc sizes. Neither heap measure is RSS. No kernel lookup, identity verification, sorting, rendering or overlapping snapshots." : "Alloc includes reallocations. Bytes are requested, not retained. Inspect row construction and key scans before interpreting CPU changes. Fewer rows require a correctness check."}</p><pre>${e(JSON.stringify({ control: r.arms[0], commits: r.refs, head: r.head, dirty: r.dirty, os: r.os, rust: r.rust, power: r.settings }, null, 2))}</pre></details>
<div class="bar"><label>Workload <select id="work"><option value="">All</option>${r.comparisons[0].rows.map((row) => `<option>${e(row.name)}</option>`).join("")}</select></label><label>Decision <select id="decision"><option value="">All</option>${["Reject", "Review", "Retest", "Unresolved"].map((s) => `<option>${s}</option>`).join("")}</select></label><button id="reset">Reset</button><span id="total" aria-live="polite"></span></div>
<aside>Thread CPU (${r.unit}) · ● control / ◆ candidate · scale per row from zero · Δ candidate − control · heap in bytes</aside>
${r.comparisons
  .map(
    (
      c,
      i,
    ) => `<section id="arm${i}"><h2>${e(c.arm)} ${badge(c.decision)}</h2><div class="scroll"><table><thead><tr><th>Workload</th><th>Decision</th><th>Control</th><th>Candidate</th><th>Δ CPU</th><th>Launches</th>${columns.map((k) => `<th>Δ ${k}</th>`).join("")}</tr></thead>
${c.rows
  .map((row) => {
    const { base: a, head: b } = row;
    const max = Math.max(1, a.cpu.max!, b.cpu.max!);
    const dots = [a, b]
      .map((s, side) =>
        s.cpu.values
          .map((n, j) => {
            const x = 5 + (120 * n) / max,
              y = 5 + side * 18 + (j % 4) * 3;
            return side
              ? `<path d="M${x} ${y - 3}l3 3-3 3-3-3Z" fill="#8cc9ff"/>`
              : `<circle cx="${x}" cy="${y}" r="2.5" fill="#fff"/>`;
          })
          .join(""),
      )
      .join("");
    return `<tbody data-work="${e(row.name)}" data-decision="${row.decision}"><tr><th>${e(row.name)} · ${e(row.work)}<small>${e(descriptions[row.name] ?? "")}</small></th><td>${badge(row.decision)}</td><td data-label="Control">${fmt(a.cpu.median)}</td><td data-label="Candidate">${fmt(b.cpu.median)}</td><td data-label="Δ CPU">${row.percent === null ? "—" : signed(row.percent) + "%"}<small>${signed(row.delta)} ${r.unit}</small></td><td><svg width="130" height="38" aria-hidden="true">${dots}</svg></td>${columns.map((k) => `<td data-label="Δ ${k}">${signed(row.changes[k])}</td>`).join("")}</tr>
<tr><td colspan="${6 + columns.length}"><details><summary>${row.signal} · ${range(a.cpu)} → ${range(b.cpu)} ${r.unit} · inspect launches & counters</summary>
<p>Median increases: ${e(row.increases.join(", ") || "none")}. Decreases: ${e(row.savings.join(", ") || "none")}. ${row.decision === "Reject" ? "CPU regression exceeds the screen. Do not select on allocation counts alone." : row.decision === "Review" ? "Investigate the increased counters before proceeding." : row.decision === "Retest" ? "Repeat and check correctness before keeping." : "Insufficient CPU separation or effect size. Keep the control for now."}</p>
<table><thead><tr><th>Metric</th><th>Control launches</th><th>Candidate launches</th><th>Median Δ</th></tr></thead><tbody>${[
      "cpu",
      ...Object.keys(a.counters),
    ]
      .map((k) => {
        const l = k === "cpu" ? a.cpu : a.counters[k],
          h = k === "cpu" ? b.cpu : b.counters[k];
        return `<tr><th>${e(k)}</th><td>${l.values.map(fmt).join(" · ")}</td><td>${h.values.map(fmt).join(" · ")}</td><td>${signed(h.median - l.median)}</td></tr>`;
      })
      .join("")}</tbody></table></details></td></tr></tbody>`;
  })
  .join("")}</table></div></section>`,
  )
  .join("")}
<footer>Never pool unlike workloads. Headless measurements do not establish native responsiveness, energy or frame rate.</footer>
<script>
const work=document.querySelector('#work'), decision=document.querySelector('#decision');
function filter(){let count=0;for(const row of document.querySelectorAll('[data-work]')){
row.hidden=!!((work.value&&work.value!==row.dataset.work)||(decision.value&&decision.value!==row.dataset.decision));if(!row.hidden)count++}
for(const section of document.querySelectorAll('section'))section.hidden=!section.querySelector('[data-work]:not([hidden])');
document.querySelector('#total').textContent=count+' comparisons'}
work.onchange=decision.onchange=filter;function reset(){work.value=decision.value='';filter()}
document.querySelector('#reset').onclick=reset;document.querySelectorAll('.card').forEach(a=>a.onclick=reset);filter();
</script></body></html>`;
}
