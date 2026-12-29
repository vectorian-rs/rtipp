import { expect, test } from "bun:test";
import { report } from "./report";

function trace(mode: string) {
  const lines = ["focus 100 1", "update 1000 200 800", "label 2000 — FPS"];
  for (let seq = 0; seq < 360; seq++) {
    const t = 5_500_000 + Math.round(seq * 1e6 / 60);
    if (seq === 30 || seq === 210) {
      if (mode !== "paused") lines.push(`capture ${t - 500}`);
      if (mode === "live") lines.push(`update ${t - 400} 100 800`);
    }
    lines.push(`draw ${seq} ${t} ${Math.floor(t / 1000) - 5000} ${seq % 10 ? 0 : 5} 500 450 300 200 100 80 10 5`);
    lines.push(`present ${seq} ${t + 1000}`);
  }
  return lines.join("\n");
}

test("separate ordinary row mounts from refreshes and check each sampling mode", () => {
  for (const mode of ["live", "paused", "collect"]) {
    const r = report(trace(mode), mode);
    expect(r.fps).toBe(60);
    expect(r.refreshes).toBe(mode === "live" ? 2 : 0);
    expect(r.mounts + r.refreshes).toBe(36);
    expect(r.mountStagesMs.runtime.p95).toBe(0.45);
    expect(r.intervalsMs.p99).toBe(16.667);
  }
});

test("poll before redraw and a discarded draw still lead to one visible refresh", () => {
  const live = trace("live").replace("update 5999600", "update 5995000").replace("present 30 6001000", "present 30 0");
  const r = report(live, "live");
  expect(r.refreshes).toBe(2);
  expect(r.skipped).toBe(1);
});

test("repeated offsets lower movement rate but not presentation FPS", () => {
  const r = report(trace("live").replace("draw 1 5516667 516", "draw 1 5516667 500"), "live");
  expect(r.fps).toBe(60);
  expect(r.movedPerSec).toBe(358 / 6);
});

test("count a missed 33 ms target even when the average stays high", () => {
  const r = report(trace("live").replace("present 1 5517667\n", ""), "live");
  expect(r.over33ms).toBe(1);
});

test("exclude lost focus, stationary viewports, incomplete windows and mislabeled cases", () => {
  const live = trace("live");
  expect(() => report(`${live}\nfocus 7500000 0`, "live")).toThrow(/foreground/);
  expect(() => report(live.replace(/(draw \d+ \d+) \d+/g, "$1 0"), "live")).toThrow(/Viewport/);
  expect(() => report(live.split("\n").slice(0, -40).join("\n"), "live")).toThrow(/foreground/);
  expect(() => report(live, "collect")).toThrow(/updates/);
});
