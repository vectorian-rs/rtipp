import assert from "node:assert/strict";
import type { Sample } from "../profile/native";
import { attribution } from "../profile/snapshot";
import { refreshTracker, report } from "./report";
import { spread } from "../usage";

// Both clocks are monotonic, but Instruments starts later than the app. Bracket motion
// with sampled markers and exclude samples close to a frame boundary from attribution.
export function align(anchors: number[][], cpu: Sample[]) {
  const markers = cpu.filter((s) => s.frames.some((f) => f.includes("::clock_anchor"))).sort((a, b) =>
    a.at - b.at
  );
  const first = markers.filter((s) => s.at - markers[0].at < 50e6);
  const last = markers.slice(first.length);
  assert(anchors.length === 2 && first.length >= 10 && last.length >= 10, "Missing sampled clock anchors");
  const offsets = [first, last].flatMap((set, i) => {
    assert(set.every((s) => s.thread === first[0].thread));
    return [anchors[i][0] - set[0].at / 1000, anchors[i][1] - set.at(-1)!.at / 1000];
  });
  assert(Math.max(...offsets) - Math.min(...offsets) < 2000, "Uncertain clock alignment");
  const offsetUs = (Math.max(...offsets) + Math.min(...offsets)) / 2;
  return { offsetUs, offsets, thread: first[0].thread };
}

function stats(values: number[]) {
  if (!values.length) return null;
  const { median, max } = spread(values);
  return { n: values.length, median, p95: values[Math.ceil(values.length * .95) - 1], max };
}

