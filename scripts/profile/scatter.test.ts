import { expect, test } from "bun:test";
import { point, scatter } from "./scatter";

const header = "case,cpuMin,cpu,cpuMax,alloc,bytes,keys,first,end,runtimeFrameUs";
const csv = (rows: number, cpu: string) => `${header}\nR6,1,${cpu},9500,10,120,${rows},0,13,10`;

test("one centered mark per launch including coincident repeats and a high outlier", () => {
  const html = scatter([
    point("legacy100.csv", csv(100, "1000")),
    point("current100.csv", csv(100, "1000")),
    point("current100-2.csv", csv(100, "1000")),
    point("legacy500b.csv", csv(500, "9100")),
    point("current.csv", csv(100, "900")),
    point("legacy500.csv", csv(500, "")),
  ]);
  const marks = [...html.matchAll(/translate\(([\d.]+) ([\d.]+)\)/g)];
  expect(marks).toHaveLength(4);
  for (const [i, [, x, y]] of marks.entries()) {
    expect((Number(x) - 78) * 500 / 780).toBeCloseTo(i === 3 ? 500 : 100);
    expect((390 - Number(y)) * 9500 / 340).toBeCloseTo(i === 3 ? 9100 : 1000);
  }
  expect(html).toContain("4 plotted · 2 omitted");
  expect(html).toContain("Missing row count");
  expect(html).toContain("Missing or invalid CPU");
});

test("do not mix native, ambiguous or mismatched refresh records into headless comparisons", () => {
  const raw = csv(700, "2000");
  for (const input of [raw.replace("runtimeFrameUs", "encodeUs"), raw + "\n" + raw, header, csv(100, "2000"), csv(700, "NaN")]) {
    expect(point("legacy700.csv", input)).toHaveProperty("reason");
  }
  expect(() => point("live700.csv", raw)).toThrow();
});
