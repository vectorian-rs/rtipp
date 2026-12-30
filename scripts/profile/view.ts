import assert from "node:assert/strict";
import { basename, dirname, resolve } from "node:path";
import { readdirSync } from "node:fs";
import { evidence } from "../scroll/frames";
import { compare } from "./compare";
import { json, root } from "./snapshot";

type Run = ReturnType<typeof evidence>;
type Move = Run["moves"][number];

// Keep the evidence for each proposed experiment, not just the worst frame.
function chain(moves: Move[]) {
  const long = moves.filter((m) => m.interval >= 25_000);
  const stages = long.map((m) => ({
    seq: m.seq,
    intervalUs: m.interval,
    refresh: m.refresh,
    collecting: m.collecting,
    rows: m.rows,
    redrawUs: m.redraw,
    commitUs: m.commit,
    layoutUs: m.layout,
    textUs: m.text,
    paintUs: m.paint,
    acquireUs: m.acquire,
    gpuUs: m.gpu,
    endToPresentUs: m.at - m.end,
  }));
  const tests = [
    {
      id: "refresh",
      frames: long.filter((m) => m.refresh && m.rows > 0).map((m) => m.seq),
      question: "Can we reduce row work on refresh?",
      test: "Replay unchanged, value-only and reordered updates with agent:refresh and scroll:work. Compare builds, commit and text at equal row counts.",
      accept:
        "Fewer builds and less redraw CPU, then fewer long intervals in repeated native runs without stale cells or lost selection.",
    },
    {
      id: "presentation",
      frames: long.filter((m) => m.at - m.end > m.redraw).map((m) => m.seq),
      question: "Is earlier queued work delaying presentation?",
      test: "Inspect adjacent sequences with scroll:frames metal. Compare acquisition, command completion and presentation; test compare double only if queueing repeats.",
      accept:
        "Shorter presentation tails without more drops, slower motion or increased footprint. End-to-present is not queue wait alone.",
    },
    {
      id: "other",
      frames: long.filter((m) => !m.refresh).map((m) => m.seq),
      question: "Which gaps persist without a refresh?",
      test: "Compare live, collect and paused motion with scroll. Inspect dispatch and paint separately in matched gesture bursts.",
      accept:
        "Reduce recurring gaps over 33 ms at equal displacement and display cadence, including real input. Keep hover and sampling intact.",
    },
  ].filter((t) => t.frames.length);
  return {
    movementIntervalsUs: moves.map((m) => m.interval),
    a: {
      movements: moves.length,
      longAtLeast25ms: long.length,
      over33ms: long.filter((m) => m.interval > 33_000).length,
    },
    b: {
      refreshMovements: moves.filter((m) => m.refresh).length,
      longRefresh: long.filter((m) => m.refresh).length,
      longCollecting: long.filter((m) => m.collecting).length,
    },
    d: stages,
    tests,
  };
}

const limits =
  "One scripted diagnostic, not release or gesture evidence. Refresh association is not causation. Stages overlap; do not sum them. GPU is Rune duration, not queue wait. Missing = —.";

async function view(dir: string, idle: boolean) {
  const variant = basename(dir).match(/^\d+-(default|double|damage|large)$/)?.[1];
  assert(variant, "Expected a scroll:frames run directory, e.g. target/frames-…/0-default");
  const builds = readdirSync(dirname(dir)).filter((n) => n.startsWith(`${variant}-`));
  assert.equal(builds.length, 1, "Missing or ambiguous build metadata");
  const { mode, revision, sha256, dirty, chip, os, settings } = await Bun.file(
    `${dir}/../${builds[0]}/settings.json`,
  ).json();
  assert(["script", "trace", "metal", "compare"].includes(mode), "Use scripted motion, not gesture pauses");
  assert(/^[a-f0-9]{40}$/.test(revision) && /^[a-f0-9]{64}$/.test(sha256) && typeof dirty === "boolean");
  // Re-run the foreground, cadence, movement and update checks, without needing Instruments.
  const run = evidence(await Bun.file(`${dir}/events.log`).text(), true);
  const { fps, intervalsMs, over33ms, skipped } = run.control!;
  let comparison = null;
  if (idle) {
    const [a, b] = await Promise.all(
      ["baseline", "candidate"].map((n) => Bun.file(`${root}/${n}/snapshot.json`).json()),
    );
    assert(
      !dirty && variant === "default" && b.revision === revision,
      "Idle candidate must match a clean default revision",
    );
    const { baseline, candidate, context, warnings, metrics } = compare(a, b);
    comparison = { baseline, candidate, context, warnings, metrics };
  }
  return {
    schema: "rtipp.evidence.v1",
    limits,
    source: { run: basename(dir), variant, mode, revision, sha256, dirty, chip, os, settings },
    presentations: {
      fps,
      intervalsMs,
      over33ms,
      skipped,
      stationary: run.stationary,
      scanoutOnTimeLateDropped: run.onTimeLateDropped,
    },
    ...chain(run.moves),
    comparison,
  };
}

function plot(intervals: number[]) {
  const top = Math.max(40_000, ...intervals);
  const y = (us: number) => 100 - (100 * us) / top;
  const bars = intervals.map((us, i) => `M${i} 100V${y(us).toFixed(2)}`).join("");
  return `<svg role="img" aria-label="Presentation interval ending at each movement in order, from zero to ${top / 1000} ms" viewBox="0 0 ${intervals.length} 100" width="100%" height="128" preserveAspectRatio="none">
  <path stroke="#83bcff" stroke-width=".8" d="${bars}"/>
  <path stroke="#ffbd70" stroke-dasharray="5 3" d="M0 ${y(33_000)}H${intervals.length}"/></svg>`;
}

