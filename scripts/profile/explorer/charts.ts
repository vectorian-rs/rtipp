import type { Cell, Cohort, Effect } from "./model";

// Self-contained for embedding in the offline document. Preserve report order throughout.
export function charts() {
  const esc = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&#39;");
  const names = new Map(Object.entries({ cpu: "CPU", retained: "Retained heap", peak: "Peak heap",
    bytes: "Cumulative bytes requested", alloc: "Allocations" }));
  const name = (key: string) => esc(names.get(key) ?? key);
  const get = (cell: Cell, key: string) => Object.hasOwn(cell.metrics, key) ? cell.metrics[key] : null;
  const format = new Intl.NumberFormat("en-US", { maximumSignificantDigits: 6 });
  const relative = new Intl.NumberFormat("en-US", { maximumSignificantDigits: 3, signDisplay: "exceptZero" });
  const num = (n: number) => format.format(n);
  const signed = (n: number) => (n > 0 ? "+" : "") + num(n);
  const pct = (p: number | null) => p === null ? "relative unavailable" : `${relative.format(p)}%`;
  const delta = (e: Effect) => `${signed(e.delta)} ${esc(e.unit)} (${pct(e.percent)})`;
  const spread = (e: Effect) => `${signed(e.range[0])} to ${signed(e.range[1])} ${esc(e.unit)}`;
  const arms = (e: Effect) => `${num(e.control)} → ${num(e.candidate)} ${esc(e.unit)}`;
  const unique = (values: string[]) => [...new Set(values)];
  const missing = "Not measured";

  // Use one display unit and one symmetric scale for every candidate in the selection.
  const compact = new Intl.NumberFormat("en-US", { maximumSignificantDigits: 4, signDisplay: "exceptZero" });
  function display(unit: string, extent: number) {
    const micro = unit === "ns" && extent >= 1000;
    return (value: number) => compact.format(value / (micro ? 1000 : 1)) + " " + (micro ? "µs" : esc(unit));
  }
  function ranges(c: Cohort, metric: string, workload: string) {
    const rows = c.cells.flatMap((cell, i) => cell.workload === workload ? [{ cell, i, e: get(cell, metric) }] : []);
    const first = rows.find(row => row.e)?.e;
    if (!first) return `<p>${name(metric)} · ${esc(workload)}: ${missing}</p>`;
    const bound = rows.reduce((max, { e }) => e ? Math.max(max, ...e.range.map(Math.abs)) : max, 0);
    const position = (v: number) => bound ? 50 + 50 * (v / bound) : 50;
    const value = display(first.unit, bound);
    const axis = bound ? `<span>${value(-bound)}</span><span>0</span><span>${value(bound)}</span>` : "All measured changes are zero";
    return `<div class="ranges" role="group" aria-label="${name(metric)} change, ${esc(workload)} vs ${esc(c.control)}">
      <div class="range-row axis"><span>Candidate</span><span class="scale">${axis}</span><span>Paired change</span></div>
      ${rows.map(({ cell, i, e }) => {
        const label = `<b>${esc(cell.candidate)}</b>`;
        if (!e) return `<button class="range-row" data-cell="${i}">${label}<span></span><span>${missing}</span></button>`;
        const [lo, hi] = e.range.map(position);
        const marks = e.pairs.length <= 8 ? e.pairs.map(p => `<i style="left:${position(p.delta)}%"></i>`).join("") : "";
        return `<button class="range-row" data-cell="${i}" title="${spread(e)} · ${e.pairs.length} runs">${label}
          <span class="track" aria-hidden="true"><span style="left:${lo}%;width:${hi-lo}%"></span>${marks}<em style="left:${position(e.delta)}%"></em></span>
          <span>${value(e.delta)} <small>${pct(e.percent)}</small><span class="sr"> · ${esc(e.direction)} · range ${spread(e)} · ${e.pairs.length} runs</span></span>
        </button>`;
      }).join("")}
      <p class="legend">Dot: paired median · Line: observed min–max, not a confidence interval. Ticks show individual runs for up to eight runs.</p>
    </div>`;
  }

  function matrix(c: Cohort, metric: string, workload: string) {
    const workloads = unique(c.cells.map(x => x.workload));
    const rows = new Map<string, Map<string, number>>();
    let max = 0;
    c.cells.forEach((cell, index) => {
      if (!rows.has(cell.candidate)) rows.set(cell.candidate, new Map());
      rows.get(cell.candidate)!.set(cell.workload, index);
      max = Math.max(max, Math.abs(get(cell, metric)?.delta ?? 0));
    });
    const column = (w: string) => w === workload ? "current" : "other";
    return `<div class="scroll"><table class="matrix"><caption>${name(metric)} · paired median change vs ${esc(c.control)}. Teal − / orange + · darker = larger absolute change from zero.</caption>
      <thead><tr><th scope="col">Candidate</th>${workloads.map(w => `<th scope="col" class="${column(w)}">${esc(w)}</th>`).join("")}</tr></thead>
      <tbody>${[...rows].map(([candidate, row]) => `<tr><th scope="row">${esc(candidate)}</th>${workloads.map(w => {
        const i = row.get(w);
        const e = i === undefined ? null : get(c.cells[i], metric);
        const tint = e && max ? Math.sqrt(Math.abs(e.delta) / max) * 0.42 : 0;
        const label = `${esc(candidate)}, ${esc(w)}, ${name(metric)}`;
        return `<td class="${column(w)}">${i === undefined ? missing : `<button data-cell="${i}" style="background:rgba(${e && e.delta < 0 ? '32,176,154' : '235,122,56'},${tint})">
          <span class="sr">${label}: </span>${e ? `<b>${delta(e)}</b><small>${esc(e.direction)} · ${esc(c.cells[i].recommendation.action)}</small><small class="arms">${arms(e)}</small>` : missing}</button>`}</td>`;
      }).join("")}</tr>`).join("")}</tbody></table></div>`;
  }

  function scatter(c: Cohort, workload: string, memory: string) {
    const rows = c.cells.flatMap((cell, i) => cell.workload === workload ? [{ cell, i,
      x: get(cell, "cpu"), y: get(cell, memory) }] : []);
    const points = rows.map((r, j) => ({ ...r, number: j + 1 })).filter(r => r.x && r.y);
    const extent = (axis: "x" | "y") => points.reduce((m, r) => {
      const e = r[axis]!;
      return Math.max(m, Math.abs(e.delta), ...e.range.map(Math.abs));
    }, 0);
    const mx = extent("x"), my = extent("y");
    const pos = (v: number, bound: number) => 50 + (bound ? v / bound * 50 : 0);
    const axis = (key: string, bound: number, unit: string) => `${name(key)} Δ · ${bound ? `±${num(bound)}` : "0"} ${esc(unit)}`;
    const frontier = memory === "retained";
    const plot = !points.length ? `<p>No matched CPU and ${name(memory)} measurements.</p>` : `
      <p>↙ Lower on both axes. Lines show paired ranges, not confidence intervals. Overlapping points share positions; select by number below.${frontier ? " Double ring = Pareto frontier." : ""}</p>
      <div class="plot"><b>↑ ${axis(memory, my, points[0].y!.unit)}</b>
      <div class="plane"><span class="origin">${esc(c.control)} · 0</span>
      ${points.map(({ x, y, i, cell, number }) => {
        const left = pos(x!.delta, mx), top = pos(-y!.delta, my);
        const start = pos(x!.range[0], mx), high = pos(-y!.range[1], my);
        const label = `${number}. ${esc(cell.candidate)}: CPU ${delta(x!)}, ${name(memory)} ${delta(y!)}${frontier ? ` · ${esc(cell.frontier)}` : ""}`;
        return `<i style="top:${top}%;left:${start}%;width:${pos(x!.range[1], mx) - start}%"></i>
          <i style="left:${left}%;top:${high}%;height:${pos(-y!.range[0], my) - high}%"></i>
          <button data-cell="${i}" class="point ${frontier ? esc(cell.frontier) : ""}" aria-label="${label}" title="${label}" style="left:${left}%;top:${top}%">${number}</button>`;
      }).join("")}</div><b>${axis("cpu", mx, points[0].x!.unit)} →</b></div>`;
    const measure = (e: Effect | null) => e ? `${delta(e)}<small>${spread(e)}</small>` : missing;
    return `${plot}<table class="points"><caption>${esc(workload)} vs ${esc(c.control)} · change and range${frontier ? " · CPU / retained Pareto status" : ""}</caption>
      <thead><tr><th>Candidate</th><th>CPU Δ</th><th>${name(memory)} Δ</th></tr></thead><tbody>
      ${rows.map(({ cell, i, x, y }, j) => `<tr><th scope="row"><button data-cell="${i}">${j + 1}. ${esc(cell.candidate)}</button>${frontier ? `<small>${esc(cell.frontier)}</small>` : ""}</th><td>${measure(x)}</td><td>${measure(y)}</td></tr>`).join("")}</tbody></table>`;
  }
  return { esc, name, get, signed, pct, delta, spread, arms, unique, display, ranges, matrix, scatter };
}
