import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const filename = /^(legacy|current)(\d*)(?:[a-z]|-\d+)?\.csv$/;
type Point = { file: string; mode: string; rows: number; cpu: number };
type Run = Point | { file: string; reason: string };

// agent:refresh emits one summary per launch, not one row per lap.
export function point(file: string, csv: string): Run {
  const match = filename.exec(file);
  assert(match, "Expected legacy or current refresh CSV");
  const [, mode, size] = match;
  const rows = Number(size);
  const [header, ...lines] = csv.trim().split(/\r?\n/);
  const cases = lines.filter((line) => line.startsWith("R6,"));
  const fields = cases[0]?.split(",") ?? [];
  const cpu = Number(fields[2]);
  let reason = "";
  if (!size) reason = "Missing row count in filename";
  else if (!Number.isSafeInteger(rows) || rows < 100 || rows > 100000) reason = "Invalid row count";
  else if (!header.startsWith("case,cpuMin,cpu,cpuMax,alloc,bytes,keys,first,end,") || !header.endsWith(",runtimeFrameUs"))
    reason = "Not a headless refresh summary";
  else if (cases.length !== 1) reason = "Missing or ambiguous R6";
  else if (!fields[2]?.trim() || !Number.isFinite(cpu) || cpu <= 0) reason = "Missing or invalid CPU";
  else if (!(Number(fields[1]) > 0 && Number(fields[1]) <= cpu && cpu <= Number(fields[3]) && Number.isFinite(Number(fields[3]))))
    reason = "Inconsistent CPU range";
  else if (fields.length !== header.split(",").length || Number(fields[6]) !== rows || fields[7] !== "0")
    reason = "Incomplete R6 or row count does not match key scan";
  return reason ? { file, reason } : { file, mode, rows, cpu };
}

export function scatter(records: Run[]) {
  const points = records.filter((r) => "rows" in r);
  const maxRows = Math.max(1, ...points.map((p) => p.rows));
  const top = Math.ceil(Math.max(1, ...points.map((p) => p.cpu)) / 500) * 500;
  const x = (n: number) => 78 + 780 * n / maxRows;
  const y = (n: number) => 390 - 340 * n / top;
  const marks = points.map(({ mode, rows, cpu, file }) => {
    const shape = mode === "legacy"
      ? `<circle r="7" fill="none" stroke="#b54708" stroke-width="3"/>`
      : `<rect x="-4" y="-4" width="8" height="8" fill="#175cd3"/>`;
    return `<g transform="translate(${x(rows)} ${y(cpu)})"><title>${Bun.escapeHTML(file)} · ${rows} rows · ${cpu} µs</title>${shape}</g>`;
  });
  const ticks = Array.from({ length: 6 }, (_, i) => {
    const n = top * i / 5, m = maxRows * i / 5;
    return `<path d="M78 ${y(n)}H858" stroke="#d0d5dd"/><text x="64" y="${y(n) + 5}" text-anchor="end">${n}</text>
      <text x="${x(m)}" y="418" text-anchor="middle">${m}</text>`;
  });
  return `<!doctype html><meta charset="utf-8"><title>rtipp · Refresh scaling</title>
<style>body{max-width:900px;margin:3em auto;padding:0 1em;color:#182230;font:16px system-ui}svg,table{width:100%}td,th{padding:.5em;text-align:left;border-bottom:1px solid #ddd}td{font-variant-numeric:tabular-nums}</style>
<h1>Refresh CPU by fixture size</h1>
<p>R6 · every row updates, order stable. One mark per headless launch (median of five laps). Compare at equal row counts. Overlapping marks remain separate below.</p>
<b style="color:#b54708">○ Baseline · legacy keys</b> &nbsp; <b style="color:#175cd3">■ Candidate · current keys</b>
<svg viewBox="0 0 900 465" role="img" aria-label="R6 UI thread CPU in microseconds by invented row count">
<text x="78" y="22">UI thread CPU (µs)</text>${ticks.join("")}${marks.join("")}
<text x="468" y="450" text-anchor="middle">Invented rows</text></svg>
<h2>${points.length} plotted · ${records.length - points.length} omitted</h2>
<table><tr><th>Launch CSV</th><th>Rows</th><th>CPU (µs) or omission reason</th></tr>
${records.map((r) => `<tr><td>${Bun.escapeHTML(r.file)}</td><td>${"rows" in r ? r.rows : "—"}</td><td>${"reason" in r ? Bun.escapeHTML(r.reason) : r.cpu}</td></tr>`).join("")}</table>`;
}

if (import.meta.main) {
  const dir = Bun.argv[2];
  assert(dir && Bun.argv.length === 3, "Expected a directory of headless agent:refresh CSVs");
  const files = readdirSync(dir).filter((f) => filename.test(f)).sort();
  assert(files.length, "No legacy or current refresh CSVs");
  const runs = files.map((file) => point(file, readFileSync(join(dir, file), "utf8")));
  const out = join(dir, "scatter.html");
  await Bun.write(out, scatter(runs));
  console.log(out);
  console.table(runs);
}
