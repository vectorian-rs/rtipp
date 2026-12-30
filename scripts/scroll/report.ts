import assert from "node:assert/strict";
import { spread } from "../usage";

const from = 5_500_000, to = 11_500_000;
const inside = (us: number) => us >= from && us < to;
const stages = ["draw", "runtime", "commit", "layout", "text", "paint", "atlas", "acquire"];

// Poll can finish before Redraw begins. Match updates to the next displayed draw, not a discard.
export function refreshTracker(updates: number[]) {
  let previousEnd = 0;
  return (end: number) => {
    const refreshed = updates.some(t => previousEnd < t && t <= end);
    previousEnd = end;
    return refreshed;
  };
}

export function report(trace: string, mode: string) {
  const draws = new Map<number, number[]>();
  const frames: number[][] = [], intervals: number[] = [], updates: number[] = [];
  const labels: string[] = [], updateTimes: number[] = [], counts: number[] = [];
  const drawToPresent: number[] = [];
  let focused = false, lost = false, previous = 0, moved = 0, captures = 0, skipped = 0;
  for (const line of trace.trim().split("\n")) {
    const [tag, ...fields] = line.split(" ");
    if (tag === "label") {
      assert(/^label \d+ (— FPS|\d+ FPS|Last \d+)$/.test(line));
      if (inside(Number(fields[0]))) labels.push(fields.slice(1).join(" "));
      continue;
    }
    const values = fields.map(Number);
    assert(values.every(Number.isFinite), "Invalid frame trace");
    const [id, at] = values;
    switch (tag) {
      case "focus":
        if (id < from) focused = !!at;
        if (inside(id) && !at) lost = true;
        break;
      case "capture": if (inside(id)) captures++; break;
      case "update":
        if (id < to) counts.push(values[2]);
        if (inside(id)) {
          updates.push(at);
          updateTimes.push(id);
        }
        break;
      case "draw":
        assert.equal(values.length, 12);
        draws.set(id, values);
        break;
      case "present": {
        const draw = draws.get(id);
        assert(draw, "Missing draw for presentation");
        if (!at && inside(draw[1])) skipped++;
        if (!inside(at)) break;
        if (previous) {
          assert(at > previous, "Non-increasing presentation time");
          intervals.push((at - previous) / 1000);
          if (draw[2] !== frames.at(-1)![2]) moved++;
        } else assert(at < from + 50_000, "Missing start of motion");
        drawToPresent.push((at - draw[1]) / 1000);
        previous = at;
        frames.push(draw);
        break;
      }
      default: throw Error(`Unexpected trace record: ${tag}`);
    }
  }
  assert(focused && !lost && previous > to - 50_000, "Incomplete foreground run");
  assert(intervals.every(ms => ms <= 250), "Interrupted presentation stream; inspect raw gaps");
  assert(moved > 0 && frames.every(f => Math.abs(f[2] - (f[1] / 1000 - 5000)) < 150), "Viewport not following motion");
  assert(counts.length && counts.every(n => n > 0), "No valid process counts");
  assert.equal(captures, mode === "paused" ? 0 : 2, "Unexpected sample count");
  assert.equal(updates.length, ["paused", "collect"].includes(mode) ? 0 : 2, "Unexpected UI updates");
  function stats(series: number[]) {
    const { median, max } = spread(series);
    return { median, p95: series[Math.ceil(series.length * .95) - 1], p99: series[Math.ceil(series.length * .99) - 1], max };
  }
  const stagesMs = (rows: number[][]) => Object.fromEntries(stages.map((name, i) =>
    [name, stats(rows.map(f => f[i + 4] / 1000))]));
  const refreshed = refreshTracker(updateTimes);
  const refreshes = frames.filter(f => refreshed(f[1]));
  const mounts = frames.filter(f => f[3] > 0 && !refreshes.includes(f));
  assert(mounts.length, "No virtual rows mounted");
  return { mode, fps: frames.length / 6, movedPerSec: moved / 6, skipped, intervalsMs: stats(intervals),
    drawEndToPresentMs: stats(drawToPresent), updatesUs: updates,
    over25ms: intervals.filter(ms => ms > 25.001).length, over33ms: intervals.filter(ms => ms > 33).length,
    counts, labels, refreshes: refreshes.length, refreshStagesMs: refreshes.length ? stagesMs(refreshes) : null,
    rowBuilds: frames.reduce((sum, f) => sum + f[3], 0), mounts: mounts.length,
    stagesMs: stagesMs(frames), mountStagesMs: stagesMs(mounts) };
}
