import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { spread } from "../usage";
import { json, root, type Snapshot, version } from "./snapshot";
import { svg } from "./stacks";
import { stackChart, stackSummary } from "./stack-summary";

type Run = Snapshot["runs"][number];
type Ranked = [string, number][];
export function validate(s: Snapshot) {
  assert.equal(s.schema, version);
  assert(/^[a-f0-9]{40}$/.test(s.revision) && /^[a-f0-9]{64}$/.test(s.sha256));
  const { seconds, repeats, smoke } = s.context;
  assert(Number.isInteger(seconds) && seconds >= 6 && seconds % 3 === 0 && seconds <= 60 && smoke === seconds < 30);
  assert(s.runs.length === repeats && repeats >= 3 && repeats <= 20);
  assert(
    s.context.chip &&
      s.context.arch === "arm64" &&
      s.context.macOS &&
      s.context.power.powerSource &&
      s.context.rust &&
      s.context.instruments &&
      s.context.workload &&
      s.context.probe &&
      s.context.warmupMs === 4500 &&
      Number.isFinite(Date.parse(s.utc)),
  );
  for (const r of s.runs) {
    const n = seconds / 3;
    assert(
      Math.abs(r.ms - seconds * 1000) < 500 &&
        Number.isFinite(r.cpuPercent) &&
        r.cpuPercent >= 0 &&
        r.footprintBytes > 0 &&
        r.rssBytes > 0,
    );
    assert(
      r.encoded >= n &&
        r.ops.redraw.calls >= n &&
        r.ops.capture.calls === n &&
        r.ops.processLoop.calls === n &&
        r.ops.capture.units > 0 &&
        r.ops.capture.units === r.ops.processLoop.units,
    );
    for (const op of Object.values(r.ops))
      for (const k of ["calls", "units", "ns", "alloc", "realloc", "free", "requestedBytes"] as const)
        assert(Number.isSafeInteger(op[k]) && op[k] >= 0);
  }
  assert(s.profile.samples > 0 && s.profile.stages.Host?.count > 0 && Object.keys(s.profile.stages).length > 1);
  for (const rows of [s.profile.self, s.profile.subsystems, s.profile.paths, s.profile.inclusive]) {
    assert(
      rows.length &&
        rows.every(
          ([name, n]) => typeof name === "string" && Number.isSafeInteger(n) && n > 0 && n <= s.profile.samples,
        ),
    );
  }
  for (const rows of [s.profile.self, s.profile.subsystems, s.profile.paths])
    assert.equal(
      rows.reduce((n, [, v]) => n + v, 0),
      s.profile.samples,
    );
}

export function differential(a: Ranked, b: Ranked) {
  const before = new Map(a),
    after = new Map(b),
    changes = new Map<string, number>(),
    paths: Ranked = [];
  let width = 0;
  for (const path of new Set([...before.keys(), ...after.keys()])) {
    const x = before.get(path) ?? 0,
      y = after.get(path) ?? 0;
    const n = Math.max(x, y);
    width += n;
    paths.push([path, n]);
    let prefix = "";
    for (const f of path.split(";")) {
      prefix = prefix ? `${prefix};${f}` : f;
      changes.set(prefix, (changes.get(prefix) ?? 0) + y - x);
    }
  }
  return svg(
    paths,
    width,
    "CPU samples · width = union of path maxima · red more, green fewer, grey unchanged · not elapsed time",
    changes,
  );
}

export function compare(a: Snapshot, b: Snapshot) {
  validate(a);
  validate(b);
  assert.deepEqual(a.context, b.context, "Incompatible measurement conditions");
  const rowsA = a.runs.map((r) => r.ops.capture.units),
    rowsB = b.runs.map((r) => r.ops.capture.units);
  const warnings: string[] = [];
  if (a.context.smoke) warnings.push("Short smoke test only");
  if (a.sha256 === b.sha256 || a.revision === b.revision)
    warnings.push("Same executable or revision: noise control only");
  if (Math.abs(spread(rowsB).median / spread(rowsA).median - 1) > 0.05) warnings.push("Process volume changed by >5%");
  if (spread(a.runs.map((r) => r.encoded)).median !== spread(b.runs.map((r) => r.encoded)).median)
    warnings.push("Median encoded frame counts differ");
  const stats = (name: string, get: (r: Run) => number) => {
    const baseline = spread(a.runs.map(get)),
      candidate = spread(b.runs.map(get));
    const delta = candidate.median - baseline.median;
    const direction = warnings.length
      ? "control"
      : candidate.max! < baseline.min
        ? "lower"
        : candidate.min > baseline.max!
          ? "higher"
          : "overlap";
    return {
      name,
      baseline,
      candidate,
      delta,
      relativePercent: baseline.median ? (100 * delta) / baseline.median : null,
      direction,
    };
  };
  const metrics = [
    stats("CPU % one core", (r) => r.cpuPercent),
    stats("RSS MB", (r) => r.rssBytes / 1e6),
    stats("Footprint MB", (r) => r.footprintBytes / 1e6),
    stats("Successful captures", (r) => r.ops.capture.calls),
    stats("Rows / capture", (r) => r.ops.capture.units / r.ops.capture.calls),
    stats("Encoded frames", (r) => r.encoded),
  ];
  const loop = (s: Snapshot) =>
    s.runs.some((r) => {
      const op = r.ops.processLoop;
      return op.alloc + op.realloc + op.free > 0;
    })
      ? "CALLS OBSERVED"
      : "none observed";
  for (const name of ["processLoop", "capture", "redraw", "layout", "text", "paint", "atlas"]) {
    if (![...a.runs, ...b.runs].every((r) => r.ops[name]?.calls > 0)) continue;
    metrics.push(stats(`${name} calls / capture`, (r) => r.ops[name].calls / r.ops.capture.calls));
    for (const key of ["alloc", "realloc", "free", "requestedBytes", "ns"] as const)
      metrics.push(stats(`${name} ${key} / call`, (r) => r.ops[name][key] / r.ops[name].calls));
  }
  const diff = (a: Ranked, b: Ranked) => {
    const left = new Map(a),
      right = new Map(b);
    return [...new Set([...left.keys(), ...right.keys()])]
      .map((name) => {
        const baseline = left.get(name) ?? 0,
          candidate = right.get(name) ?? 0;
        return { name, baseline, candidate, delta: candidate - baseline };
      })
      .sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta));
  };
  const identity = (s: Snapshot) => ({ revision: s.revision, sha256: s.sha256, utc: s.utc, processLoop: loop(s) });
  return {
    schema: "rtipp.comparison.v1",
    baseline: identity(a),
    candidate: identity(b),
    context: a.context,
    warnings,
    metrics,
    stackSummary: stackSummary(a.profile, b.profile),
    subsystems: diff(a.profile.subsystems, b.profile.subsystems),
    self: diff(a.profile.self, b.profile.self),
    inclusive: diff(a.profile.inclusive, b.profile.inclusive),
  };
}

