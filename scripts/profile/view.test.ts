import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { renderView } from "./view";

// A six-second scripted fixture. Keep each offset tied to draw time.
function events(gaps: number[]) {
  const lines = ["size 1160 740", "focus 1 1", "update 100 1 800"];
  for (let seq = 0; seq < 360; seq++) {
    const t = 5_500_000 + Math.round((seq * 1e6) / 60) + (gaps[seq - 1] ?? 0);
    const y = t / 1000 - 5000;
    if (seq === 1 || seq === 180) lines.push(`capture ${t - 500}`, `update ${t - 400} 100 800`);
    lines.push(
      `draw ${seq} ${t} ${y} 5 3000 450 300 200 100 80 10 5`,
      `position ${seq} 0 ${y}`,
      `present ${seq} ${t + 1000}`,
    );
    if (seq) lines.push(`movement ${seq}`);
  }
  return lines.join("\n");
}

test("one chain for both audiences; exact thresholds, missing telemetry, no fabricated fixes", async () => {
  const root = mkdtempSync(`${tmpdir()}/rtipp-view-`),
    dir = `${root}/0-default`;
  try {
    await Bun.write(
      `${root}/default-test/settings.json`,
      JSON.stringify({
        mode: "script",
        chip: "<script>",
        settings: {},
        revision: "a".repeat(40),
        sha256: "b".repeat(64),
        dirty: false,
      }),
    );
    const read = () => Bun.file(`${dir}/performance.json`).json();
    await Bun.write(`${dir}/events.log`, events([8333, 0, 16333, 0, 16335]));
    const html = await Bun.file(await renderView(dir)).text();
    const v = await read();
    expect(v.a).toEqual({ movements: 359, longAtLeast25ms: 3, over33ms: 1 });
    expect(v.b.longRefresh).toBe(1);
    expect(v.d[0].gpuUs).toBeNull();
    expect(v.tests[0].frames).toEqual([1]);
    expect(html).toContain(v.tests[0].question);
    expect(html).toContain("&lt;script&gt;");
    expect(v.comparison).toBeNull();
    await Bun.write(`${dir}/events.log`, events([]));
    await renderView(dir);
    expect((await read()).tests).toEqual([]);
    await Bun.write(`${dir}/events.log`, events([]).replace("focus 1 1", "focus 1 0"));
    await expect(renderView(dir)).rejects.toThrow("foreground");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
