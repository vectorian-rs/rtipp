import { expect, test } from "bun:test";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { explore } from "../explore";
import { buildReport } from "./evidence";
import { example } from "./example";
import { markdown } from "./markdown";

const head = "a".repeat(40),
  baseline = "b".repeat(40),
  probe = "c".repeat(40);
const settings = { powerSource: "AC Power", lowPowerMode: 0 };
const verifiedAndDistinct = {
  empty: [0, 0],
  one: [1, 1],
  sparse: [7, 7],
  shared: [700, 35],
  distinct: [700, 700],
  large: [2000, 250],
};
const names = Array.from({ length: 10 }, (_, i) => `R${i}`).concat("scroll");
function matrix(day: number, base = 100, candidate = 70, refresh = false, third = false) {
  const arms = third ? ["map", "sized", "trie"] : ["map", "sized"];
  const order = third ? "012210120021201102" : "01101001";
  const launches = [...order].map((index) => ({
    arm: arms[+index],
    cases: (refresh ? names : Object.keys(verifiedAndDistinct)).map((name, i) => ({
      name,
      work: refresh ? (i < 9 ? "0…12" : "11…23") : String(Object.values(verifiedAndDistinct)[i][0]),
      cpu: [base, candidate, 110][+index],
      counters: (refresh
        ? { alloc: 10, bytes: 800, rows: 4, keys: 700 }
        : {
            alloc: 10,
            free: 10,
            realloc: 0,
            bytes: 800,
            retained: [100, 80, 120][+index],
            peak: 300,
          }) as Record<string, number>,
    })),
  }));
  return {
    id: `run-${day}`,
    data: {
      schema: "rtipp.quick.matrix.v1",
      started: new Date(Date.UTC(2026, 0, day)).toISOString(),
      mode: refresh ? "refs" : "paths",
      settings: { ...settings },
      refs: refresh ? [baseline, head] : [],
      arms,
      control: arms[0],
      launchesPerArm: arms.length * 2,
      workload: refresh
        ? {
            rows: 700,
            work: "viewport first…end",
            cpu: "thread µs, median of five laps",
            counters: "alloc includes realloc; requested bytes, row builds and key scans",
          }
        : {
            verifiedAndDistinct: structuredClone(verifiedAndDistinct),
            scope: "post-verification build, read all full paths once, drop; no kernel, sorting or UI",
            cpu: "rustc -O; thread ns per cycle averaged over floor(24000 / max(1, entries)) after one checked warmup",
            counters:
              "separate instrumented cycle: alloc/realloc/free calls; bytes = cumulative requests; retained = live requested bytes after build; peak = max live requested bytes; not RSS",
          },
      head,
      dirty: false,
      rust: "rustc 1.99.1 (abc 2026-01-01)",
      os: "15.7.7",
      chip: "Invented chip",
      probe,
      unit: refresh ? "µs" : "ns",
      comparisons: [{ decision: "Reject" }],
      launches,
    },
  };
}
function abba() {
  return {
    id: "legacy",
    data: {
      baseline,
      head,
      dirty: false,
      settings,
      seconds: 1,
      rows: 700,
      order: "ABBA",
      files: ["0-base.csv", "1-head.csv", "2-head.csv", "3-base.csv"],
      results: names.map((name) => ({
        case: name,
        cpu: [10, 9, 2, 12],
        signal: "Overlap",
        "Δ µs": 99,
        "Δ alloc": -4,
      })),
    },
  };
}
const primary = { workload: "large", metric: "cpu", absolute: 10, percent: 5, unit: "ns" };
const checks = [1, 2, 3].map((i) => ({
  run: `run-${i}`,
  candidate: "sized",
  name: "identity",
  passed: true,
}));
const options = { primary, requiredChecks: ["identity"], checks: checks.slice(0, 2) };
const guardrails = [{ workload: "one", metric: "cpu", unit: "ns", maxIncrease: 10 }];
const weights = {
  source: "invented",
  ratesPerSecond: { empty: 0, one: 1, sparse: 0, shared: 0, distinct: 0, large: 10 },
};
const inputs = () => [matrix(1), matrix(2)];
function regression(day: number) {
  const input = matrix(day);
  for (const l of input.data.launches) if (l.arm === "sized") l.cases[1].cpu = 130;
  return input;
}

