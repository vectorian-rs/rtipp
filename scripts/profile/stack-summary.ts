import type { Snapshot } from "./snapshot";

type Profile = Pick<Snapshot["profile"], "samples" | "paths" | "self">;

function depths(p: Profile) {
  const counts = new Map<number, number>();
  for (const [path, n] of p.paths) {
    const depth = path.split(";").length;
    counts.set(depth, (counts.get(depth) ?? 0) + n);
  }
  const sorted = [...counts].sort(([a], [b]) => a - b);
  function percentile(q: number) {
    let total = 0;
    return sorted.find(([, n]) => (total += n) >= Math.ceil(q * p.samples))![0];
  }
  return { samples: p.samples, p50: percentile(.5), p95: percentile(.95), max: sorted.at(-1)![0], counts };
}

export function stackSummary(a: Profile, b: Profile) {
  const { counts: left, ...baseline } = depths(a), { counts: right, ...candidate } = depths(b);
  const max = Math.max(baseline.max, candidate.max), step = Math.ceil(max / 10);
  const bins = Array.from({ length: Math.ceil(max / step) }, (_, i) => ({
    start: i * step + 1, end: Math.min(max, (i + 1) * step), a: 0, b: 0,
  }));
  for (const [d, n] of left) bins[Math.floor((d - 1) / step)].a += n;
  for (const [d, n] of right) bins[Math.floor((d - 1) / step)].b += n;
  const before = new Map(a.self), after = new Map(b.self);
  const leaves = [...new Set([...before.keys(), ...after.keys()])].map(name => {
    const x = before.get(name) ?? 0, y = after.get(name) ?? 0;
    return { name, a: x, b: y, deltaPP: 100 * (y / b.samples - x / a.samples) };
  }).sort((x, y) => Math.abs(y.deltaPP) - Math.abs(x.deltaPP) || y.a + y.b - x.a - x.b).slice(0, 8);
  return { baseline, candidate, bins, leaves };
}

export function stackChart(s: ReturnType<typeof stackSummary>) {
  const { baseline: a, candidate: b } = s;
  const stats = (p: typeof a) => `${p.samples} samples · depth ${p.p50} / ${p.p95} / ${p.max}`;
  const scale = (rows: { a: number; b: number }[]) => Math.ceil(Math.max(...rows.map(r => 100 * Math.max(r.a / a.samples, r.b / b.samples))));
  const depthMax = scale(s.bins), leafMax = scale(s.leaves);
  function pair(x: number, y: number, max: number) {
    const bar = (n: number, total: number) => `<span style="width:${100 * n / total * 100 / max}%"></span>`;
    const value = (n: number, total: number) => `${n} · ${(100 * n / total).toFixed(1)}%`;
    return `<td class="bars" aria-hidden="true">${bar(x, a.samples)}${bar(y, b.samples)}</td><td>${value(x, a.samples)}</td><td>${value(y, b.samples)}</td>`;
  }
  const delta = (n: number) => n && Math.abs(n) < .005 ? n.toExponential(1) : n.toFixed(2);
  const header = `<th>Share</th><th>A</th><th>B</th>`;
  return `<section class="stacks"><style>
.stacks{background:#182538;color:#e5efff;padding:1em;border-radius:10px;font:14px/1.45 system-ui;font-variant-numeric:tabular-nums;margin:1em 0}
.stacks h2{margin:0}.stacks h3{margin:.5em 0}.stacks p{margin:.5em 0;color:#c0d0e7}.stacks b{color:#91bdff}.stacks b+b{color:#d1b3ff}
.stacks .grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,510px),1fr));gap:2em}.stacks table{width:100%;border-collapse:collapse}
.stacks td,.stacks th{padding:4px;text-align:right;border-bottom:1px solid #354760;white-space:nowrap}.stacks th:first-child{text-align:left;overflow-wrap:anywhere;white-space:normal;font-weight:500}
.stacks .shift{color:#ffcb87}.stacks .same{color:#acb9cd}.stacks .bars{width:25%}.stacks .bars span{display:block;height:6px;background:#91bdff}.stacks .bars span+span{background:#d1b3ff;margin-top:3px}
</style><h2>Where did running CPU samples shift?</h2>
<p><b>A · ${stats(a)}</b> &nbsp; <b>B · ${stats(b)}</b> · frames per stack: median / p95 / max</p>
<p>All threads, full traces. Bars show sample share, A above B. Each chart has its own scale. Amber: changed share, performance impact inconclusive. Gray: unchanged share. Depth is not cost. A larger share can mean fewer samples elsewhere, not more time here.</p>
<div class="grid"><div><h3>Stack depth · 0–${depthMax}%</h3><table><tr><th>Frames</th>${header}</tr>
${s.bins.map(r => `<tr><th scope="row">${r.start === r.end ? r.start : `${r.start}–${r.end}`}</th>${pair(r.a, r.b, depthMax)}</tr>`).join("")}</table></div>
<div><h3>Largest self-share differences · B − A · 0–${leafMax}%</h3><table><tr><th>Leaf function</th>${header}<th>Δ pp</th></tr>
${s.leaves.map(r => `<tr><th scope="row">${Bun.escapeHTML(r.name)}</th>${pair(r.a, r.b, leafMax)}<td class="${r.deltaPP === 0 ? "same" : "shift"}">${r.deltaPP > 0 ? "+" : ""}${delta(r.deltaPP)}</td></tr>`).join("")}</table></div></div></section>`;
}
