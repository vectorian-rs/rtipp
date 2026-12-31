import { expect, test } from "bun:test";
import { compare } from "./quick";

test("ABBA pairs the outer controls and reports signed candidate deltas", () => {
  const runs = [10, 7, 9, 12].map(n => `case,cpu,alloc,bytes,row\nR6,${n},1,${n * 10},3`);
  expect(compare(runs)).toEqual([{ case: "R6", "base µs": "10–12", "head µs": "7–9",
    "Δ µs": -3, "Δ alloc": 0, "Δ bytes": -30, "Δ rows built": 0 }]);
  expect(() => compare(runs.slice(1))).toThrow();
  for (const bad of ["R5,7,1,70,3", "R6,,1,70,3", "R6,NaN,1,70,3", "R6,7,1,70"]) {
    expect(() => compare([runs[0], runs[1], runs[2], `case,cpu,alloc,bytes,row\n${bad}`])).toThrow();
  }
});
