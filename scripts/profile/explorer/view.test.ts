import { expect, test } from "bun:test";
import { example } from "./example";
import type { DecisionReport } from "./model";
import { render } from "./view";

// Exercise the actual embedded script, including serialization, with just its initial DOM targets.
function page(report: DecisionReport, hash = "") {
  const html = render(report);
  const data = html.match(/id="report">(.*?)<\/script>/s)![1];
  const script = html.match(/<script>(.*?)<\/script>/s)![1];
  const main = { innerHTML: "", querySelector: () => null, querySelectorAll: () => [] };
  const dialog = { innerHTML: "", showModal() {} };
  const document = {
    getElementById: () => ({ textContent: data }),
    querySelector: (tag: string) => tag === "main" ? main : dialog,
  };
  new Function("document", "window", "location", "history", script)(document, {}, { hash }, {});
  return { html, main: main.innerHTML, detail: dialog.innerHTML };
}

test("primary cited effect, not largest percentage or selected workload", () => {
  const report = example();
  const c = report.cohorts[0];
  c.recommendation.evidence.reverse();
  const { main, detail } = page(report, "#workload=1&metric=1&cell=3");
  const lead = main.split("</section>")[0];
  expect(lead).toContain(c.recommendation.headline);
  expect(lead).toContain("-38 µs <span>-15.8%</span>");
  expect(main).toContain("Retained heap change, one vs map");
  expect(main.indexOf('class="ranges"')).toBeLessThan(main.indexOf('class="matrix"'));
  expect(lead).toContain("3 independent runs");
  expect(lead).toContain(c.recommendation.caveat);
  expect(lead).toContain(c.recommendation.next);
  expect(detail).toContain("trie-one");
  expect(detail).toContain("Retained heap: not measured");
  expect(detail).toContain("Attribution unknown");
  expect(detail).toContain("source: invented");
  expect(main.match(/class="point /g)).toHaveLength(1);
  c.primary = null;
  expect(page(report).main).toContain("No primary declared");
  expect(page(report).main).not.toContain('class="impact"');
});

test("incompatible cohorts stay separate; history and weighting are scoped", () => {
  const report = example();
  const c = structuredClone(report.cohorts[0]);
  report.cohorts.push(c);
  c.id = "another";
  c.control = "other control";
  c.runs[1].started = "2026-03-12";
  c.runs[1].revisions = ["rev-b"];
  c.weighted = [{ candidate: "arena", cpuDeltaNsPerSecond: -21, ratesPerSecond: { one: 0 },
    source: "invented rates", sensitivity: "illustration only" }];
  const { main, detail } = page(report, "#cohort=1&cell=0");
  expect(main).toContain("-21 ns CPU/s");
  expect(main).toContain("illustration only");
  expect(main).toContain("invented rates");
  expect(detail).toContain("arena vs other control");
  expect(detail).toContain("2026-03-12 · rev-b");
  expect(detail).toContain("201999");
  expect(page(report).main).not.toContain("invented rates");
});

test("data cannot break scripts or markup; allow only descendant evidence paths", () => {
  const report = example();
  const c = report.cohorts[0];
  c.title = '</script><img src=x onerror="bad()">';
  c.cells[0].links = ["../escape", "//host", "https://bad", "javascript:x", "a\\b", "a/%2e%2e/b", "file:///x", "x#\"", "local/flamescope.html#start=1&end=3", "src/file.rs#L15"].map(href => ({
    run: "a", label: c.title, association: "inferred", href,
  }));
  const { html, main, detail } = page(report, "#cell=0");
  expect(html).not.toContain(c.title);
  expect(main).toContain("&lt;/script&gt;");
  expect(detail).not.toContain("<img");
  expect(detail.match(/<a href=/g)).toHaveLength(2);
  expect(detail).toContain("inferred");
  expect(detail).toContain("local/flamescope.html#start=1&amp;end=3");
  expect(page(report, "#cell=0%22%3E").detail).toBe("");
});

test("invalid inputs show exclusions without assuming a cohort", () => {
  const { main } = page({ schema: "rtipp.decision.v1", cohorts: [], excluded: [{ input: "x", reason: "incompatible probe" }] });
  expect(main).toContain("No compatible runs");
  expect(main).toContain("incompatible probe");
});
