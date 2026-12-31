import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { compare, differential, render } from "./compare";
import { operations } from "./measure";
import { correlate, parse } from "./native";
import { attribution, type Snapshot, version, json } from "./snapshot";

const tick = `op processLoop 1 4 25 3 0 1 42
op capture 1 4 50 5 0 2 80
op redraw 1 1 32 7 0 1 80
encoded\n`;

test("loop counters survive aggregation; lost captures, empty rows and missing renders invalidate a run", () => {
  const { ops } = operations(tick.repeat(2), 2);
  expect(ops.processLoop).toEqual({ calls: 2, units: 8, ns: 50, alloc: 6, realloc: 0, free: 2, requestedBytes: 84 });
  for (const invalid of [
    tick,
    tick.repeat(2).replace("encoded\n", ""),
    tick.repeat(2).replace("capture 1 4", "capture 1 0"),
  ])
    expect(() => operations(invalid, 2)).toThrow();
});

const tables = ["metal-application-command-buffer-submissions", "time-profile", "metal-gpu-intervals"];
const xml = `<node xpath='table[1]'><row><start-time id="1">10</start-time><duration id="2">40</duration><process id="3"><pid id="4">55</pid></process><metal-command-buffer-id id="5">900</metal-command-buffer-id></row></node>
<node xpath='table[2]'><row><sample-time id="6">9</sample-time><thread id="7" fmt="Main Thread 0x7 (rtipp, pid: 55)"/><process ref="3"/><thread-state id="8">Running</thread-state><weight id="9">1000000</weight><backtrace id="10"><frame id="11" name="free"/><frame id="12" name="rune_text::shape"/><frame ref="12"/></backtrace></row><row><process ref="99"/></row></node>
<node xpath='table[3]'><row><start-time id="13">90</start-time><duration ref="2"/><gpu-channel-name id="14">Vertex</gpu-channel-name><gpu-state id="15">Active</gpu-state><process ref="3"/><metal-command-buffer-id ref="5"/></row></node>`;
const trace = parse(xml, 55, tables);
test("headless CPU trace requires explicit opt-in and does not invent Metal intervals", () => {
  const cpu = xml.split("\n")[1].replace('<process ref="3"/>', '<process id="3"><pid id="4">55</pid></process>');
  expect(parse(cpu, 55, tables, true)).toEqual({ cpu: trace.cpu, metal: [] });
  const states = `<node xpath='table[4]'><row><thread ref="7"/><process ref="3"/><start-time id="13">5</start-time><duration id="14">4</duration><thread-state ref="8"/></row><row><thread ref="77"/><process ref="3"/></row></node>`;
  expect(() => parse(cpu, 55, tables, "system")).toThrow();
  expect(parse(cpu + states, 55, [...tables, "thread-state"], "system").mainStates).toEqual([
    { at: 5, ns: 4, state: "Running" },
  ]);
  expect(() => parse(cpu, 55, tables)).toThrow();
  expect(() => parse(cpu, 56, tables, true)).toThrow();
});
test("resolve shared trace references, filter unrelated processes, count recursion once and require matched GPU work", () => {
  expect(trace.cpu[0].frames).toEqual(["rune_text::shape", "rune_text::shape", "free"]);
  const profile = attribution(trace);
  expect(profile.self).toEqual([["free", 1]]);
  expect(profile.inclusive).toContainEqual(["rune_text::shape", 1]);
  expect(profile.subsystems).toEqual([["text", 1]]);
  expect(profile.stages.Vertex.ns).toBe(40);
  expect(() => parse(xml.replace('ref="5"', 'id="77">42</metal-command-buffer-id'), 55, tables)).toThrow();
});
test("commit gap uses the first active stage of a unique target submission", () => {
  const [host, vertex] = trace.metal;
  expect(host.toGpuNs).toBe(40);
  expect(correlate([host, { ...vertex, at: 150, stage: "Fragment" }, vertex])[0].toGpuNs).toBe(40);
  expect(correlate([host, { ...vertex, at: 50 }])[0].toGpuNs).toBe(0);
  expect(correlate([host, { ...vertex, at: 49 }])[0].toGpuNs).toBeNull();
  expect(correlate([host, { ...vertex, buffer: "other" }])[0].toGpuNs).toBeNull();
  expect(correlate([host, host, vertex]).slice(0, 2).map((m) => m.toGpuNs)).toEqual([null, null]);
  expect(() => parse(xml.replace('Active</gpu-state>', 'Idle</gpu-state>'), 55, tables)).toThrow("No unambiguous");
  expect(() => parse(xml.replace('<process ref="3"/><metal-', '<process ref="99"/><metal-'), 55, tables)).toThrow("No unambiguous");
});
function fixture(id: string, cpu: number[]): Snapshot {
  return {
    schema: version,
    revision: id.repeat(40),
    sha256: id.repeat(64),
    utc: new Date().toISOString(),
    context: {
      chip: "fixture",
      arch: "arm64",
      macOS: "15",
      instruments: "26",
      rust: "test",
      power: { powerSource: "AC", lowPowerMode: 0 },
      probe: "test",
      workload: "test",
      smoke: false,
      warmupMs: 4500,
      seconds: 30,
      repeats: 3,
    },
    profile: attribution(trace),
    runs: cpu.map((cpuPercent) => ({
      cpuPercent,
      ms: 30000,
      rssBytes: 100,
      footprintBytes: 80,
      ...operations(tick.repeat(10), 10),
    })),
  };
}

