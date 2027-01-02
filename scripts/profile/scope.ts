import assert from "node:assert/strict";
import { basename, dirname, join, resolve } from "node:path";
import { readdirSync } from "node:fs";
import { correlate, type Trace } from "./native";
import { stackChart, stackSummary } from "./stack-summary";
import { attribution } from "./snapshot";
import { evidence } from "../scroll/frames";

type Run = ReturnType<typeof evidence>;
type Span = [string, number, number];

// Probe time in µs. Use the same previous successful draw boundary as the scroll report.
function markers(raw: string, run: Run) {
  const lines = raw.trim().split("\n");
  const rows = (tag: string) =>
    lines.filter((l) => l.startsWith(tag + " ")).map((l) => l.split(" ").slice(1).map(Number));
  const updates = rows("update"),
    adoptions = rows("adopt"),
    published = new Map(rows("snapshot").map(([id, t]) => [id, t]));
  assert(published.size === rows("snapshot").length, "Duplicate snapshot publication");
  const firstRows = new Map(rows("first_row").map(([seq, t]) => [seq, t]));
  const reorders = rows("reorder");
  const phases = new Map<number, Span[]>();
  const open = new Map<string, number[]>();
  for (const line of lines) {
    if (!line.startsWith("stage ")) continue;
    const [, id, name, value] = line.split(" "),
      t = Number(value),
      key = id + name;
    const stack = open.get(key) ?? [];
    if (t < 0) stack.push(-t);
    else {
      const start = stack.pop();
      if (start !== undefined && start <= t) {
        const spans = phases.get(+id) ?? [];
        spans.push([name, start, t]);
        phases.set(+id, spans);
      }
    }
    open.set(key, stack);
  }
  return run.moves.map((m) => {
    const start = m.end - m.redraw;
    const previous = start - m.betweenDraws;
    const spans: Span[] = [
      ["Redraw", start, m.end],
      ...(phases.get(m.seq) ?? []).filter(([, a, b]) => a >= start && b <= m.end),
      ["Presented", m.at, m.at],
    ];
    for (const [seq, at] of m.outstanding) spans.push(["Earlier #" + seq + " presented", at, at]);
    const polls = updates.filter(([t]) => t > previous && t <= m.end);
    for (const [t, elapsed] of polls) spans.push(["Poll", t, t + elapsed]);
    const matched = adoptions.filter(([id, a, b]) => run.linked ? id === m.snapshot :
      polls.some(([t, elapsed]) => a >= t && b <= t + elapsed + 1));
    let pathUs: number | null = null;
    if (m.snapshot !== null) assert(matched.length === 1, "Missing or ambiguous adoption");
    for (const [id, a, b] of matched) {
      const captures = run.collections.filter(([t]) => t === id), pub = published.get(id);
      assert(captures.length === 1 && id <= captures[0][1] && captures[0][1] <= a && a <= b, "Invalid capture → adoption marker");
      spans.push(["Capture", id, captures[0][1]], ["Adoption", a, b]);
      if (pub !== undefined) {
        assert(pub >= captures[0][1] && pub <= a, "Invalid snapshot publish time");
        spans.push(["Published", pub, pub]);
      }
      for (const [t, u] of reorders) if (t >= a && u <= b) spans.push(["Reorder", t, u]);
      if (m.snapshot !== null) {
        assert(pub !== undefined && b <= m.end, "Incomplete snapshot path");
        spans.push(["Until adoption · unknown", pub, a]);
        const submits = spans.filter(([name]) => name === "Submit");
        if (submits.length === 1) {
          assert(b <= submits[0][1] && submits[0][2] <= m.at, "Invalid submission order");
          pathUs = m.at - id;
        }
      }
    }
    if (!run.linked && !matched.length) for (const [t] of polls) {
      const prior = run.collections.findLast(([, b]) => b <= t);
      if (prior) spans.push(["Prior capture?", prior[0], prior[1]]);
    }
    if (m.at > m.end) spans.push(["After redraw · unknown", m.end, m.at]);
    const row = firstRows.get(m.seq);
    if (row !== undefined) spans.push(["First row build", row, row]);
    const captures = spans.filter(([name]) => name === "Capture" || name === "Prior capture?");
    const refreshUs =
      !run.linked && captures.length === 1 && polls.length === 1
        ? m.at - captures[0][1]
        : null;
    return { ...m, pathUs, refreshUs, spans: spans.sort((a, b) => a[1] - b[1]) };
  });
}