test("legacy ABBA uses outer controls, never cached deltas or invented counter launches", () => {
  const run = abba();
  const c = buildReport([run]).cohorts[0];
  expect(c.cells[0].metrics.cpu).toMatchObject({
    unit: "µs",
    control: 11,
    candidate: 5.5,
    delta: -5.5,
    percent: -50,
  });
  expect(c.cells[0].metrics.alloc).toBeUndefined();
  expect(c.limitations.join()).toContain("Exploratory");
  run.data.results[2].signal = "Check viewport";
  expect(buildReport([run]).excluded[0].reason).toContain("viewport");
  run.data.results[2].signal = "Overlap";
  run.data.files.reverse();
  expect(buildReport([run]).cohorts).toHaveLength(0);
});

test("execution medians precede aggregation, directions include ties, and dates align raw pairs", () => {
  const a = matrix(1, 10, 8),
    b = matrix(2, 100, 70),
    c = matrix(3, 10000, 9);
  a.data.launches[0].cases[0].cpu = 1e9;
  const effect = buildReport([c, b, a]).cohorts[0].cells[0].metrics.cpu!;
  expect(effect).toMatchObject({
    control: 100,
    candidate: 9,
    delta: -30,
    percent: -30,
    range: [-9991, -2],
    direction: "lower",
  });
  expect(effect.pairs.map((p) => p.run)).toEqual([a.id, b.id, c.id]);
  expect(effect.pairs[0].control).toEqual([1e9, 10, 10, 10]);
  const zero = buildReport([matrix(1, 0, 5), matrix(2, 5, 5)]).cohorts[0].cells[0].metrics.cpu!;
  expect(zero.percent).toBeNull();
  expect(zero.pairs.map((p) => p.percent)).toEqual([null, 0]);
  expect(zero.direction).toBe("mixed");
});

test("reject malformed, ambiguous, reordered, unsafe and confounded evidence without echoing it", () => {
  const mutations: ((d: ReturnType<typeof matrix>["data"]) => void)[] = [
    (d) => d.launches.pop(),
    (d) => (d.launches[0].arm = "sized"),
    (d) => d.launches[0].cases.reverse(),
    (d) => (d.launches[0].cases[1].name = "empty"),
    (d) => (d.launches[0].cases[0].work = "11"),
    (d) => (d.launches[0].cases[0].cpu = -1),
    (d) => (d.launches[0].cases[0].cpu = NaN),
    (d) => (d.launches[0].cases[0].counters.bytes = Infinity),
    (d) => d.launches[0].cases[0].counters.free++,
    (d) => delete d.launches[0].cases[0].counters.peak,
    (d) => (d.arms[1] = "map"),
    (d) => (d.arms[1] = "<private>"),
    (d) => (d.unit = "ms"),
    (d) => (d.schema = "v2"),
    (d) => (d.control = "sized"),
    (d) => (d.started = "yesterday"),
    (d) => d.workload.verifiedAndDistinct!.large[1]++,
    (d) => (d.workload.cpu = "wall ms"),
    (d) => (d.probe = "<private>"),
  ];
  for (const mutate of mutations) {
    const run = matrix(1);
    mutate(run.data);
    const report = buildReport([run]);
    expect(report.excluded).toHaveLength(1);
    expect(JSON.stringify(report)).not.toContain("private");
  }
  expect(buildReport([]).cohorts).toEqual([]);
  expect(buildReport([{ id: "../../private", data: null }]).excluded[0].input).toBe("input-1");
  expect(buildReport([matrix(1), matrix(1)]).excluded).toHaveLength(2);
  expect(buildReport([matrix(1), { ...matrix(1), id: "copy" }]).excluded).toHaveLength(2);
});

test("history separates incompatible revisions, environment, tracing, source state and work", () => {
  const runs = Array.from({ length: 10 }, (_, i) => matrix(i + 1));
  runs[1].data.head = baseline;
  runs[2].data.chip = "Other";
  runs[3].data.probe = head;
  runs[4].data.settings.lowPowerMode = 1;
  Object.assign(runs[5].data, { traced: true });
  runs[6].data.dirty = true;
  runs[7].data.dirty = true;
  Reflect.deleteProperty(runs[8].data, "chip");
  Reflect.deleteProperty(runs[9].data, "chip");
  expect(buildReport(runs).cohorts).toHaveLength(10);
  const a = matrix(11, 5, 3, true),
    b = matrix(12, 5, 3, true);
  for (const l of b.data.launches) l.cases[0].work = "0…13";
  expect(buildReport([a, b]).cohorts).toHaveLength(2);
  b.data.launches[0].cases[0].work = "0…12";
  expect(buildReport([b]).excluded[0].reason).toContain("drift");
});

