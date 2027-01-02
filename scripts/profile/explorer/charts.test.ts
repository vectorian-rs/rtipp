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