export function prepare(trace: Trace, raw?: string, paused = false) {
  const { cpu, metal = [] } = trace;
  assert(
    cpu.length &&
      cpu.every(
        (s) =>
          Number.isSafeInteger(s.at) &&
          typeof s.thread === "string" &&
          s.frames.length &&
          s.frames.every((f) => typeof f === "string"),
      ),
    "Expected symbolicated running CPU samples",
  );
  assert(
    metal.every(
      (m) => Number.isSafeInteger(m.at) && Number.isSafeInteger(m.ns) && m.ns > 0 && typeof m.stage === "string",
    ),
  );
  const states = trace.mainStates ?? [];
  assert(states.every(({ at, ns, state }, i) => Number.isSafeInteger(at) && at >= 0 && Number.isSafeInteger(ns) &&
    ns > 0 && Number.isSafeInteger(at + ns) && typeof state === "string" && state &&
    (!i || at >= states[i - 1].at + states[i - 1].ns)), "Invalid or overlapping scheduler intervals");
  const run = raw ? evidence(raw, true, cpu, paused) : null;
  const clock = run?.clock;
  const offset = (clock?.offsetUs ?? 0) * 1000;
  const uncertaintyUs = clock ? Math.max(...clock.offsets.map((t) => Math.abs(t - clock.offsetUs))) : null;
  return {
    cpu: cpu.map((s) => ({ ...s, at: s.at + offset })).sort((a, b) => a.at - b.at),
    mainStates: states.map((s) => ({ ...s, at: s.at + offset })),
    metal: correlate(metal).map((m) => ({ ...m, at: m.at + offset })),
    scope: {
      clock,
      uncertaintyUs,
      skipped: run?.skipped ?? [],
      linked: run?.linked ?? false,
      moves: run ? markers(raw!, run) : [],
      collections: run?.collections.filter(([a]) => a >= 5_500_000 && a < 11_500_000) ?? [],
    },
  };
}

async function recording(path: string) {
  const file = Bun.file(path),
    dir = path.endsWith(".json") || path.endsWith(".html") ? dirname(path) : path;
  const standalone = path !== dir && basename(path) !== "timeline.json";
  const input = standalone ? file : Bun.file(join(dir, "timeline.json"));
  const source = await input.text();
  // Read only the payload from an existing snapshot explorer, never execute its scripts.
  const trace = JSON.parse(path.endsWith(".html") ? (source.match(/const data = (.+);\n/)?.[1] ?? "") : source);
  const log = Bun.file(join(dir, "events.log"));
  const raw = !standalone && (await log.exists()) ? await log.text() : undefined;
  let settings;
  if (raw !== undefined) {
    assert(raw.trim(), "Empty frame log");
    const variant = basename(dir).replace(/^\d+-/, "");
    const builds = readdirSync(dirname(dir)).filter((n) => n.startsWith(variant + "-"));
    assert.equal(builds.length, 1, "Keep the unique sibling build settings with this run");
    settings = await Bun.file(join(dirname(dir), builds[0], "settings.json")).json();
    assert(
      ["trace", "metal", "trace-paused", "scheduler-paused"].includes(settings.mode) && settings.variant === variant,
      "Expected traced scripted motion",
    );
  }
  const hash = (s: string) => new Bun.CryptoHasher("sha256").update(s).digest("hex");
  const data = prepare(trace, raw, settings?.mode === "trace-paused" || settings?.mode === "scheduler-paused");
  const provenance = {
    source: basename(dirname(dir)) + "/" + basename(dir) + "/" + basename(input.name!),
    traceHash: hash(source),
    eventsHash: raw && hash(raw),
    settings,
  };
  return { ...data, provenance };
}

export type Recording = Awaited<ReturnType<typeof recording>>;

export async function renderScope(paths: string[]) {
  assert(paths.length === 1 || paths.length === 2, "Expected RUN_DIRECTORY | TRACE_FILE [SECOND_RECORDING]");
  const files = paths.map((p) => resolve(p));
  const records = await Promise.all(files.map(recording));
  const template = await Bun.file(`${import.meta.dir}/timeline.html`).text();
  const panel = await Bun.file(`${import.meta.dir}/scope.html`).text();
  const bundle = await Bun.build({ entrypoints: [join(import.meta.dir, "scope-client.ts")], target: "browser" });
  const script = await bundle.outputs[0].text();
  const pages = records.map(
    (record) =>
      template
        .replace("<!-- SCOPE -->", () => panel)
        .replace("TRACE_JSON", () => JSON.stringify(record).replaceAll("<", "\\u003c")) +
      `<script type="module">${script}</script>`,
  );
  const html =
    pages.length === 1
      ? pages[0]
      : `<!doctype html><meta charset="utf-8"><title>rtipp · A / B</title><style>body{background:#101622;color:white;font:14px system-ui}iframe{width:50%;height:92vh;border:none}</style>A / B · independent clocks and selections. Check provenance, workload, sampling mode and exposure before comparing; no automatic attribution.
        <p>A · ${Bun.escapeHTML(records[0].provenance.source)} → B · ${Bun.escapeHTML(records[1].provenance.source)}</p>
        <details open><summary>Whole recordings · independent of selections below</summary>${stackChart(stackSummary(attribution(records[0]), attribution(records[1])))}</details>` +
        pages.map((p, i) => `<iframe title="${i ? "B" : "A"}" srcdoc="${Bun.escapeHTML(p)}"></iframe>`).join("");
  const dir = /\.(json|html)$/.test(files[0]) ? dirname(files[0]) : files[0];
  const out = join(dir, pages.length === 1 ? "flamescope.html" : "flamescope-pair.html");
  assert(!files.includes(out), "Do not overwrite a recording");
  await Bun.write(out, html);
  return out;
}
if (import.meta.main) console.log(await renderScope(Bun.argv.slice(2)));