function report(c: ReturnType<typeof compare>) {
  const fmt = (n: number) => String(+n.toFixed(4));
  const range = (s: ReturnType<typeof spread>) => `${fmt(s.median)} [${fmt(s.min)}, ${fmt(s.max!)}]`;
  const lines = [
    "# rtipp · baseline → candidate",
    "",
    `${c.baseline.revision} → ${c.candidate.revision}`,
    `${c.context.chip} · ${c.context.workload} · ${c.context.repeats} × ${c.context.seconds}s per build`,
    "",
    ...c.warnings.map((x) => `**${x}**`),
    "",
    `Process loop Rust allocator: ${c.baseline.processLoop} → ${c.candidate.processLoop}`,
    "",
    "Median [min, max]. Direction requires disjoint ranges, not a significance test. Operations are inclusive; never add nested scopes.",
    "",
    "Metric | Baseline | Candidate | Δ | Relative | Range",
    "---|---:|---:|---:|---:|---",
    ...c.metrics.map(
      (r) =>
        `${r.name} | ${range(r.baseline)} | ${range(r.candidate)} | ${fmt(r.delta)} | ${r.relativePercent === null ? "—" : fmt(r.relativePercent) + "%"} | ${r.direction}`,
    ),
    "",
    "## CPU samples · separate trace, not call counts or exact durations",
  ];
  for (const key of ["subsystems", "self", "inclusive"] as const) {
    lines.push(
      "",
      `### ${key}`,
      "",
      "Function or group | Before | After | Δ",
      "---|---:|---:|---:",
      ...c[key]
        .slice(0, 10)
        .map(
          (r) =>
            `\`${r.name.replaceAll("|", "\\|").replaceAll("`", "'")}\` | ${r.baseline} | ${r.candidate} | ${r.delta}`,
        ),
    );
  }
  return lines.join("\n") + "\n";
}

export async function render(base: string) {
  const [a, b] = await Promise.all(["baseline", "candidate"].map((d) => Bun.file(`${base}/${d}/snapshot.json`).json()));
  const c = compare(a, b),
    md = report(c),
    dir = `${base}/comparison`;
  mkdirSync(dir, { recursive: true });
  await json(`${dir}/comparison.json`, c);
  await Bun.write(`${dir}/report.md`, md);
  await Bun.write(`${dir}/differential-flame.svg`, differential(a.profile.paths, b.profile.paths));
  await Bun.write(
    `${dir}/report.html`,
    `<!doctype html><meta charset=utf-8><title>rtipp · comparison</title><style>body{font:15px system-ui;margin:3%;color:#e2ebff;background:#121b28}a{color:#74dfcf}td,th{padding:5px 12px;border-bottom:1px solid #485060;overflow-wrap:anywhere}table{width:100%}strong{color:#ffc172}code{word-break:break-all}</style><a href="../baseline/timeline.html">Before timeline</a> · <a href="../candidate/timeline.html">After timeline</a> · <a href="differential-flame.svg">Differential flame</a> · <a href="comparison.json">JSON</a>
    <h1>Native snapshot comparison</h1>A · ${c.baseline.revision.slice(0, 9)} → B · ${c.candidate.revision.slice(0, 9)}
    ${c.warnings.map(w => `<strong> · ${Bun.escapeHTML(w)}</strong>`).join("")}
    <p>Separate CPU traces. Check the <a href="#metrics">repeated launch metrics</a> before drawing conclusions.</p>
    ${stackChart(c.stackSummary)}<div id="metrics">${Bun.markdown.html(md, { tables: true, noHtml: true })}</div>`,
  );
  return md;
}

if (import.meta.main) console.log(await render(root));
