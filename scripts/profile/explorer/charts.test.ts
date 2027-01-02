import { expect, test } from "bun:test";
import { charts } from "./charts";
import { example } from "./example";

const ui = charts();

test("no invented relative effect, sign or point at missing measurements", () => {
  const c = example().cohorts[0];
  const e = c.cells[0].metrics.cpu!;
  Object.assign(e, { control: 0, candidate: 0, percent: null, delta: 0, range: [0, 0], direction: "unchanged" });
  c.cells[2].metrics.cpu = null;
  const matrix = ui.matrix(c, "cpu", "large");
  expect(matrix).toContain("0 ns (relative unavailable)");
  expect(matrix).toContain("unchanged");
  const plot = ui.scatter(c, "large", "retained");
  expect(plot.match(/class="point /g)).toHaveLength(1);
  expect(plot).toContain("left:50%");
  expect(plot).not.toContain("NaN");
  expect(ui.scatter(c, "large", "peak")).not.toContain('class="point ');
});

test("paired ranges share zero and units; only the selected workload contributes", () => {
  const c = example().cohorts[0];
  const chart = ui.ranges(c, "cpu", "large");
  expect(chart.match(/class="track"/g)).toHaveLength(2);
  expect(chart.match(/<i style=/g)).toHaveLength(6);
  expect(chart).toContain('-38 µs');
  expect(chart).toContain('+560 µs');
  expect(chart).toContain('-38,001 to -37,999 ns');
  expect(chart).toContain('data-cell="2"');
  expect(chart).not.toContain('data-cell="1"');
  expect(chart).toContain('not a confidence interval');
  const e = c.cells[0].metrics.cpu!;
  e.delta = 0;
  e.range = [-100, 100];
  e.direction = "mixed";
  e.pairs.forEach((p,i) => p.delta = (i - 1) * 100);
  c.cells[2].metrics.cpu = null;
  const mixed = ui.ranges(c, "cpu", "large");
  expect(mixed).toContain('left:0%;width:100%');
  expect(mixed).toContain('<em style="left:50%');
  expect(mixed).toContain('Not measured');
  expect(mixed.match(/class="track"/g)).toHaveLength(1);
  e.pairs.forEach(p => p.delta = 0);
  e.range = [0, 0];
  e.percent = null;
  const flat = ui.ranges(c, "cpu", "large");
  expect(flat).toContain('relative unavailable');
  expect(flat).toContain('All measured changes are zero');
  expect(flat).not.toContain('NaN');
  expect(ui.ranges(c, "peak", "large")).not.toContain('class="track"');
});

test("keep tied candidates selectable; frontier only on supplied objectives", () => {
  const c = example().cohorts[0];
  c.cells[2].metrics = structuredClone(c.cells[0].metrics);
  c.cells[2].frontier = "uncertain";
  c.cells[2].metrics.bytes = c.cells[2].metrics.retained;
  const plot = ui.scatter(c, "large", "retained");
  expect(plot).toContain('class="point uncertain"');
  expect(plot.match(/data-cell="2"/g)).toHaveLength(2);
  expect(plot).toContain("-38,001 to -37,999 ns");
  const requested = ui.scatter(c, "large", "bytes");
  expect(requested).toContain("Cumulative bytes requested");
  expect(requested).not.toContain("frontier");
  expect(requested).not.toContain("uncertain");
});
