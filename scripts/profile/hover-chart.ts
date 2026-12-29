import assert from "node:assert/strict";
import type { Sample } from "./native";
import type { stats } from "./hover";

type Stats = ReturnType<typeof stats>;
const modes = ["direct", "retained"] as const;
const esc = Bun.escapeHTML;
const short = (f: string) => f.split("::<")[0].split("::").at(-1)!;
// Four adjacent, regularly spaced observations. Don't stretch a sample across a scheduling gap.
export function excerpt(cpu: Sample[], marker: string) {
  let best: Sample[] | undefined;
  let score = -1;
  for (let i = 0; i + 4 <= cpu.length; i++) {
    if (!cpu[i].frames.some((f) => f.includes(marker))) continue;
    const group = cpu.slice(i, i + 4);
    if (
      !group.every(
        (r, j) =>
          r.thread === cpu[i].thread &&
          Math.abs(r.at - cpu[i].at - j * 1e6) < 15000 &&
          r.frames.some((f) => f.includes("PaintBuildCoreExt>::build")),
      )
    )
      continue;
    // Prefer readable examples, not a random estimate of the path's prevalence.
    const names = group.flatMap(children).map(short);
    const readable = names.filter((n) => !n.startsWith("OUTLINED_FUNCTION"));
    const value =
      new Set(readable).size +
      (names.includes("paint_node_box") ? 5 : 0) +
      (names.includes("keep_copy_siblings") ? 5 : 0);
    if (value > score) {
      best = group;
      score = value;
    }
  }
  assert(best, `No continuous paint excerpt for ${marker}`);
  return best;
}
function children(sample: Sample) {
  const i = sample.frames.findIndex((f) => f.includes("PaintBuildCoreExt>::build"));
  return sample.frames.slice(i + 1, i + 5);
}
export function chart(cpu: Record<string, Sample[]>, summary: Record<string, Stats>, chip: string, repeats: number) {
  const a = summary.direct,
    b = summary.retained;
  const ink = "#102339",
    muted = "#465e72",
    blue = "#c2daf3",
    orange = "#ffb77c",
    teal = "#74dfc9";
  const nodes: string[] = [];
  function rect(x: number, y: number, w: number, h: number, color: string) {
    nodes.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="4" fill="${color}"/>`);
  }
  function label(
    x: number,
    y: number,
    str: string,
    size = 18,
    color = ink,
    weight = 500,
    anchor = "start",
    mono = false,
  ) {
    nodes.push(
      `<text x="${x}" y="${y}" fill="${color}" font-size="${size}" text-anchor="${anchor}" font-weight="${weight}" font-family="${mono ? "Menlo,monospace" : "Helvetica Neue,Arial,sans-serif"}">${esc(str)}</text>`,
    );
  }
  rect(0, 0, 1240, 1120, "#f5f8fc");
  label(40, 44, "RTIPP    /    RUNE     •     CPU TIME PROFILER", 16, muted, 700);
  label(
    40,
    94,
    b.paint.median < a.paint.median ? "Same hover, less work per repaint" : "Same hover, two paint paths",
    40,
    ink,
    700,
  );
  label(
    40,
    131,
    "Read down for callers → callees, across for time. Each column is a 1 ms CPU sample, not a frame.",
    21,
    muted,
  );
  const markers = ["paint_leaf_text", "keep_replay_clean"];
  for (const [k, mode] of modes.entries()) {
    const group = excerpt(cpu[mode], markers[k]);
    const y = 178 + 260 * k;
    label(40, y, k ? "02    Retained paint" : "01    Direct paint", 23, ink, 700);
    label(
      1200,
      y,
      k ? "Replay clean content; still paint changed nodes" : "Build node boxes and emit text",
      19,
      muted,
      500,
      "end",
    );
    for (const [j, s] of group.entries()) {
      const x = 40 + j * 291;
      label(x + 143, y + 29, `${(s.at / 1e6).toFixed(3)} ms`, 15, muted, 500, "middle", true);
      const stack = children(s);
      nodes.push(`<g><title>${esc(s.frames.join(" → "))}</title>`);
      stack.forEach((f, i) => {
        const n = short(f) + (i === 3 && f !== s.frames.at(-1) ? " …" : "");
        const color =
          /keep_|extend_from_slice|memmove/.test(n) && stack.some((t) => t.includes("keep_replay_clean"))
            ? teal
            : /^paint_/.test(n)
              ? orange
              : "#dfe8f3";
        rect(x, y + 72 + 32 * i, 287, 29, color);
        label(x + 143, y + 92 + 32 * i, n, Math.min(16, 430 / n.length), ink, 500, "middle", true);
      });
      nodes.push("</g>");
    }
    rect(40, y + 39, 1160, 29, blue);
    label(620, y + 59, "PaintBuildCoreExt::build", 17, ink, 600, "middle", true);
  }
  label(
    40,
    661,
    "Selected excerpts from separate traces. Orange: painting nodes. Green: replaying cached content.",
    18,
    muted,
  );
  rect(32, 688, 1176, 328, ink);
  label(56, 728, "What changed over 120 pointer steps?", 26, "white", 700);
  const right = (x: number, y: number, s: string, c = "white") => label(x, y, s, 19, c, 500, "end", true);
  const max = Math.max(a.frame.median, b.frame.median);
  for (const [i, s] of [a, b].entries()) {
    const y = 754 + 43 * i;
    label(56, y + 20, i ? "Retained" : "Direct", 19, "white");
    rect(196, y, (800 * s.frame.median) / max, 26, i ? teal : orange);
    right(1177, y + 20, s.frame.median.toFixed(2) + " ms");
  }
  for (const [i, title] of ["Frame CPU", "↳ Paint CPU", "p95 / frame", "Paint calls"].entries()) {
    const x = 480 + i * 228;
    right(x, 871, title, "#b3cce4");
    for (const [j, s] of [a, b].entries()) {
      const y = 906 + 32 * j;
      if (!i) label(56, y, j ? "Retained" : "Direct", 19, "white");
      right(
        x,
        y,
        [
          s.frame.median.toFixed(2) + " ms",
          s.paint.median.toFixed(2) + " ms",
          s.p95.median.toFixed(3) + " ms",
          String(s.stages[0].median),
        ][i],
      );
    }
  }
  const saved = a.frame.median - b.frame.median;
  assert(max > 0 && a.frame.median > 0);
  label(
    56,
    987,
    `${Math.abs(saved).toFixed(2)} ms ${saved > 0 ? "less" : saved < 0 ? "more" : "change in"} frame CPU (${Math.abs((100 * saved) / a.frame.median).toFixed(1)}%)  ·  Paint is included in frame CPU.`,
    22,
    saved >= 0 ? teal : orange,
    600,
  );
  label(
    40,
    1051,
    `${chip}  ·  2,000 invented rows  ·  120 simulated Hz  ·  ${repeats} alternating pairs  ·  medians of untraced runs`,
    18,
    muted,
  );
  label(
    40,
    1085,
    "Thread CPU only, not GPU time or display latency. Stack excerpts illustrate paths, not their relative cost.",
    18,
    muted,
  );
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1240" height="1120" viewBox="0 0 1240 1120" role="img"><title>Rune hover: direct versus retained paint</title>${nodes.join("")}</svg>`;
}
