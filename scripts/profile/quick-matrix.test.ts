import { expect, test } from "bun:test";
import { matrix, schedule } from "./quick-matrix";
import { matrixView } from "./quick-matrix-view";

const arms = ["base", "faster", "slower", "<unsafe>", "small"];
function fixture() {
  return schedule(arms).map((arm) => ({
    arm,
    cases: [
      {
        name: "shared",
        work: "700",
        cpu: [100, 80, 120, 70, 97][arms.indexOf(arm)],
        counters: { alloc: 1, realloc: 0, free: 1, bytes: arm === "<unsafe>" ? 200 : 100, retained: 50, peak: 100 },
      },
    ],
  }));
}

test("each arm occupies each position twice with mirrored blocks", () => {
  const order = schedule(arms);
  for (let i = 0; i < arms.length; i++) {
    const block = order.slice(i * 10, i * 10 + 10);
    expect(block).toEqual(block.toReversed());
    expect(order.filter((_, j) => j % 5 === i).sort()).toEqual([...arms, ...arms].sort());
  }
  expect(() => schedule(["a", "a"])).toThrow();
});

test("CPU regression veto, counter review, effects below threshold and overlap", () => {
  const runs = fixture();
  const comparisons = matrix(arms, runs, 10);
  expect(comparisons.map((c) => c.decision)).toEqual(["Retest", "Reject", "Review", "Unresolved"]);
  expect(comparisons[2].rows[0].increases).toEqual(["bytes"]);
  expect(comparisons[0].rows[0].percent).toBe(-20);
  runs[1].cases[0].cpu = 100;
  expect(matrix(arms, runs)[0].rows[0].signal).toBe("Overlap");
  const html = matrixView({
    mode: "paths",
    arms,
    comparisons,
    unit: "ns",
    policy: "test",
    floor: 10,
    started: "now",
    head: null,
    dirty: true,
    chip: null,
    refs: [],
    os: null,
    rust: null,
    settings: {},
  });
  expect(html).not.toContain("<unsafe>");
  expect(html).toContain("&lt;unsafe&gt;");
  expect(html.match(/data-work="shared"/g)).toHaveLength(4);
});

test("discard incomplete, unmatched or corrupt launches rather than comparing them", () => {
  expect(() => matrix(arms, fixture().slice(1))).toThrow();
  for (const change of [{ work: "701" }, { cpu: NaN }, { counters: {} }, { name: "other" }]) {
    const runs = fixture();
    Object.assign(runs[2].cases[0], change);
    expect(() => matrix(arms, runs)).toThrow();
  }
});
