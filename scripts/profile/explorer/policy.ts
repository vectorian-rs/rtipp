import { amount, identifier, label, list, object, requireValid, type Execution } from "./adapters";
import type { Cell, Cohort, Effect, Recommendation } from "./model";

function target(value: unknown, fields: string[]) {
  const t = object(value, ["workload", "metric", "unit", ...fields]);
  const metric = identifier(t.metric);
  requireValid(
    ["cpu", "retained", "peak", "bytes", "alloc", "realloc", "free", "rows", "keys"].includes(metric),
    "Unknown metric",
  );
  const unit = label(t.unit);
  requireValid(
    metric === "cpu" ? ["ns", "µs"].includes(unit) : unit === metricUnit(metric, ""),
    "Unexpected metric unit",
  );
  return { workload: identifier(t.workload), metric, unit };
}
export function metricUnit(metric: string, cpu: string) {
  return metric === "cpu" ? cpu : ["bytes", "peak", "retained"].includes(metric) ? "B" : "count";
}
function path(value: unknown) {
  requireValid(
    typeof value === "string" &&
      value.length <= 512 &&
      /^(?:[A-Za-z0-9_-][A-Za-z0-9_.-]*\/)*[A-Za-z0-9_-][A-Za-z0-9_.-]*(?:#[A-Za-z0-9_.,=&-]+)?$/.test(value),
    "Unsafe local evidence path",
  );
  return value;
}
function link(value: unknown, runs: Execution[]) {
  const fields = ["scope", "thread", "interval", "unit", "samples", "clockUncertainty", "sourceRevision"];
  const l = object(value, ["run", "candidate", "workload", "label", "href", "association", ...fields]);
  const run = identifier(l.run),
    candidate = identifier(l.candidate),
    workload = identifier(l.workload);
  const match = runs.find((r) => r.meta.id === run);
  requireValid(
    match && match.arms.slice(1).includes(candidate) && match.rows.some((r) => r.name === workload),
    "Unknown evidence cell or run",
  );
  const association = l.association;
  requireValid(association === "recorded" || association === "inferred", "Missing evidence association");
  const details = [label(l.label)];
  for (const key of fields) {
    if (l[key] === undefined) continue;
    const value = key === "samples" ? amount(l[key], true) : label(l[key]);
    if (key === "sourceRevision") {
      requireValid(/^[0-9a-f]{40}$/.test(String(value)), "Invalid evidence source revision");
      const revisions = match.meta.revisions;
      const expected = revisions.length === 1 ? revisions[0] : revisions[match.arms.indexOf(candidate)];
      requireValid(association === "inferred" || expected === value, "Recorded link revision mismatch");
    }
    details.push(`${key}: ${value}`);
  }
  const evidence: Cell["links"][number] = {
    run,
    association,
    href: path(l.href),
    label: details.join(" · "),
  };
  return { candidate, workload, evidence };
}

// Invalid declarations abort rather than silently dropping a guardrail or a failed check.
export function parseOptions(value: unknown, runs: Execution[]) {
  const o = object(value, ["primary", "guardrails", "requiredChecks", "checks", "links", "weights"]);
  const primary =
    o.primary === undefined
      ? null
      : {
          ...target(o.primary, ["absolute", "percent"]),
          absolute: amount(object(o.primary).absolute),
          percent: amount(object(o.primary).percent),
        };
  const guardrails = list(o.guardrails === undefined ? [] : o.guardrails).map((v) => ({
    ...target(v, ["maxIncrease"]),
    maxIncrease: amount(object(v).maxIncrease),
  }));
  const required = list(o.requiredChecks === undefined ? [] : o.requiredChecks).map(identifier);
  requireValid(new Set(required).size === required.length, "Duplicate required check");
  const checks = new Map<string, boolean>();
  for (const v of list(o.checks === undefined ? [] : o.checks)) {
    const c = object(v, ["run", "candidate", "name", "passed"]);
    const run = identifier(c.run),
      candidate = identifier(c.candidate),
      name = identifier(c.name);
    requireValid(
      runs.some((r) => r.meta.id === run && r.arms.slice(1).includes(candidate)) && required.includes(name),
      "Unknown check, run or candidate",
    );
    const key = `${run}:${candidate}:${name}`;
    requireValid(!checks.has(key) && typeof c.passed === "boolean", "Duplicate or invalid check");
    checks.set(key, c.passed);
  }
  const links = list(o.links === undefined ? [] : o.links).map((v) => link(v, runs));
  let weights = null;
  if (o.weights !== undefined) {
    const w = object(o.weights, ["ratesPerSecond", "source"]);
    const ratesPerSecond = Object.fromEntries(
      Object.entries(object(w.ratesPerSecond)).map(([k, v]) => [identifier(k), amount(v)]),
    );
    requireValid(
      Object.values(ratesPerSecond).some((v) => v > 0),
      "No positive workload rate",
    );
    weights = { ratesPerSecond, source: label(w.source) };
  }
  return { primary, guardrails, required, checks, links, weights };
}
type Options = ReturnType<typeof parseOptions>;

function recommendation(
  action: Recommendation["action"],
  headline: string,
  reasons: string[],
  evidence: string[],
  caveat: string,
  next: string,
): Recommendation {
  return { action, headline, reasons, evidence, caveat, next };
}
function assess(cohort: Cohort, cells: Cell[], options: Options): Recommendation {
  const { primary, required, checks, guardrails } = options;
  const candidate = cells[0].candidate;
  const focus = cells.find((c) => c.workload === primary?.workload);
  const effect = primary && focus?.metrics[primary.metric];
  const evidence = new Set(focus ? [focus.id] : []);
  const reasons: string[] = [],
    notes: string[] = [];
  let reject = false;
  if (!required.length) reasons.push("checks-undeclared");
  for (const name of required) {
    for (const { id } of cohort.runs) {
      const passed = checks.get(`${id}:${candidate}:${name}`);
      if (passed !== true) {
        reasons.push(passed === false ? "correctness-failed" : "check-missing");
        notes.push(`${id}: ${name} ${passed === false ? "failed" : "missing"}.`);
        reject ||= passed === false;
      }
    }
  }
  for (const g of guardrails) {
    const cell = cells.find((c) => c.workload === g.workload);
    if (cell) evidence.add(cell.id);
    const e = cell?.metrics[g.metric];
    if (!e || e.unit !== g.unit) {
      reasons.push("guardrail-unavailable");
      notes.push(`Missing ${g.workload} ${g.metric} in ${g.unit}.`);
    } else {
      const breaches = e.pairs.filter((p) => p.delta > g.maxIncrease);
      if (breaches.length) {
        reject ||= breaches.length >= 2;
        reasons.push(breaches.length >= 2 ? "guardrail-breach" : "guardrail-review");
        const workload =
          cohort.title === "Path storage" && cell
            ? `${cell.work} ${cell.work === "1" ? "path" : "paths"} (${cell.workload})`
            : g.workload;
        notes.unshift(
          `${g.metric === "cpu" ? "CPU" : g.metric} on ${workload} rose by up to ${Number(e.range[1].toPrecision(4))} ${g.unit}; ${breaches.length}/${e.pairs.length} runs exceeded +${g.maxIncrease} ${g.unit}.`,
        );
      }
    }
  }
  if (!primary) reasons.push("select-primary");
  else if (!effect || effect.unit !== primary.unit) reasons.push("primary-unavailable");
  else {
    if (effect.pairs.length < 2) reasons.push("insufficient-repeats");
    if (effect.direction === "mixed") reasons.push("conflicting-directions");
    else if (effect.direction !== "lower") reasons.push("no-gain");
    else if (
      !effect.pairs.every(
        (p) => p.delta <= -primary.absolute && p.percent !== null && p.percent <= -primary.percent,
      )
    )
      reasons.push("below-threshold");
    // Compare magnitudes only within the primary metric. Keep other units in the drill-down.
    let strongest = 0;
    let objection: Cell | undefined;
    for (const cell of cells) {
      const other = cell.metrics[primary.metric];
      if (other && other !== effect && other.range[1] > strongest) {
        strongest = other.range[1];
        objection = cell;
      }
    }
    if (objection) {
      evidence.add(objection.id);
      notes.push(
        `${objection.workload} ${primary.metric} up to +${Number(strongest.toPrecision(4))} ${effect.unit}.`,
      );
    }
  }
  const caveat = [notes[0], "Headless only; end-to-end impact unknown."].filter(Boolean).join(" ");
  const ids = evidence.size ? [...evidence] : cells.map((c) => c.id);
  const codes = [...new Set(reasons)];
  if (reject)
    return recommendation(
      "reject",
      `Reject ${candidate}.`,
      codes,
      ids,
      caveat,
      codes.includes("correctness-failed")
        ? "Fix the failed correctness check before retesting."
        : `Retest ${candidate} with the control path preserved for the failing workload.`,
    );
  if (!primary)
    return recommendation(
      "keep-control",
      `Keep ${cohort.control}.`,
      codes,
      ids,
      caveat,
      "Declare one primary workload, metric and thresholds before measuring.",
    );
  if (codes.length) {
    const next = codes.some((c) => c.includes("check"))
      ? "Declare and complete correctness checks for every execution."
      : codes.some((c) => c.includes("unavailable"))
        ? "Collect the declared workloads and metrics in matching units."
        : `Repeat ${primary.workload} and guardrails under matched conditions; inspect ${primary.metric} spread.`;
    return recommendation(
      codes.includes("guardrail-review") || codes.includes("conflicting-directions")
        ? "investigate"
        : "keep-control",
      `Keep ${cohort.control} over ${candidate}.`,
      codes,
      ids,
      caveat,
      next,
    );
  }
  return recommendation(
    "verify",
    `Verify ${candidate} against ${cohort.control}.`,
    ["repeatable-material-gain"],
    ids,
    caveat,
    `Run matched end-to-end ${primary.workload} verification on an uninstrumented release, including setup and teardown.`,
  );
}

export function decide(cohort: Cohort, options: Options) {
  const { primary, weights, links, required, checks } = options;
  if (primary) cohort.primary = { workload: primary.workload, metric: primary.metric };
  const decisions: Recommendation[] = [];
  const candidates = [...new Set(cohort.cells.map((c) => c.candidate))];
  for (const candidate of candidates) {
    const cells = cohort.cells.filter((c) => c.candidate === candidate);
    for (const run of cohort.runs)
      for (const name of required) {
        const passed = checks.get(`${run.id}:${candidate}:${name}`);
        run.provenance[`check:${candidate}:${name}`] =
          passed === undefined ? "missing" : passed ? "pass" : "fail";
      }
    const decision = assess(cohort, cells, options);
    decisions.push(decision);
    for (const c of cells) {
      c.recommendation =
        !primary ||
        !cells.some((cell) => cell.workload === primary.workload) ||
        c.workload === primary.workload ||
        decision.action === "reject"
          ? decision
          : recommendation(
              "keep-control",
              `${c.workload} is supporting evidence.`,
              ["not-primary"],
              [c.id],
              "Not the declared primary workload.",
              `Review ${primary.workload} and guardrails together.`,
            );
      c.links = links
        .filter(
          (l) =>
            l.candidate === candidate &&
            l.workload === c.workload &&
            cohort.runs.some((r) => r.id === l.evidence.run),
        )
        .map((l) => l.evidence);
    }
    if (weights) {
      const rates = weights.ratesPerSecond;
      if (
        Object.keys(rates).length !== cells.length ||
        !cells.every((c) => Object.hasOwn(rates, c.workload))
      ) {
        cohort.limitations.push(
          `Weights unavailable for ${candidate}: specify every workload exactly once, including zero rates.`,
        );
      } else {
        const terms = cells.map((c) => {
          const cpu = c.metrics.cpu!;
          return rates[c.workload] * cpu.delta * (cpu.unit === "µs" ? 1000 : 1);
        });
        const total = terms.reduce((a, b) => a + b, 0);
        const swing = terms.reduce((a, b) => a + Math.abs(b) / 2, 0);
        cohort.weighted.push({
          candidate,
          ...weights,
          cpuDeltaNsPerSecond: total,
          sensitivity: `Independent rates ±50%: ${total - swing} to ${total + swing} ns/s. Scenario only; guardrails unchanged.`,
        });
      }
    }
  }
  if (decisions.length === 1) cohort.recommendation = decisions[0];
  else {
    const unanimous = decisions.every((d) => d.action === decisions[0].action);
    const action = unanimous ? decisions[0].action : primary ? "investigate" : "keep-control";
    // Lead with a verification candidate, otherwise the best measured primary change.
    // This orders the evidence only; it cannot reverse a veto.
    const delta = (d: Recommendation) =>
      (primary &&
        cohort.cells.find((c) => c.id === d.evidence[0] && c.workload === primary.workload)?.metrics[
          primary.metric
        ]?.delta) ??
      Infinity;
    const ordered = decisions.toSorted(
      (a, b) => Number(b.action === "verify") - Number(a.action === "verify") || delta(a) - delta(b),
    );
    const lead = ordered[0];
    const candidate = candidates[decisions.indexOf(lead)];
    let headline = `Keep ${cohort.control}.`;
    if (unanimous && action === "reject") {
      const reason = decisions.every((d) => d.reasons.includes("guardrail-breach"))
        ? "exceeded a guardrail"
        : "failed a check or guardrail";
      headline += ` All ${decisions.length} alternatives ${reason}.`;
    } else if (primary || decisions.some((d) => d.action === "reject")) {
      if (decisions.length <= 2) headline = [...new Set(ordered.map((d) => d.headline))].join(" ");
      else if (lead.action === "verify") headline = lead.headline;
      else if (primary) headline += ` Review ${candidate} first.`;
    }
    cohort.recommendation = recommendation(
      action,
      headline,
      [...new Set(decisions.flatMap((d) => d.reasons))],
      ordered.flatMap((d) => d.evidence),
      primary ? `${candidate}: ${lead.caveat}` : lead.caveat,
      lead.next,
    );
  }
  if (primary)
    cohort.limitations.push(
      `Require ≥2 executions, each saving at least ${primary.absolute} ${primary.unit} and ${primary.percent}% on ${primary.workload} ${primary.metric}.`,
    );
  for (const g of options.guardrails)
    cohort.limitations.push(
      `Guardrail ${g.workload} ${g.metric}: maximum +${g.maxIncrease} ${g.unit}; two breaches reject.`,
    );
  if (cohort.cells.some((c) => cohort.runs.some((r) => !c.links.some((l) => l.run === r.id)))) {
    cohort.limitations.push(
      "No trace supplied for some or all pairs. Record matched stacks for attribution; links do not establish cause.",
    );
  }
}
