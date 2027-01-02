import assert from "node:assert/strict";
import { spread } from "../usage";

export type Sample = { name: string; work: string; cpu: number; counters: Record<string, number> };
export type Launch = { arm: string; cases: Sample[] };

// Rotate the starting position, then mirror each block (ABBA for two arms).
export function schedule(arms: string[]) {
  assert(arms.length >= 2 && new Set(arms).size === arms.length && arms.every(Boolean));
  return arms.flatMap((_, i) => {
    const forward = [...arms.slice(i), ...arms.slice(0, i)];
    return [...forward, ...forward.toReversed()];
  });
}

export function matrix(arms: string[], launches: Launch[], floor = 0) {
  assert.deepEqual(
    launches.map((l) => l.arm),
    schedule(arms),
  );
  const cases = launches[0].cases;
  assert(cases.length && new Set(cases.map((c) => c.name)).size === cases.length);
  const metrics = Object.keys(cases[0].counters).sort();
  assert(metrics.length);
  for (const l of launches) {
    assert.equal(l.cases.length, cases.length);
    for (const [i, row] of l.cases.entries()) {
      assert(
        row.name && row.name === cases[i].name && row.work && row.work === cases[i].work,
        "Work mismatch",
      );
      assert.deepEqual(Object.keys(row.counters).sort(), metrics);
      assert([row.cpu, ...Object.values(row.counters)].every((v) => Number.isFinite(v) && v >= 0));
    }
  }
  const stats = (arm: string, i: number) => {
    const samples = launches.filter((l) => l.arm === arm).map((l) => l.cases[i]);
    const summarize = (values: number[]) => ({ ...spread([...values]), values });
    return {
      cpu: summarize(samples.map((s) => s.cpu)),
      counters: Object.fromEntries(metrics.map((k) => [k, summarize(samples.map((s) => s.counters[k]))])),
    };
  };
  return arms.slice(1).map((arm) => {
    const rows = cases.map(({ name, work }, i) => {
      const base = stats(arms[0], i),
        head = stats(arm, i);
      const delta = head.cpu.median - base.cpu.median;
      const percent = base.cpu.median ? (100 * delta) / base.cpu.median : null;
      const lower = head.cpu.max! < base.cpu.min;
      const higher = base.cpu.max! < head.cpu.min;
      const changes = Object.fromEntries(
        metrics.map((k) => [k, head.counters[k].median - base.counters[k].median]),
      );
      const increases = metrics.filter((k) => changes[k] > 0);
      const savings = metrics.filter((k) => changes[k] < 0);
      const signal = higher ? "Slower" : lower ? "Faster" : "Overlap";
      const material = Math.abs(delta) >= Math.max(floor, base.cpu.median * 0.05);
      const decision =
        higher && material
          ? "Reject"
          : increases.length
            ? "Review"
            : lower && material
              ? "Retest"
              : "Unresolved";
      return { name, work, base, head, delta, percent, signal, decision, changes, increases, savings };
    });
    const count = (status: string) => rows.filter((r) => r.decision === status).length;
    const reject = count("Reject"),
      review = count("Review"),
      retest = count("Retest");
    const decision = reject ? "Reject" : review ? "Review" : retest ? "Retest" : "Unresolved";
    return { arm, decision, reject, review, retest, unresolved: count("Unresolved"), rows };
  });
}
