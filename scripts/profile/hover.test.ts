import { expect, test } from "bun:test";
import { stats } from "./hover";
import { attribution } from "./snapshot";
import { chart, excerpt } from "./hover-chart";

const run = {
  case: "between",
  steps: Array.from({ length: 120 }, (_, i) => [100, (i + 1) * 1000, i ? 500 : 0]),
  stages: [119, 0, 0],
  ns: [59500, 0, 0],
  alloc: [0, 0, 0, 0],
  hits: 0,
  misses: 0,
  built: 119,
  rows: 0,
  offset: 10000,
};

test("hover timing keeps nested paint separate, rejects dropped paints and uses nearest-rank p95", () => {
  const r = stats([run]);
  expect(r.frame.median).toBe(7.26);
  expect(r.paint.median).toBe(0.0595);
  expect(r.p95.median).toBe(0.114);
  expect(() => stats([{ ...run, stages: [118, 0, 0] }])).toThrow();
  expect(() => stats([{ ...run, ns: [0, 0, 0] }])).toThrow();
});

test("attribute Rune runtime paint rather than generic runtime or probe", () => {
  const cpu = [{ at: 0, thread: "Main", frames: ["rtipp_hover22::main", "rune_runtime_paint::runtime::paint::build"] }];
  expect(attribution({ cpu, metal: [] }).subsystems).toEqual([["paint", 1]]);
});

test("hover excerpts keep consecutive samples from one thread and escape symbols", () => {
  const samples = (name: string) =>
    [0, 1, 2, 3].map((i) => ({ at: i * 1e6, thread: "Main", frames: ["<PaintBuildCoreExt>::build", name, "<a&b>"] }));
  const direct = samples("paint_leaf_text"),
    retained = samples("keep_replay_clean");
  const r = stats([run]);
  const svg = chart({ direct, retained }, { direct: r, retained: r }, "fixture", 1);
  expect(svg).toContain("&lt;a&amp;b&gt;");
  expect(svg).toContain("7.26 ms");
  direct[2].thread = "Other";
  expect(() => excerpt(direct, "paint_leaf_text")).toThrow();
  retained[3].at += 1e6;
  expect(() => excerpt(retained, "keep_replay_clean")).toThrow();
});