test("no ranking without primary, repeats, checks, units, agreement and materiality", () => {
  const decision = (data = inputs(), policy: unknown = options) =>
    buildReport(data, policy).cohorts[0].recommendation;
  expect(decision(inputs(), {}).reasons).toContain("select-primary");
  expect(decision([matrix(1)], { ...options, checks: [checks[0]] }).reasons).toContain(
    "insufficient-repeats",
  );
  expect(decision(inputs(), { ...options, checks: [] }).reasons).toContain("check-missing");
  expect(decision(inputs(), { ...options, primary: { ...primary, unit: "µs" } }).reasons).toContain(
    "primary-unavailable",
  );
  expect(decision([matrix(1), matrix(2, 100, 101)]).reasons).toContain("conflicting-directions");
  expect(decision([matrix(1), matrix(2, 100, 91)]).reasons).toContain("below-threshold");
  expect(decision([matrix(1), matrix(2, 1000, 990)]).reasons).toContain("below-threshold");
  expect(decision().action).toBe("verify");
  expect(
    decision(inputs(), { ...options, checks: [checks[0], { ...checks[1], passed: false }] }).action,
  ).toBe("reject");
  expect(() => decision(inputs(), { ...options, guardrails: null })).toThrow();
  expect(() => decision(inputs(), { ...options, checks: [...checks.slice(0, 2), checks[0]] })).toThrow();
});

test("explicit non-CPU outcomes, optional measurements and unit mismatches fail closed", () => {
  const runs = inputs();
  const retained = { ...primary, metric: "retained", unit: "B" };
  const policy = { ...options, primary: retained };
  expect(buildReport(runs, policy).cohorts[0].recommendation.action).toBe("verify");
  for (const r of runs)
    for (const launch of r.data.launches) for (const row of launch.cases) delete row.counters.retained;
  expect(buildReport(runs, policy).cohorts[0].recommendation.reasons).toContain("primary-unavailable");
  const guard = {
    ...options,
    guardrails: [{ workload: "large", metric: "retained", unit: "B", maxIncrease: 0 }],
  };
  expect(buildReport(runs, guard).cohorts[0].recommendation.reasons).toContain("guardrail-unavailable");
  expect(() => buildReport(runs, { primary: { ...retained, unit: "count" } })).toThrow();
  expect(() => buildReport(runs, { weights: { ...weights, ratesPerSecond: { one: -1 } } })).toThrow();
});

