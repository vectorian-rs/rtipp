import type { Cohort } from "./model";

// Only fixed diagnostics cross the boundary. Never echo a rejected value or an exception.
export class Invalid extends Error {}
export function requireValid(condition: unknown, reason: string): asserts condition {
  if (!condition) throw new Invalid(reason);
}
export function object(value: unknown, keys?: string[]): Record<string, unknown> {
  requireValid(value && typeof value === "object" && !Array.isArray(value), "Expected an object");
  if (keys)
    requireValid(
      Object.keys(value).every((k) => keys.includes(k)),
      "Unexpected field",
    );
  return value as Record<string, unknown>;
}
export function list(value: unknown): unknown[] {
  requireValid(Array.isArray(value), "Expected an array");
  return value;
}
export function identifier(value: unknown): string {
  requireValid(
    typeof value === "string" &&
      /^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}$/.test(value) &&
      !(value in Object.prototype),
    "Unsafe identifier",
  );
  return value;
}
export function label(value: unknown): string {
  requireValid(
    typeof value === "string" && /^[a-zA-Z0-9µ][a-zA-Z0-9µ .,:()+_-]{0,159}$/.test(value),
    "Unsafe label",
  );
  return value;
}
export function amount(value: unknown, integer = false): number {
  requireValid(
    typeof value === "number" &&
      value >= 0 &&
      value <= Number.MAX_SAFE_INTEGER &&
      (!integer || Number.isSafeInteger(value)) &&
      (value === 0 || value >= 1e-100),
    "Invalid measurement or threshold",
  );
  return value;
}
function revision(value: unknown) {
  requireValid(typeof value === "string" && /^[0-9a-f]{40}$/.test(value), "Invalid revision or probe hash");
  return value;
}

type Row = { name: string; work: string; values: Record<string, number[]>[] };
export type Execution = {
  meta: Cohort["runs"][number];
  title: string;
  arms: string[];
  rows: Row[];
  limitations: string[];
  identity: string;
};
const refreshCases = Array.from({ length: 10 }, (_, i) => `R${i}`).concat("scroll");
const paths = new Map([
  ["empty", [0, 0]],
  ["one", [1, 1]],
  ["sparse", [7, 7]],
  ["shared", [700, 35]],
  ["distinct", [700, 700]],
  ["large", [2000, 250]],
]);
const pathCounters = ["alloc", "realloc", "free", "bytes", "retained", "peak"];
const refreshCounters = ["alloc", "bytes", "rows", "keys"];

function legacy(d: Record<string, unknown>, run: Execution) {
  object(d, ["baseline", "head", "dirty", "settings", "seconds", "rows", "order", "files", "results"]);
  requireValid(
    d.order === "ABBA" &&
      d.rows === 700 &&
      JSON.stringify(d.files) === '["0-base.csv","1-head.csv","2-head.csv","3-base.csv"]',
    "Invalid ABBA order, files or fixture",
  );
  run.meta.revisions = [revision(d.baseline), revision(d.head)];
  run.arms = ["base", "head"];
  run.title = "Refresh · legacy ABBA";
  run.limitations.push(
    "Exploratory only: no recorded date, raw viewport, counter launches or full build and machine provenance.",
  );
  Object.assign(run.meta.provenance, {
    order: "ABBA",
    unit: "µs",
    rows: "700",
    cpu: "UI thread median of five laps",
  });
  const results = list(d.results);
  requireValid(results.length === refreshCases.length, "Incomplete ABBA fixture");
  run.rows = results.map((item, i) => {
    const row = object(item, [
      "case",
      "cpu",
      "signal",
      "base µs",
      "head µs",
      "Δ µs",
      "Δ alloc",
      "Δ bytes",
      "Δ rows built",
    ]);
    requireValid(row.case === refreshCases[i], "Duplicate, missing or reordered ABBA case");
    requireValid(
      typeof row.signal === "string" &&
        ["Higher CPU", "Lower CPU", "Overlap"].includes(row.signal) &&
        typeof row["Δ µs"] === "number" &&
        Number.isFinite(row["Δ µs"]),
      "Unmatched or unknown ABBA viewport",
    );
    for (const key of ["Δ alloc", "Δ bytes", "Δ rows built"]) {
      if (key in row) requireValid(Number.isFinite(row[key]), "Invalid or unmatched ABBA counter summary");
    }
    const cpu = list(row.cpu).map((v) => amount(v));
    requireValid(cpu.length === 4, "Incomplete ABBA launches");
    return {
      name: refreshCases[i],
      work: "700 rows; viewport unavailable",
      values: [{ cpu: [cpu[0], cpu[3]] }, { cpu: cpu.slice(1, 3) }],
    };
  });
}

