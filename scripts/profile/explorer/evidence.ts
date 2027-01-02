import { adapt, identifier, Invalid, type Execution } from "./adapters";
import type { Cell, Cohort, DecisionReport, Effect, Recommendation } from "./model";
import { decide, metricUnit, parseOptions } from "./policy";

function median(values: number[]) {
  const sorted = values.toSorted((a, b) => a - b);
  return (sorted[Math.floor((values.length - 1) / 2)] + sorted[Math.floor(values.length / 2)]) / 2;
}
function effect(runs: Execution[], row: number, arm: number, metric: string): Effect {
  const pairs = runs.map(({ meta, rows }) => {
    const control = rows[row].values[0][metric],
      candidate = rows[row].values[arm][metric];
    const base = median(control),
      delta = median(candidate) - base;
    return { run: meta.id, control, candidate, delta, percent: base ? (100 * delta) / base : null };
  });
  const deltas = pairs.map((p) => p.delta);
  const low = Math.min(...deltas),
    high = Math.max(...deltas);
  return {
    unit: metricUnit(metric, runs[0].meta.provenance.unit),
    pairs,
    control: median(pairs.map((p) => median(p.control))),
    candidate: median(pairs.map((p) => median(p.candidate))),
    delta: median(deltas),
    percent: pairs.some((p) => p.percent === null) ? null : median(pairs.map((p) => p.percent!)),
    range: [low, high],
    direction: high < 0 ? "lower" : low > 0 ? "higher" : low === high ? "unchanged" : "mixed",
  };
}

// Compare boxes of observed paired deltas, not independent arm ranges or point estimates.
function frontier(cells: Cell[]) {
  type Point = { cell?: Cell; cpu: number[]; retained: number[] };
  const points: Point[] = [{ cpu: [0, 0], retained: [0, 0] }];
  for (const cell of cells) {
    const { cpu, retained } = cell.metrics;
    if (cpu && retained) points.push({ cell, cpu: cpu.range, retained: retained.range });
  }
  if (points.length === 1) return "unavailable";
  function dominates(a: Point, b: Point, best: number, worst: number) {
    return (
      a.cpu[best] <= b.cpu[worst] &&
      a.retained[best] <= b.retained[worst] &&
      (a.cpu[best] < b.cpu[worst] || a.retained[best] < b.retained[worst])
    );
  }
  function classify(p: Point) {
    if (cells[0].metrics.cpu!.pairs.length < 2) return "uncertain";
    const others = points.filter((o) => o !== p);
    if (others.some((o) => dominates(o, p, 1, 0))) return "dominated";
    if (others.some((o) => dominates(o, p, 0, 1))) return "uncertain";
    return "frontier";
  }
  for (const p of points) if (p.cell) p.cell.frontier = classify(p);
  return classify(points[0]);
}

function groups(runs: Execution[]) {
  const partitions = new Map<string, Execution[]>();
  const fields = new Map<string, Set<string>>();
  for (const r of runs.toSorted((a, b) => (a.meta.started ?? "~").localeCompare(b.meta.started ?? "~"))) {
    // Unknowns never match, even if the same metadata is absent from both reports.
    const dimensions = {
      fixture: r.title,
      revisions: r.meta.revisions,
      ...r.meta.provenance,
      work: r.rows.map((row) => [row.name, row.work]),
      metrics: Object.keys(r.rows[0].values[0]),
    };
    for (const [field, value] of Object.entries(dimensions)) {
      const distinct = fields.get(field) ?? new Set<string>();
      distinct.add(JSON.stringify(value));
      fields.set(field, distinct);
    }
    const key = r.limitations.length ? r.meta.id : JSON.stringify(dimensions);
    const group = partitions.get(key) ?? [];
    group.push(r);
    partitions.set(key, group);
  }
  const differences = [...fields].filter(([, values]) => values.size > 1).map(([field]) => field);
  if (partitions.size > 1) {
    const reason = differences.length ? `Different ${differences.join(", ")}.` : "Incomplete provenance.";
    for (const [first] of partitions.values())
      first.limitations.push(`Separate history: ${reason} Do not rank across cohorts.`);
  }
  return [...partitions.values()];
}

const pending: Recommendation = {
  action: "keep-control",
  headline: "",
  reasons: [],
  evidence: [],
  caveat: "",
  next: "",
};
function aggregate(runs: Execution[], index: number, options: ReturnType<typeof parseOptions>) {
  const first = runs[0];
  const cohort: Cohort = {
    id: `group-${index + 1}`,
    title: first.title,
    control: first.arms[0],
    runs: runs.map((r) => r.meta),
    limitations: [...first.limitations, "Headless diagnostic only. Observed ranges are not confidence intervals."],
    primary: null,
    cells: [],
    weighted: [],
    recommendation: pending,
  };
  first.rows.forEach((row, i) => {
    const cells = first.arms.slice(1).map((candidate, j): Cell => ({
      id: `${cohort.id}-a${j + 1}-w${i + 1}`,
      candidate,
      workload: row.name,
      work: row.work,
      metrics: Object.fromEntries(Object.keys(row.values[0]).map((k) => [k, effect(runs, i, j + 1, k)])),
      recommendation: pending,
      frontier: "unavailable",
      links: [],
    }));
    const control = frontier(cells);
    if (control !== "unavailable")
      cohort.limitations.push(`${row.name}: ${cohort.control} control is ${control} on CPU vs retained.`);
    cohort.cells.push(...cells);
  });
  if (!cohort.cells[0].metrics.retained)
    cohort.limitations.push("No retained heap measurement; CPU/retained frontier unavailable.");
  decide(cohort, options);
  return cohort;
}

export function buildReport(inputs: { id: string; data: unknown }[], options: unknown = {}): DecisionReport {
  const excluded: DecisionReport["excluded"] = [];
  const runs: Execution[] = [];
  const ids = new Map<string, number>(),
    identities = new Map<string, number>();
  for (const input of inputs) ids.set(input.id, (ids.get(input.id) ?? 0) + 1);
  for (const [i, input] of inputs.entries()) {
    let id = `input-${i + 1}`;
    try {
      id = identifier(input.id);
      if (ids.get(id)! > 1) throw new Invalid("Duplicate input ID");
      const run = adapt(id, input.data);
      identities.set(run.identity, (identities.get(run.identity) ?? 0) + 1);
      runs.push(run);
    } catch (error) {
      excluded.push({ input: id, reason: error instanceof Invalid ? error.message : "Malformed comparison" });
    }
  }
  const unique = runs.filter((run) => {
    if (identities.get(run.identity) === 1) return true;
    excluded.push({ input: run.meta.id, reason: "Duplicate execution date or undated launches" });
    return false;
  });
  const policy = parseOptions(options, unique);
  const cohorts = groups(unique).map((group, i) => aggregate(group, i, policy));
  return { schema: "rtipp.decision.v1", cohorts, excluded };
}