function page(v: Awaited<ReturnType<typeof view>>) {
  const { a, b, d, tests, source: s, presentations: p, comparison: c } = v;
  const esc = (x: unknown) => Bun.escapeHTML(String(x));
  const ms = (us: number | null) => (us === null ? "—" : (us / 1000).toFixed(3));
  const table = (labels: string[], rows: unknown[][]) =>
    `<div><table><thead><tr>${labels.map((l) => `<th>${esc(l)}</th>`).join("")}</tr></thead><tbody>${rows.map((row) => `<tr>${row.map((x) => `<td>${esc(x)}</td>`).join("")}</tr>`).join("")}</tbody></table></div>`;
  return `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>rtipp · Performance evidence</title><style>
body{background:#101827;color:#eff5ff;font:16px/1.5 system-ui;max-width:1120px;margin:3rem auto;padding:0 4%;font-variant-numeric:tabular-nums}a,h2{color:#71e4cc}small,p{color:#bed0e6}h2{font-size:1.15rem;margin-top:2rem}div{overflow:auto}table{width:100%;text-align:right;white-space:nowrap;border-collapse:collapse}th,td{padding:.45rem;border-bottom:1px solid #354258}td:first-child,th:first-child{text-align:left}article{border-left:3px solid #ffbd70;padding-left:1rem;margin:1.4rem 0}strong{color:#ffcb87}
</style><body><small>RTIPP / ${esc(s.revision.slice(0, 9))}${s.dirty ? " · DIRTY" : ""} · ${esc(s.chip)} · macOS ${esc(s.os)} · ${esc(s.settings.screen)} (scale, Hz) · ${esc(s.mode)} / ${esc(s.run)} · <a href="performance.json">JSON</a></small>
<h1>${p.fps.toFixed(1)} FPS · ${p.over33ms} interval${p.over33ms === 1 ? "" : "s"} over 33 ms</h1>
<p>All presentations · 6 seconds · p95 ${p.intervalsMs.p95} ms · p99 ${p.intervalsMs.p99} ms · max ${p.intervalsMs.max} ms · ${p.skipped} skipped · ${p.stationary} stationary<br>Scanout counter deltas (on time / late / dropped): ${esc(p.scanoutOnTimeLateDropped?.join(" / ") ?? "—")} · separate from interval thresholds.</p>
<h2>A → B · Movement intervals → refresh association</h2>
${plot(v.movementIntervalsUs)}<small>Presentation interval ending at each movement, in order · dashed line = 33 ms · spacing is not elapsed time</small>
${table(
  ["Movement ending", "Total", "≥25 ms", "Below 25 ms"],
  [
    ["After update", b.refreshMovements, b.longRefresh, b.refreshMovements - b.longRefresh],
    [
      "Other",
      a.movements - b.refreshMovements,
      a.longAtLeast25ms - b.longRefresh,
      a.movements - b.refreshMovements - a.longAtLeast25ms + b.longRefresh,
    ],
  ],
)}
<p>${a.longAtLeast25ms} of ${a.movements} movements followed a presentation interval ≥25 ms; ${a.over33ms} over 33 ms. Redraw overlapped collection in ${b.longCollecting} of the ≥25 ms cases.</p>
<h2>D · Long intervals by sequence / ms</h2>
${
  d.length
    ? table(
        [
          "Frame",
          "Interval",
          "Update",
          "Rows",
          "Redraw",
          "Commit",
          "Layout",
          "Text",
          "Paint",
          "Acquire",
          "GPU",
          "End → present",
        ],
        d.map((m) => [
          m.seq,
          ms(m.intervalUs),
          m.refresh ? "yes" : "no",
          m.rows,
          ...[m.redrawUs, m.commitUs, m.layoutUs, m.textUs, m.paintUs, m.acquireUs, m.gpuUs, m.endToPresentUs].map(ms),
        ]),
      )
    : "No qualifying movements."
}
<p>${esc(v.limits)}</p><h2>Next experiments · not confirmed fixes</h2>
${tests.map((t) => `<article><strong>${esc(t.question)}</strong> · #${t.frames.join(", #")}<p>${esc(t.test)}</p>Acceptance: ${esc(t.accept)}</article>`).join("") || "No rule matched. Inspect the trace before proposing a change."}
<h2>Visible idle · separate diagnostic</h2>${
    c
      ? `<p>${esc(c.baseline.revision.slice(0, 9))} → ${esc(c.candidate.revision.slice(0, 9))} · ${esc(c.context.chip)} · ${c.context.repeats} × ${c.context.seconds}s. Medians; range direction is descriptive only.</p><strong>${esc(c.warnings.join(" · "))}</strong>${table(
          ["Metric", "Baseline", "Candidate", "Δ", "Range"],
          c.metrics.map((m) => [
            m.name,
            ...[m.baseline.median, m.candidate.median, m.delta].map((n) => +n.toFixed(4)),
            m.direction,
          ]),
        )}`
      : "Not supplied. Use --idle with matching snapshots. No CPU, memory or energy conclusion from frames."
  }</body></html>`;
}

export async function renderView(dir: string, idle = false) {
  const data = await view(dir, idle);
  const html = page(data);
  await json(`${dir}/performance.json`, data);
  await Bun.write(`${dir}/performance.html`, html);
  return `${dir}/performance.html`;
}

if (import.meta.main) {
  const [path, flag, extra] = Bun.argv.slice(2);
  assert(path && (!flag || flag === "--idle") && !extra, "Expected RUN_DIRECTORY [--idle]");
  console.log(await renderView(resolve(path), !!flag));
}
