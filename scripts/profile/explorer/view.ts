import type { DecisionReport } from "./model";
import { charts } from "./charts";
import { client } from "./client";
import css from "./view.css" with { type: "text" };

export function render(report: DecisionReport): string {
  // JSON.parse preserves own properties such as __proto__. Never let data end the script.
  const data = JSON.stringify(report).replaceAll("<", "\\u003c");
  return `<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>rtipp · Performance decision</title>
<style>${css}</style>
<header><strong>rtipp / Decision explorer</strong><nav aria-label="Exports"><a href="decision.json">JSON</a> · <a href="decision.md">Markdown</a></nav></header>
<main></main><dialog aria-labelledby="selection"></dialog>
<script type="application/json" id="report">${data}</script>
<script>(${client.toString()})(JSON.parse(document.getElementById('report').textContent), (${charts.toString()})());</script></html>`;
}
