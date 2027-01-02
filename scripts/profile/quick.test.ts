import { expect, test } from "bun:test";
import { compare } from "./quick";
import { dashboard } from "./quick-view";

test("CPU colors distinguish identical ranges from equal medians and overlapping ranges", () => {
  for (const [b, c, status] of [[7, 9, "positive"], [13, 14, "negative"], [12, 10, "unchanged"], [11, 11, "inconclusive"]] as const) {
    const results = compare([10, b, c, 12].map(n => `case,cpu,alloc,bytes,row,first,end\nR6,${n},1,2,3,0,13`));
    const html = dashboard({ head: "abc", dirty: false, rows: 700, files: [], results });
    expect(html).toContain(`<td class="${status}">${status === "unchanged" ? "No change" : results[0].signal}</td>`);
  }
});

test("ABBA pairs the outer controls and reports signed candidate deltas", () => {
  const runs = [10, 7, 9, 12].map(n => `case,cpu,alloc,bytes,row,first,end\nR6,${n},1,${n * 10},3,0,13`);
  expect(compare(runs)).toEqual([{ case: "R6", cpu: [10, 7, 9, 12], signal: "Lower CPU", "base µs": "10–12", "head µs": "7–9",
    "Δ µs": -3, "Δ alloc": 0, "Δ bytes": -30, "Δ rows built": 0 }]);
  expect(() => compare(runs.slice(1))).toThrow();
  for (const bad of ["R5,7,1,70,3", "R6,,1,70,3", "R6,NaN,1,70,3", "R6,7,1,70"]) {
    expect(() => compare([runs[0], runs[1], runs[2], `case,cpu,alloc,bytes,row,first,end\n${bad},0,13`])).toThrow();
  }
  const reversed = [runs[1], runs[0], runs[3], runs[2]];
  expect(compare(reversed)[0].signal).toBe("Higher CPU");
  expect(compare([runs[1], runs[1], runs[3], runs[2]])[0].signal).toBe("Overlap");
  const results = compare([...runs.slice(0, 3), runs[3].replace(",0,13", ",1,14")]);
  const html = dashboard({ head: "abc", dirty: true, rows: 700, files: [], results });
  expect(html).toContain("Check viewport");
  expect(html.match(/<td>—<\/td>/g)).toHaveLength(4);
  expect(html.match(/<(circle|rect) /g)).toHaveLength(4);
});
