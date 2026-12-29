import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync } from "node:fs";
import { power, read } from "../usage";
import { metadata } from "./record";
import { build } from "./build";
import { measure, traceRun } from "./measure";
import { svg } from "./stacks";
import type { Trace } from "./native";

export const root = "target/performance";
export const version = "rtipp.performance.v1";
export const json = (file: string, data: unknown) => Bun.write(file, JSON.stringify(data, null, 2) + "\n");

export function attribution(trace: Trace) {
  const self = new Map<string, number>(),
    inclusive = new Map<string, number>(),
    subsystems = new Map<string, number>(),
    paths = new Map<string, number>();
  const inc = (m: Map<string, number>, key: string) => m.set(key, (m.get(key) ?? 0) + 1);
  const ranked = (m: Map<string, number>) => [...m].sort((a, b) => b[1] - a[1]);
  const groups = ["sampler", "text", "layout", "paint", "metal", "Rune", "app"];
  const patterns = [
    /rtipp_performance::sample::/,
    /rune_(text|font)::/,
    /rune_layout::/,
    /rune_(?:runtime_)?paint::/,
    /Metal|IOGPU|rune_metal/,
    /rune_/,
    /rtipp_(?:performance|hover\w*)::/,
  ];
  for (const { frames } of trace.cpu) {
    inc(self, frames.at(-1)!);
    for (const f of new Set(frames)) inc(inclusive, f);
    const group = frames
      .toReversed()
      .map((f) => patterns.findIndex((p) => p.test(f)))
      .find((i) => i >= 0);
    inc(subsystems, group === undefined ? "other" : groups[group]);
    inc(paths, frames.map((f) => f.replaceAll(";", ",")).join(";"));
  }
  const stages: Record<string, { count: number; ns: number }> = {};
  for (const { stage, ns } of trace.metal) {
    const v = (stages[stage] ??= { count: 0, ns: 0 });
    v.count++;
    v.ns += ns;
  }
  return {
    samples: trace.cpu.length,
    self: ranked(self),
    inclusive: ranked(inclusive),
    subsystems: ranked(subsystems),
    paths: ranked(paths),
    stages,
  };
}

export async function collect(bin: string, dir: string, seconds: number, repeats: number) {
  const info = await metadata(bin, seconds);
  const smoke = seconds < 30;
  assert(info.revision && info.chip && info.macOS && info.rust);
  const context = {
    chip: info.chip,
    macOS: info.macOS,
    rust: info.rust,
    power: info.power,
    arch: read("uname", "-m"),
    instruments: read("xcrun", "xctrace", "version"),
    workload: "default CPU 1160x740, idle, 3s captures",
    seconds,
    repeats,
    warmupMs: 4500,
    smoke,
    probe: "release LTO, symbols, Rust allocator counters, stage hooks, sampler boundaries v1",
  };
  const verify = () => {
    assert.deepEqual(power(), info.power, "Power changed");
    assert(smoke || !read("pgrep", "-x", "rtipp"), "Quit rtipp for a controlled run");
  };
  const runs = [];
  for (let i = 0; i < repeats; i++) {
    verify();
    console.log(`Untraced run ${i + 1}/${repeats} · leave the window visible and idle`);
    runs.push(await measure(bin, dir, seconds));
  }
  verify();
  console.log("Separate Instruments trace");
  const trace = await traceRun(bin, dir, seconds);
  verify();
  const profile = attribution(trace);
  const timeline = await Bun.file(`${import.meta.dir}/timeline.html`).text();
  await Bun.write(
    `${dir}/timeline.html`,
    timeline.replace("TRACE_JSON", () => JSON.stringify(trace).replaceAll("<", "\\u003c")),
  );
  await Bun.write(
    `${dir}/flame.svg`,
    svg(profile.paths, profile.samples, `${profile.samples} running CPU samples · 1 ms weight · not GPU time`),
  );
  const snapshot = {
    schema: version,
    revision: info.revision,
    sha256: info.sha256,
    utc: new Date().toISOString(),
    context,
    runs,
    profile,
  };
  await json(`${dir}/snapshot.json`, snapshot);
  return snapshot;
}
export type Snapshot = Awaited<ReturnType<typeof collect>>;

if (import.meta.main) {
  const [slot, duration = "30", count = "5"] = Bun.argv.slice(2);
  const seconds = Number(duration),
    repeats = Number(count);
  assert(
    ["baseline", "candidate"].includes(slot) &&
      Number.isInteger(seconds) &&
      seconds >= 6 &&
      seconds <= 60 &&
      seconds % 3 === 0 &&
      Number.isInteger(repeats) &&
      repeats >= 3 &&
      repeats <= 20,
    "baseline|candidate [seconds: 6–60 multiple of 3] [runs: 3–20]",
  );
  const dest = `${root}/${slot}`;
  assert(!existsSync(dest), `Archive ${dest} before replacing it`);
  const clean = () => assert.equal(read("git", "status", "--porcelain"), "", "Commit changes before measuring");
  clean();
  const rev = read("git", "rev-parse", "HEAD");
  mkdirSync(root, { recursive: true });
  const dir = mkdtempSync(`${root}/.capture-`);
  try {
    const snapshot = await collect(build(), dir, seconds, repeats);
    clean();
    assert.equal(snapshot.revision, rev);
    assert.equal(read("git", "rev-parse", "HEAD"), rev);
    renameSync(dir, dest);
    console.log(dest);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