export function evidence(raw: string, scripted: boolean, cpu?: Sample[], paused = false) {
  const lines = raw.trim().split("\n");
  const records = (tag: string) => lines.filter((l) => l.startsWith(tag + " ")).map((l) => l.split(" ").slice(1));
  const numbers = (tag: string) =>
    records(tag).map((row) => {
      const values = row.map(Number);
      assert(values.every(Number.isFinite), `Invalid ${tag}`);
      return values;
    });
  const bySeq = (tag: string) => new Map(numbers(tag).map(([seq, ...rest]) => [seq, rest]));
  const positions = bySeq("position"), draws = bySeq("draw"), images = bySeq("image"), gpu = bySeq("gpu");
  const inputs = numbers("input"),
    refreshed = refreshTracker(numbers("update").map(([t]) => t)),
    focus = numbers("focus"),
    periods = bySeq("period");
  const stage = new Map<string, number>();
  for (const [seq, name, t] of records("stage")) {
    const key = seq + name;
    stage.set(key, (stage.get(key) ?? 0) + Number(t));
  }
  const skipped = numbers("skip").map(([id]) => id);
  const submitted = numbers("submitted");
  const snapshots = new Map(submitted.map(([seq, id]) => [seq, id]));
  assert(
    submitted.every(([seq, id]) => draws.has(seq) && Number.isSafeInteger(id)) &&
      snapshots.size === submitted.length &&
      new Set([...skipped, ...snapshots.values()]).size === skipped.length + submitted.length,
    "Ambiguous snapshot submission",
  );
  const counted = new Set(numbers("movement").map(([seq]) => seq));
  const inside = (t: number) => !scripted || (t >= 5_500_000 && t < 11_500_000);
  const sizes = [...new Set(records("size").map((r) => r.join("x")))];
  const control = scripted
    ? report(lines.filter((l) => /^(focus|capture|update|draw|present|label) /.test(l)).join("\n"), paused ? "paused" : "live")
    : null;
  if (scripted) {
    const pauses = records("pause");
    if (paused) {
      assert(pauses.length === 1 && +pauses[0][0] < 5_500_000 && pauses[0][1] === "true", "Expected pause before motion");
    } else assert(!pauses.length, "Unexpected pause during live run");
    assert.deepEqual(sizes, ["1160x740"], "Unexpected viewport");
    assert(!inputs.length, "Manual input during scripted motion");
  }
  let previous: number[] | undefined, previousAt = 0, movedAt = 0, discarded = 0, stationary = 0;
  let previousEnd = 0;
  const collections = numbers("collection");
  const moves = [];
  const presentations: number[] = [];
  const movementTimes: number[] = [];
  let pending: [number, number][] = [];
  for (const [seq, at] of numbers("present")) {
    const position = positions.get(seq), draw = draws.get(seq);
    assert(position && draw, `Unmatched presentation ${seq}`);
    if (!at) {
      if (inside(draw[0])) discarded++;
      continue;
    }
    assert(at > previousAt, "Non-increasing presentation time");
    const start = draw[0] - draw[3];
    pending = pending.filter(([, t]) => t > start);
    const refresh = refreshed(draw[0]);
    presentations.push(at);
    const moved = !!previous && previous.some((v, i) => v !== position[i]);
    assert.equal(counted.has(seq), moved, `Viewport/counter mismatch ${seq}`);
    if (moved) {
      movementTimes.push(at);
      const [end, , rows, redraw, runtime, commit, layout, text, paint, atlas, acquire] = draw;
      if (inside(at)) {
        const first = inputs.find(([t]) => t > previousEnd && t <= start);
        moves.push({
          seq,
          at,
          snapshot: snapshots.get(seq) ?? null,
          outstanding: pending.slice(),
          interval: at - previousAt,
          movementGap: movedAt ? at - movedAt : null,
          end,
          betweenDraws: start - previousEnd,
          dispatchToRedraw: first ? start - first[0] : null,
          inputToDispatch: first?.[1] > 0 && first[1] <= first[0] ? first[0] - first[1] : null,
          rows,
          redraw,
          runtime,
          commit,
          layout,
          text,
          paint,
          atlas,
          acquire,
          image: images.get(seq)?.[0] ?? null,
          gpu: gpu.get(seq)?.[0] ?? null,
          upload: stage.get(seq + "Upload") ?? null,
          encode: stage.get(seq + "Encode") ?? null,
          submit: stage.get(seq + "Submit") ?? null,
          hardwarePeriod: periods.get(seq)?.[0] || null,
          effectivePeriod: periods.get(seq)?.[1] || null,
          inputCount: inputs.filter(([t]) => t > movedAt && t <= at).length,
          refresh,
          collecting: collections.some(([a, b]) => a < end && b > end - redraw),
          focused: focus.findLast(([t]) => t <= end)?.[1] ?? null,
        });
      }
      movedAt = at;
    } else if (inside(at)) stationary++;
    previous = position;
    previousAt = at;
    previousEnd = draw[0];
    pending.push([seq, at]);
  }
  assert(moves.length >= 5, "Not enough presented movement; scroll in the process table");
  const stages = [
    "interval",
    "movementGap",
    "redraw",
    "runtime",
    "commit",
    "layout",
    "text",
    "paint",
    "atlas",
    "acquire",
    "image",
    "gpu",
    "upload",
    "encode",
    "submit",
    "hardwarePeriod",
    "effectivePeriod",
  ] as const;
  const times = (rows: typeof moves) =>
    Object.fromEntries(stages.map((k) => [k, stats(rows.flatMap((r) => r[k] === null ? [] : [r[k]]))]));
  const clock = cpu ? align(numbers("anchor"), cpu) : null;
  const groups = new Map<number, Sample[]>();
  if (cpu && clock) {
    let i = 0;
    for (const sample of cpu.filter((s) => s.thread === clock.thread).sort((a, b) => a.at - b.at)) {
      const t = sample.at / 1000 + clock.offsetUs;
      while (i < moves.length && t > moves[i].end) i++;
      const m = moves[i];
      if (!m || t < m.end - m.redraw + 1000 || t > m.end - 1000) continue;
      if (!groups.has(m.seq)) groups.set(m.seq, []);
      groups.get(m.seq)!.push(sample);
    }
  }
  function rank(samples: Sample[]) {
    if (!samples.length) return null;
    const { self, inclusive } = attribution({ cpu: samples, metal: [] });
    return { samples: samples.length, self: self.slice(0, 12), inclusive: inclusive.slice(0, 20) };
  }
  const collectionStacks = cpu && clock
    ? rank(cpu.filter((s) => {
      const t = s.at / 1000 + clock.offsetUs;
      return s.thread !== clock.thread && s.frames.some((f) => f.includes("::setup::")) &&
        collections.some(([a, b]) => t > a + 1000 && t < b - 1000);
    }))
    : null;
  function bucket(rows: typeof moves) {
    return {
      frames: rows.length,
      refreshes: rows.filter((r) => r.refresh).length,
      collecting: rows.filter((r) => r.collecting).length,
      timesUs: times(rows),
      stacks: rank(rows.flatMap((r) => groups.get(r.seq) ?? [])),
    };
  }
  function delta(tag: string) {
    const rows = numbers(tag).filter(([seq]) => inside(draws.get(seq)?.[0] ?? NaN));
    if (rows.length < 2) return null;
    const increments = rows.slice(1).map((r, i) => r.slice(1).map((n, j) => n - rows[i][j + 1]));
    if (increments.some((r) => r.some((n) => n < 0))) return null;
    return increments[0].map((_, j) => increments.reduce((sum, row) => sum + row[j], 0));
  }
  const damage = delta("damage"), upload = delta("uploads");
  const reasons = new Map<string, number>();
  for (const [id, , , , ...why] of records("stats")) {
    if (!inside(draws.get(Number(id))?.[0] ?? NaN)) continue;
    const key = why.join(" ");
    reasons.set(key, (reasons.get(key) ?? 0) + 1);
  }
  const labels = records("label").map(([t, ...label]) => ({ at: Number(t), label: label.join(" ") }));
  const publications = numbers("publish").map(([at, fps, n, span]) => {
    const end = movementTimes.indexOf(at);
    assert(
      n >= 5 && end >= n - 1 && Math.abs(at - movementTimes[end - n + 1] - span) <= 1,
      "Counter window mismatch",
    );
    const start = movementTimes[end - n + 1];
    const times = presentations.slice(presentations.indexOf(start), presentations.indexOf(at) + 1);
    const intervals = times.length - 1;
    assert(
      fps >= Math.round(intervals * 1e6 / (span + 1)) && fps <= Math.round(intervals * 1e6 / span),
      "Unexpected FPS calculation",
    );
    const gaps = times.slice(1).map((t, i) => t - times[i]);
    return {
      at,
      fps,
      movements: n,
      presentations: times.length,
      span,
      gaps,
      inputs: inputs.filter(([t]) => t > start && t <= at).length,
    };
  });
  return {
    control,
    sizes,
    surface: records("surface"),
    clock,
    collectionStacks,
    skipped,
    linked: snapshots.size > 0 || skipped.length > 0,
    discarded,
    stationary,
    labels,
    publications,
    pauses: records("pause"),
    focus,
    collections,
    timeoutBusyNilSurface: delta("miss"),
    onTimeLateDropped: delta("scan"),
    spatialBytesHitsMisses: delta("spatial"),
    partialWhole: damage,
    reasons: Object.fromEntries(reasons),
    writeCallsUploadedBytesSkippedBytes: upload,
    normal: bucket(moves.filter((m) => m.interval <= 12_500)),
    late: bucket(moves.filter((m) => m.interval >= 25_000)),
    timesUs: times(moves),
    moves,
  };
}
