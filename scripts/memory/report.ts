import assert from "node:assert/strict";
import { spread } from "../usage";

const labels = { appkit: "AppKit", metal2: "Metal · limit 2", metal3: "Metal · limit 3", rune: "Blank Rune", live: "Live rtipp" };
export type Row = {
  name: keyof typeof labels; start: string; end: string; rss: number; footprint: number;
  surfaces: string; utc?: string; load?: string;
};
type Series = { date: string; metadata: string[]; rows: Row[] };
const fixed = (x: number) => x.toFixed(2);
function range(values: number[]) {
  const { median, min, max } = spread(values);
  return `${fixed(median)} (${fixed(min)}–${fixed(max!)})`;
}

export function report({ date, metadata, rows }: Series) {
  assert.match(date, /^\d{4}-\d\d-\d\d$/);
  assert.equal(rows.length, 15, "Need 15 independent launches");
  for (const r of rows) {
    for (const v of [r.rss, r.footprint]) assert(Number.isFinite(v) && v > 0, "Invalid memory reading");
    for (const s of [r.start, r.end]) assert.match(s, /^(true|false),(true|false)$/);
  }
  const summary = [];
  const medians = new Map<string, number>();
  for (const [name, label] of Object.entries(labels)) {
    const group = rows.filter(r => r.name === name);
    assert.equal(group.length, 3, `Expected three launches: ${name}`);
    const rss = group.map(r => r.rss);
    medians.set(name, spread(rss).median);
    summary.push(`| ${label} | ${range(rss)} | ${range(group.map(r => r.footprint))} |`);
  }
  const live = medians.get("live")!, rune = medians.get("rune")!;
  const states = new Set(rows.flatMap(r => [r.start, r.end]));
  const focus = states.size > 1 ? "Mixed AppKit states: do not infer framework cost from these differences." :
    "Matching AppKit endpoints do not establish continuous visibility or equal work.";
  return `# ${date} · Native window memory investigation

**Diagnostic only.** ${focus} Live median RSS is ${live < 50 ? "below" : "at or above"} the 50 MB threshold. This short run cannot certify release idle memory or justify changing toolkits.

${metadata.map(s => `- ${s}`).join("\n")}

## Results

1160 × 740 pt. Three launches per case. Wait 6.4 s, then six reads 600 ms apart. Median of launch means (min–max), decimal MB. Do not add or subtract IOSurface from either metric.

| Window | RSS, MB | Physical footprint, MB |
|---|---:|---:|
${summary.join("\n")}

RSS differences of medians: blank Rune − Metal (limit 2) = ${fixed(rune - medians.get("metal2")!)} MB; live − blank Rune = ${fixed(live - rune)} MB. Neither is an allocation breakdown. The controls do not implement a process table.

## Launch means

State is active,hidden at each endpoint. IOSurface is the resident vmmap reading after sampling (native units); — means unavailable, not zero.

| Case | Start → end | RSS, MB | Footprint, MB | IOSurface |
|---|---|---:|---:|---:|
${rows.map(r => `| ${labels[r.name]} | ${r.start} → ${r.end} | ${fixed(r.rss)} | ${fixed(r.footprint)} | ${r.surfaces} |`).join("\n")}

See the [protocol and decision rubric](README.md) before comparing series.
`;
}

if (import.meta.main) {
  const path = Bun.argv[2] ?? "docs/memory/2026-12-27.json";
  if (path === "--self-check") {
    const initial: Series = await Bun.file("docs/memory/2026-12-27.json").json();
    const md = report(initial);
    assert(md.includes("84.81 (83.83–85.95)"));
    assert(md.includes("Mixed AppKit states"));
    assert.equal(md, await Bun.file("docs/memory/2026-12-27-result.md").text());
    assert.throws(() => report({ ...initial, rows: initial.rows.slice(1) }));
    initial.rows[0].rss = 0;
    assert.throws(() => report(initial));
  } else {
    process.stdout.write(report(await Bun.file(path).json()));
  }
}
