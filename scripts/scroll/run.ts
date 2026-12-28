import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync } from "node:fs";
import { power, read, sample, scale, spread } from "../usage";
import { build } from "./build";
import { report } from "./report";

function ready() {
  const session = read("ioreg", "-n", "Root", "-d1", "-a");
  assert(session && !/CGSSessionScreenIsLocked<\/key>\s*<true\/>/.test(session), "Unlock the screen");
  assert(!read("pgrep", "-x", "rtipp|rtipp-scroll|cargo|rustc"), "Quit rtipp and finish builds first");
  const screen = read("osascript", "-l", "JavaScript", "-e",
    "ObjC.import('AppKit'); const s=$.NSScreen.mainScreen; [s.backingScaleFactor,s.maximumFramesPerSecond].join(',')");
  assert(screen);
  const supply = power();
  assert(supply.powerSource === "AC Power" && supply.lowPowerMode === 0, "Use AC with Low Power Mode off");
  return { ...supply, screen };
}

const modes = ["baseline", "live", "paused", "collect", "no-fps"];
mkdirSync("target", { recursive: true });
const dir = mkdtempSync("target/scroll-");
console.error(`Local evidence: ${dir}`);
const bin = build(dir);
const settings = ready();
const hash = new Bun.CryptoHasher("sha256").update(await Bun.file(bin).arrayBuffer()).digest("hex");
await Bun.write(`${dir}/settings.json`, JSON.stringify({ settings, hash, revision: read("git", "rev-parse", "HEAD"),
  dirty: !!read("git", "status", "--porcelain"), os: read("sw_vers", "-productVersion"), chip: read("sysctl", "-n", "machdep.cpu.brand_string") }));

async function run(mode: string, round: number) {
  assert.deepEqual(ready(), settings);
  const path = `${dir}/${round}-${mode}`;
  const child = Bun.spawn([bin, mode], { stdout: Bun.file(`${path}.trace`), stderr: "inherit" });
  const timeout = setTimeout(() => child.kill(), 16000);
  try {
    await Bun.sleep(5500);
    const a = sample(child.pid);
    await Bun.sleep(6000);
    const b = sample(child.pid);
    assert.equal(await child.exited, 0, "Probe interrupted");
    assert.deepEqual(ready(), settings);
    const result = report(await Bun.file(`${path}.trace`).text(), mode);
    const elapsedMs = b.at - a.at;
    assert(Math.abs(elapsedMs - 6000) < 100, "Interrupted CPU measurement");
    const cpuMs = Number(b.ticks - a.ticks) * scale[0] / scale[1] / 1e6;
    const cpu = 100 * cpuMs / elapsedMs;
    const row = { ...result, cpu, elapsedMs, cpuMsPerMove: cpuMs / (result.movedPerSec * 6),
      rss: b.rss, footprint: b.footprint };
    await Bun.write(`${path}.json`, JSON.stringify(row));
    console.log(round, mode, result.fps.toFixed(1), result.intervalsMs.p95, result.mountStagesMs.runtime.p95, cpu.toFixed(2));
    return row;
  } finally {
    clearTimeout(timeout);
    if (child.exitCode === null) child.kill();
  }
}

const results = [];
for (let round = 0; round < 3; round++) {
  for (const mode of modes) results.push(await run(mode, round));
  modes.push(modes.shift()!);
}
for (const mode of modes) {
  const rows = results.filter(r => r.mode === mode);
  console.log(mode, { fps: spread(rows.map(r => r.fps)), cpu: spread(rows.map(r => r.cpu)),
    mountP95: spread(rows.map(r => r.mountStagesMs.runtime.p95)) });
}