test("offline exports agree and reject missing or escaping local evidence", async () => {
  const dir = mkdtempSync(tmpdir() + "/rtipp-explore-");
  try {
    const out = dir + "/report";
    const policy = dir + "/policy.json";
    const dirs = inputs().map((r) => dir + "/" + r.id);
    for (const r of inputs()) await Bun.write(dir + "/" + r.id + "/comparison.json", JSON.stringify(r.data));
    const links = [
      {
        run: "run-1",
        candidate: "sized",
        workload: "large",
        label: "Source",
        href: "source.txt#L1",
        association: "inferred",
      },
    ];
    await Bun.write(policy, JSON.stringify({ ...options, links }));
    const args = ["--out", out, "--policy", policy, ...dirs];
    await expect(explore(args)).rejects.toThrow();
    symlinkSync(policy, out + "/source.txt");
    await expect(explore(args)).rejects.toThrow("inside the output directory");
    rmSync(out + "/source.txt");
    await Bun.write(out + "/source.txt", "Invented source");
    const { report, output } = await explore(args);
    const html = await Bun.file(output).text();
    expect(JSON.parse(html.split('id="report">')[1].split("</script>")[0])).toEqual(report);
    expect(await Bun.file(out + "/decision.json").json()).toEqual(report);
    expect(await Bun.file(out + "/decision.md").text()).toBe(markdown(report));
    expect(report.cohorts[0].recommendation.action).toBe("verify");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("decisions stay candidate-specific, even when one arm fails correctness", () => {
  const runs = [1, 2].map((day) => matrix(day, 100, 70, false, true));
  const results = [
    ...options.checks,
    ...options.checks.map((check) => ({ ...check, candidate: "trie", passed: false })),
  ];
  const c = buildReport(runs, { ...options, checks: results }).cohorts[0];
  const primaryCells = c.cells.filter((cell) => cell.workload === "large");
  expect(primaryCells.map((cell) => cell.recommendation.action)).toEqual(["verify", "reject"]);
  expect(c.recommendation.headline).toContain("Reject trie");
  expect(c.recommendation.headline).toContain("Verify sized");
});

test("the summary leads with the largest primary saving but never waives a repeated veto", () => {
  const runs = [1, 2].map((day) => matrix(day, 100, 70, false, true));
  for (const run of runs)
    for (const launch of run.data.launches) {
      if (launch.arm !== "map") launch.cases[1].cpu = 145;
      if (launch.arm === "trie") launch.cases[5].cpu = 50;
    }
  const c = buildReport(runs, { primary, guardrails }).cohorts[0];
  expect(c.recommendation.action).toBe("reject");
  expect(c.recommendation.caveat).toContain("trie: CPU on 1 path (one)");
  expect(c.cells.find((x) => x.id === c.recommendation.evidence[0])?.candidate).toBe("trie");
  expect(buildReport(runs).cohorts[0].recommendation.headline).toBe("Keep map.");
});

test("weighting never overrides guardrails; a single breach blocks, other workloads remain visible", () => {
  const runs = [regression(1), regression(2)];
  const c = buildReport(runs, { ...options, guardrails, weights }).cohorts[0];
  expect(c.weighted[0].cpuDeltaNsPerSecond).toBe(-270);
  expect(c.weighted[0].sensitivity).toContain("-435 to -105");
  expect(c.recommendation.action).toBe("reject");
  expect(c.recommendation.evidence).toContain(c.cells[1].id);
  expect(buildReport([runs[0], matrix(2)], { ...options, guardrails }).cohorts[0].recommendation.action).toBe(
    "investigate",
  );
  expect(buildReport(runs, options).cohorts[0].recommendation.caveat).toContain("one cpu");
  const refresh = matrix(1, 10, 7, true);
  const ratesPerSecond = Object.fromEntries(names.map((name) => [name, 2]));
  expect(
    buildReport([refresh], { weights: { ratesPerSecond, source: "demo" } }).cohorts[0].weighted[0]
      .cpuDeltaNsPerSecond,
  ).toBe(-66000);
  expect(buildReport([refresh], { weights }).cohorts[0].weighted).toEqual([]);
});

test("frontier includes control, with uncertainty for overlapping ranges and no imputation", () => {
  const runs = [1, 2].map((day) => matrix(day, 100, 70, false, true));
  const cohort = buildReport(runs).cohorts[0];
  expect(cohort.cells.slice(0, 2).map((c) => c.frontier)).toEqual(["frontier", "dominated"]);
  expect(cohort.limitations.join()).toContain("control is dominated");
  for (const l of runs[1].data.launches)
    if (l.arm === "sized") {
      l.cases[0].cpu = 130;
      l.cases[0].counters.retained = 140;
    }
  expect(buildReport(runs).cohorts[0].cells[0].frontier).toBe("uncertain");
  for (const run of runs)
    for (const l of run.data.launches) for (const sample of l.cases) delete sample.counters.retained;
  expect(buildReport(runs).cohorts[0].cells[0].frontier).toBe("unavailable");
});

test("links are explicit local associations, not telemetry; Markdown carries decision and provenance", () => {
  const link = {
    candidate: "sized",
    run: "run-1",
    workload: "large",
    href: "trace/scope.html#start=1&end=2",
    label: "Stacks",
    association: "inferred",
    scope: "phase",
    samples: 8,
    unit: "ns",
    clockUncertainty: "20 ns",
    sourceRevision: head,
  };
  for (const href of [
    "../x",
    "x/../y",
    "/x",
    "//host",
    "https://bad",
    "javascript:x",
    "x%2fy",
    "x\\y",
    "x#<img>",
  ]) {
    expect(() => buildReport(inputs(), { links: [{ ...link, href }] })).toThrow();
  }
  expect(() => buildReport(inputs(), { links: [{ ...link, run: "unknown" }] })).toThrow();
  expect(() =>
    buildReport(inputs(), { links: [{ ...link, association: "recorded", sourceRevision: baseline }] }),
  ).toThrow();
  const report = buildReport([...inputs(), { id: "bad", data: null }], {
    ...options,
    links: [link],
    weights,
  });
  const c = report.cohorts[0],
    d = c.recommendation;
  expect(c.cells[0].links).toEqual([]);
  expect(c.cells.at(-1)!.links[0].label).toContain("samples: 8");
  const md = markdown(report);
  for (const part of [
    d.action,
    d.next,
    d.caveat,
    ...d.reasons,
    ...d.evidence,
    ...c.limitations,
    link.href,
    "inferred",
    head,
    probe,
    "-30 ns (-30%)",
    report.excluded[0].reason,
    "No trace",
    "clockUncertainty: 20 ns",
    c.weighted[0].sensitivity,
  ])
    expect(md).toContain(part);
  expect(markdown(example())).toContain("retained: unavailable");
});
