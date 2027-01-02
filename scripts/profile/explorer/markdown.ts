import type { DecisionReport, Recommendation } from "./model";

function signed(value: number) {
  return `${value > 0 ? "+" : ""}${value}`;
}
function percent(value: number | null) {
  return value === null ? "relative unavailable" : `${signed(value)}%`;
}

export function markdown(report: DecisionReport): string {
  const lines = [`# Performance decision · ${report.schema}`, ""];
  function decision(d: Recommendation) {
    lines.push(
      `**${d.action}** · ${d.headline}`,
      "",
      `- Reasons: ${d.reasons.join(", ")}`,
      `- Evidence: ${d.evidence.join(", ")}`,
      `- Caveat: ${d.caveat}`,
      `- Next: ${d.next}`,
      "",
    );
  }
  if (!report.cohorts.length) lines.push("No usable evidence.", "");
  for (const c of report.cohorts) {
    lines.push(
      `## ${c.title} · ${c.id}`,
      "",
      `Control: ${c.control}. Primary: ${c.primary ? `${c.primary.workload} ${c.primary.metric}` : "not declared"}.`,
      "",
    );
    decision(c.recommendation);
    lines.push("### Limits and rules", "", ...c.limitations.map((s) => `- ${s}`), "", "### Reproduction", "");
    for (const r of c.runs) {
      lines.push(`- ${r.id} · ${r.started ?? "undated"} · revisions: ${r.revisions.join(", ") || "unknown"}`);
      for (const [k, v] of Object.entries(r.provenance)) lines.push(`  - ${k}: ${v}`);
    }
    if (c.weighted.length) {
      lines.push("", "### Frequency scenarios", "");
      for (const w of c.weighted)
        lines.push(
          `- ${w.candidate}: ${signed(w.cpuDeltaNsPerSecond)} ns/s · ${w.source} · operations/s: ${JSON.stringify(w.ratesPerSecond)}. ${w.sensitivity}`,
        );
    }
    lines.push(
      "",
      "### Paired effects",
      "",
      "Arm medians and median paired changes; ranges across executions. Missing metrics are unavailable.",
      "",
    );
    for (const cell of c.cells) {
      lines.push(
        `#### ${cell.id} · ${cell.candidate} · ${cell.workload} · work ${cell.work}`,
        "",
        `CPU vs retained: ${cell.frontier}.`,
        "",
      );
      decision(cell.recommendation);
      for (const [metric, e] of Object.entries(cell.metrics)) {
        if (!e) {
          lines.push(`- ${metric}: unavailable`);
          continue;
        }
        lines.push(
          `- ${metric}: ${e.control} → ${e.candidate} ${e.unit}; ${signed(e.delta)} ${e.unit} (${percent(e.percent)}), ${e.direction}, ${e.range.map(signed).join(" to ")} ${e.unit}, n=${e.pairs.length}`,
        );
        for (const p of e.pairs)
          lines.push(
            `  - ${p.run}: [${p.control.join(", ")}] → [${p.candidate.join(", ")}]; ${signed(p.delta)} ${e.unit} (${percent(p.percent)})`,
          );
      }
      for (const l of cell.links) lines.push(`- ${l.run} · ${l.association}: [${l.label}](${l.href})`);
      lines.push("");
    }
  }
  lines.push("## Exclusions", "", ...report.excluded.map((e) => `- ${e.input}: ${e.reason}`));
  if (!report.excluded.length) lines.push("None.");
  return lines.join("\n") + "\n";
}