test("distinguish disjoint ranges, overlap and controls; refuse mismatched power and dropped samples", () => {
  const a = fixture("a", [4, 6, 5]),
    b = fixture("b", [3, 1, 2]);
  const result = compare(a, b);
  expect(result.metrics[0]).toMatchObject({ delta: -3, relativePercent: -60, direction: "lower" });
  expect(result.metrics[1].direction).toBe("overlap");
  expect(result.metrics.find((r) => r.name === "processLoop realloc / call")?.relativePercent).toBeNull();
  expect(compare(a, a).metrics[0].direction).toBe("control");
  b.context.power.lowPowerMode = 1;
  expect(() => compare(a, b)).toThrow();
  b.context.power.lowPowerMode = 0;
  b.runs[0].ops.capture.calls--;
  expect(() => compare(a, b)).toThrow();
});

test("stack summary weights paths by observations and compares shares, not raw sample deltas", () => {
  const a = fixture("a", [4, 6, 5]), b = fixture("b", [3, 1, 2]);
  const profile = (names: string[]) => attribution({ metal: trace.metal, cpu: names.map(name => ({
    ...trace.cpu[0], frames: name === "deep" ? Array(12).fill(name) : [name],
  })) });
  a.profile = profile(["old", "deep", "deep", "deep"]);
  b.profile = profile(["new", "new", "deep", "deep", "deep", "deep", "deep", "deep"]);
  const s = compare(a, b).stackSummary;
  expect(s.baseline).toEqual({ samples: 4, p50: 12, p95: 12, max: 12 });
  expect(s.bins[0]).toEqual({ start: 1, end: 2, a: 1, b: 2 });
  expect(s.bins.at(-1)).toEqual({ start: 11, end: 12, a: 3, b: 6 });
  expect(s.leaves.map(r => [r.name, r.deltaPP])).toEqual([["new", 25], ["old", -25], ["deep", 0]]);
});

test("reports keep removed and new paths, escaped names and zero signed parent deltas", async () => {
  const svg = differential([["root;<old>", 3]], [["root;new", 3]]);
  expect(svg).toContain("&lt;old&gt; · Δ -3");
  expect(svg).toContain("new · Δ 3");
  expect(svg).toContain("root · Δ 0");
  const dir = mkdtempSync(`${tmpdir()}/rtipp-test-`);
  try {
    await json(`${dir}/baseline/snapshot.json`, fixture("a", [3, 4, 5]));
    await json(`${dir}/candidate/snapshot.json`, fixture("b", [1, 2, 2]));
    const md = await render(dir);
    expect(md).toContain("CALLS OBSERVED");
    expect(await Bun.file(`${dir}/comparison/report.html`).text()).toContain("Largest self-share differences");
    for (const f of ["report.md", "report.html", "comparison.json", "differential-flame.svg"])
      expect(Bun.file(`${dir}/comparison/${f}`).size).toBeGreaterThan(0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
