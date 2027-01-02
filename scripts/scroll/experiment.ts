import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync } from "node:fs";
import { read, sample, spread } from "../usage";
import { native } from "../profile/native";
import { json } from "../profile/snapshot";
import { build } from "./build";
import { evidence } from "./frames";
import { ready } from "./ready";

const [mode = "gesture", variant = "default", extra] = Bun.argv.slice(2);
const system = mode === "scheduler-paused";
const cpuOnly = mode === "trace" || mode === "trace-paused" || system;
const traced = cpuOnly || mode === "metal";
assert(
  (traced || ["gesture", "script", "compare"].includes(mode)) && !extra,
  "Expected gesture | script | trace | trace-paused | scheduler-paused | metal | compare [variant]",
);
assert(variant === "default" || variant === "double" || variant === "damage" || variant === "large");
assert(mode !== "compare" || variant !== "default", "Compare default against double, damage or large");
const settings = ready();
mkdirSync("target", { recursive: true });
const root = mkdtempSync("target/frames-");
console.log(`Local evidence: ${root}`);
const binaries = new Map<string, string>();
for (const v of mode === "compare" ? ["default" as const, variant] : [variant]) {
  const dir = mkdtempSync(`${root}/${v}-`);
  const bin = build(dir, v);
  binaries.set(v, bin);
  const sha256 = new Bun.CryptoHasher("sha256").update(await Bun.file(bin).arrayBuffer()).digest("hex");
  await json(`${dir}/settings.json`, {
    mode,
    variant: v,
    sha256,
    settings,
    revision: read("git", "rev-parse", "HEAD"),
    dirty: !!read("git", "status", "--porcelain"),
    os: read("sw_vers", "-productVersion"),
    chip: read("sysctl", "-n", "machdep.cpu.brand_string"),
  });
}
const order = mode === "compare"
  ? ["default", variant, variant, "default", variant, "default", "default", variant]
  : [variant];
const results = [];
for (const [i, v] of order.entries()) {
  assert.deepEqual(ready(), settings);
  const dir = `${root}/${i}-${v}`;
  mkdirSync(dir);
  console.log(
    dir,
    mode === "gesture"
      ? "Scroll normally, pause, scroll again, then quit the probe with ⌘Q."
      : "Keep the default window visible and focused. Do not touch the mouse or trackpad.",
  );
  const path = `${dir}/events.log`;
  const control = system ? "trace-paused" : mode === "gesture" || cpuOnly ? mode : traced ? "trace" : "live";
  const child = Bun.spawn([binaries.get(v)!, control], {
    stdout: Bun.file(path),
    stderr: "inherit",
  });
  const timeout = setTimeout(() => {
    if (child.exitCode === null) child.kill();
  }, mode === "gesture" ? 180_000 : 25_000);
  try {
    const trace = traced
      ? await native(dir, child.pid, 14, cpuOnly ? "::clock_anchor" : undefined, "::clock_anchor", system)
      : null;
    let memory = null;
    if (!traced && mode !== "gesture") {
      await Bun.sleep(10_000);
      const { rss, footprint } = sample(child.pid);
      memory = { rss, footprint };
    }
    if (trace) await json(`${dir}/timeline.json`, trace);
    assert.equal(await child.exited, 0, "Probe interrupted or timed out");
    assert.deepEqual(ready(), settings);
    const data = evidence(await Bun.file(path).text(), mode !== "gesture", trace?.cpu, control === "trace-paused");
    await json(`${dir}/report.json`, data);
    const summary = {
      variant: v,
      moves: data.moves.length,
      fps: data.control?.fps ?? null,
      movedPerSec: data.control?.movedPerSec ?? null,
      late: data.late.frames,
      acquireP95Us: data.timesUs.acquire?.p95 ?? null,
      imageP95Us: data.timesUs.image?.p95 ?? null,
      gpuP95Us: data.timesUs.gpu?.p95 ?? null,
      partialWhole: data.partialWhole,
      uploads: data.writeCallsUploadedBytesSkippedBytes,
      memory,
    };
    results.push(summary);
    console.log(summary);
    if (mode === "gesture") {
      console.log(
        "Low FPS windows (µs)",
        data.publications.filter((p) => p.fps <= 40).slice(0, 10),
      );
    }
  } finally {
    clearTimeout(timeout);
    if (child.exitCode === null) child.kill();
  }
}
await json(`${root}/runs.json`, results);
if (mode === "compare") {
  for (const v of binaries.keys()) {
    const runs = results.filter((r) => r.variant === v);
    console.log(
      v,
      "presented FPS",
      spread(runs.map((r) => r.fps!)),
      "moves/s",
      spread(runs.map((r) => r.movedPerSec!)),
      "intervals ≥25 ms",
      spread(runs.map((r) => r.late)),
    );
  }
}
