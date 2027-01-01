// Offline decision report boundary. The reader renders judgments; it never computes them.
export type Recommendation = {
  action: "keep-control" | "reject" | "investigate" | "verify";
  headline: string;
  reasons: string[]; // stable codes
  evidence: string[]; // cell IDs within the cohort
  caveat: string;
  next: string;
};

export type Effect = {
  unit: string;
  // Medians of run medians. Delta and percent are medians of paired effects,
  // not differences or ratios of these two summary values.
  control: number;
  candidate: number;
  delta: number;
  percent: number | null;
  range: [number, number]; // min/max paired absolute delta
  direction: "lower" | "higher" | "mixed" | "unchanged";
  pairs: {
    run: string;
    control: number[]; // raw launch values in arm order
    candidate: number[];
    delta: number;
    percent: number | null;
  }[];
};

export type Cell = {
  id: string;
  candidate: string;
  workload: string;
  work: string;
  metrics: Record<string, Effect | null>; // cpu, bytes, retained, peak, alloc, ...; absent is unavailable
  recommendation: Recommendation;
  frontier: "frontier" | "dominated" | "uncertain" | "unavailable"; // CPU vs retained, same workload
  links: { run: string; label: string; href: string; association: "recorded" | "inferred" }[];
};

export type Cohort = {
  id: string;
  title: string;
  control: string;
  primary: { workload: string; metric: string } | null;
  recommendation: Recommendation;
  cells: Cell[];
  runs: { id: string; started: string | null; revisions: string[]; provenance: Record<string, string> }[];
  weighted: {
    candidate: string;
    cpuDeltaNsPerSecond: number;
    ratesPerSecond: Record<string, number>;
    source: string;
    sensitivity: string;
  }[];
  limitations: string[];
};

export type DecisionReport = {
  schema: "rtipp.decision.v1";
  cohorts: Cohort[]; // never pool effects or rank candidates across cohorts
  excluded: { input: string; reason: string }[];
};
