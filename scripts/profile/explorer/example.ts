// Invented contract fixture for offline UI and exporter tests, never a measurement input.
import type { Cell, DecisionReport, Effect, Recommendation } from "./model";

export function example(): DecisionReport {
  const runs = ["a", "b", "c"].map((id) => ({
    id,
    started: null,
    revisions: ["fixture"],
    provenance: { source: "invented" },
  }));
  function effect(unit: string, control: number, candidate: number): Effect {
    const delta = candidate - control;
    const pairs = runs.map(({ id }, i) => {
      const d = delta + i - 1;
      return {
        run: id,
        control: [control],
        candidate: [control + d],
        delta: d,
        percent: (100 * d) / control,
      };
    });
    return {
      unit,
      control,
      candidate,
      delta,
      percent: (100 * delta) / control,
      pairs,
      range: [delta - 1, delta + 1],
      direction: delta < 0 ? "lower" : "higher",
    };
  }
  const recommendation: Recommendation = {
    action: "investigate",
    headline: "Keep the map. Retest the arena on large batches.",
    reasons: ["small-batch-regression"],
    evidence: ["arena-large", "arena-one"],
    caveat: "One path costs 46 ns more. Sizing cost in the sampler is unknown.",
    next: "Measure a full capture including sizing and teardown.",
  };
  function cell(candidate: string, large: boolean, cpu: number, retained: number | null): Cell {
    const workload = large ? "large" : "one";
    const id = `${candidate}-${workload}`;
    const faster = cpu < (large ? 240000 : 75);
    return {
      id,
      candidate,
      workload,
      work: large ? "2000" : "1",
      metrics: {
        cpu: effect("ns", large ? 240000 : 75, cpu),
        retained: retained === null ? null : effect("B", large ? 300000 : 238, retained),
      },
      recommendation: {
        ...recommendation,
        evidence: [id],
        action: faster ? "verify" : "reject",
        headline: faster ? "Verify in the sampler" : "Slower than the control",
        reasons: [faster ? "lower-cpu" : "higher-cpu"],
      },
      frontier: retained === null ? "unavailable" : large ? "frontier" : "dominated",
      links: [],
    };
  }
  return {
    schema: "rtipp.decision.v1",
    excluded: [],
    cohorts: [
      {
        id: "demo",
        title: "Path storage · invented",
        control: "map",
        primary: { workload: "large", metric: "cpu" },
        recommendation,
        runs,
        weighted: [],
        limitations: ["No trace or native timing."],
        cells: [
          cell("arena", true, 202000, 259000),
          cell("arena", false, 121, 260),
          cell("trie", true, 800000, 112000),
          cell("trie", false, 765, null),
        ],
      },
    ],
  };
}