function fixture(value: unknown, pathMode: boolean, provenance: Record<string, string>) {
  const w = object(
    value,
    pathMode ? ["verifiedAndDistinct", "scope", "cpu", "counters"] : ["rows", "work", "cpu", "counters"],
  );
  if (pathMode) {
    const inputs = object(w.verifiedAndDistinct, [...paths.keys()]);
    for (const [name, counts] of paths) {
      requireValid(
        JSON.stringify(inputs[name]) === JSON.stringify(counts),
        "Path work or distinct count mismatch",
      );
    }
    requireValid(
      w.scope === "post-verification build, read all full paths once, drop; no kernel, sorting or UI" &&
        w.cpu ===
          "rustc -O; thread ns per cycle averaged over floor(24000 / max(1, entries)) after one checked warmup" &&
        w.counters ===
          "separate instrumented cycle: alloc/realloc/free calls; bytes = cumulative requests; retained = live requested bytes after build; peak = max live requested bytes; not RSS",
      "Unknown path scope or measurement semantics",
    );
    provenance.scope = w.scope;
    provenance.verifiedAndDistinct = JSON.stringify(Object.fromEntries(paths));
  } else {
    requireValid(
      w.rows === 700 &&
        w.work === "viewport first…end" &&
        w.cpu === "thread µs, median of five laps" &&
        w.counters === "alloc includes realloc; requested bytes, row builds and key scans",
      "Unknown refresh fixture or measurement semantics",
    );
    provenance.scope = "700 rows, viewport first…end";
  }
  provenance.cpu = w.cpu;
  provenance.counters = w.counters;
}

function matrix(d: Record<string, unknown>, run: Execution) {
  object(d, [
    "schema",
    "started",
    "mode",
    "settings",
    "refs",
    "arms",
    "control",
    "launchesPerArm",
    "workload",
    "head",
    "dirty",
    "rust",
    "os",
    "chip",
    "probe",
    "unit",
    "floor",
    "policy",
    "comparisons",
    "launches",
    "traced",
    "build",
  ]);
  const pathMode = d.mode === "paths";
  requireValid(pathMode || d.mode === "refs", "Unknown matrix mode");
  requireValid(d.unit === (pathMode ? "ns" : "µs"), "CPU unit mismatch");
  requireValid(
    d.control != null && d.launchesPerArm != null && d.workload != null,
    "Missing matrix control, launch count or workload metadata",
  );
  const arms = list(d.arms).map(identifier);
  const n = arms.length;
  requireValid(
    n >= 2 && new Set(arms).size === n && arms[0] === d.control,
    "Duplicate arms or invalid control",
  );
  const launches = list(d.launches);
  requireValid(d.launchesPerArm === 2 * n && launches.length === 2 * n * n, "Incomplete matrix launches");
  const refs = list(d.refs).map(revision);
  requireValid(
    refs.length === (pathMode ? 0 : n) && new Set(refs).size === refs.length,
    "Missing or ambiguous arm revisions",
  );
  run.arms = arms;
  run.title = pathMode ? "Path storage" : "Refresh · refs";
  const { provenance: p } = run.meta;
  run.meta.revisions = pathMode ? (p.head ? [p.head] : []) : refs;
  if (d.started == null) run.limitations.push("Missing execution date.");
  else {
    requireValid(
      typeof d.started === "string" &&
        Number.isFinite(Date.parse(d.started)) &&
        new Date(d.started).toISOString() === d.started,
      "Invalid execution date",
    );
    run.meta.started = d.started;
  }
  for (const key of ["chip", "os", "rust", "probe"]) {
    if (d[key] == null || d[key] === "unknown" || d[key] === "unavailable")
      run.limitations.push(`Missing ${key} provenance.`);
    else p[key] = key === "probe" ? revision(d[key]) : label(d[key]);
  }
  requireValid(d.traced === undefined || typeof d.traced === "boolean", "Unknown tracing mode");
  p.tracing = d.traced ? "traced" : "untraced quick probe";
  p.build =
    d.build === undefined ? (pathMode ? "rustc -O" : "release, LTO off, 16 codegen units") : label(d.build);
  p.unit = pathMode ? "ns" : "µs";
  p.arms = arms.join(", ");
  p.order = `rotated mirrored, ${2 * n} launches per arm`;
  fixture(d.workload, pathMode, p);
  // Validate the producer’s rotation without loading quick-matrix’s native usage module.
  const armIndex = (i: number) => {
    const offset = i % (2 * n);
    return (Math.floor(i / (2 * n)) + Math.min(offset, 2 * n - 1 - offset)) % n;
  };
  const names = pathMode ? [...paths.keys()] : refreshCases;
  const counters = pathMode ? pathCounters : refreshCounters;
  let metrics: string[] | undefined;
  launches.forEach((value, index) => {
    const launch = object(value, ["arm", "cases"]);
    requireValid(launch.arm === arms[armIndex(index)], "Reordered or unmatched launch");
    const cases = list(launch.cases);
    requireValid(cases.length === names.length, "Incomplete workload fixture");
    cases.forEach((item, i) => {
      const sample = object(item, ["name", "work", "cpu", "counters"]);
      const name = names[i],
        work = sample.work;
      requireValid(
        sample.name === name && typeof work === "string",
        "Missing, duplicate or reordered workload",
      );
      if (pathMode) requireValid(work === String(paths.get(name)![0]), "Path work mismatch");
      else {
        const [first, end] = work.split("…").map(Number);
        requireValid(
          /^\d+…\d+$/.test(work) && end > first && end <= 700 && (i < 9 ? first === 0 : first > 4),
          "Invalid viewport",
        );
      }
      const counts = object(sample.counters, counters);
      metrics ??= counters.filter((k) => Object.hasOwn(counts, k));
      requireValid(Object.keys(counts).length === metrics.length, "Counter coverage changed");
      if (!index)
        run.rows.push({
          name,
          work,
          values: arms.map(() => Object.fromEntries(["cpu", ...metrics!].map((k) => [k, []]))),
        });
      const row = run.rows[i];
      requireValid(row.work === work, "Viewport or work drift");
      const values = row.values[armIndex(index)];
      values.cpu.push(amount(sample.cpu));
      for (const key of metrics) values[key].push(amount(counts[key], true));
      if (pathMode) {
        const { alloc, free, retained, peak, bytes } = counts;
        requireValid(
          (free === undefined || alloc === undefined || free === alloc) &&
            !(
              Number(retained) > Number(peak) ||
              Number(peak) > Number(bytes) ||
              Number(retained) > Number(bytes)
            ),
          "Inconsistent path counters",
        );
      }
    });
  });
}

export function adapt(id: string, data: unknown): Execution {
  const d = object(data);
  const provenance: Record<string, string> = {};
  const run: Execution = {
    meta: { id, started: null, revisions: [], provenance },
    title: "",
    arms: [],
    rows: [],
    limitations: [],
    identity: "",
  };
  if (d.head == null) run.limitations.push("Missing source revision.");
  else provenance.head = revision(d.head);
  requireValid(d.dirty == null || typeof d.dirty === "boolean", "Invalid source state");
  if (d.dirty !== false) run.limitations.push("Dirty or unknown source state.");
  provenance.dirty = String(d.dirty ?? "unknown");
  const settings = object(d.settings ?? {}, ["powerSource", "lowPowerMode"]);
  if (settings.lowPowerMode != null)
    requireValid(settings.lowPowerMode === 0 || settings.lowPowerMode === 1, "Invalid low power mode");
  if (settings.powerSource == null || settings.powerSource === "unknown" || settings.lowPowerMode == null)
    run.limitations.push("Incomplete power settings.");
  if (settings.powerSource != null) provenance.powerSource = label(settings.powerSource);
  if (settings.lowPowerMode != null) provenance.lowPowerMode = String(amount(settings.lowPowerMode, true));
  if (d.schema === "rtipp.quick.matrix.v1") matrix(d, run);
  else if (d.schema === undefined && d.order === "ABBA") legacy(d, run);
  else throw new Invalid("Unsupported comparison format");
  run.identity = run.meta.started ?? JSON.stringify([run.arms, run.rows]);
  return run;
}
