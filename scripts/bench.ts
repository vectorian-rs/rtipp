import assert from "node:assert/strict";
import { realpathSync } from "node:fs";
import { power, read, sample, scale, spread } from "./usage";

function cpuPercent(ticks: bigint, ms: number) {
  assert(ticks >= 0n && ms > 0);
  return Number(ticks) * scale[0] / scale[1] / (ms * 1e6) * 100;
}

const arg = Bun.argv[2];
if (arg === "--self-check") {
  assert.equal(cpuPercent(BigInt(scale[1]) * 1000000n, scale[0]), 100);
  assert.throws(() => cpuPercent(-1n, 1000));
  assert.deepEqual(spread([3, 1, 2]), { min: 1, median: 2, max: 3 });
  assert.equal(spread([4, 1]).median, 2.5);
  const own = sample(process.pid);
  assert(own.rss > 0 && own.footprint > 0 && own.ticks > 0n);
  process.exit(0);
}
const runs = Number(Bun.argv[3] ?? 1);
if (!arg || Bun.argv.length > 4 || !Number.isSafeInteger(runs) || runs < 1)
  throw new Error("Usage: bun scripts/bench.ts <release-binary> [runs]");
if (runs > 1 && !Bun.env.BUILD_REVISION) throw new Error("Set BUILD_REVISION to the release binary's git revision");
const binary = realpathSync(arg);
const file = Bun.file(binary);
const digest = async () => new Bun.CryptoHasher("sha256").update(await Bun.file(binary).arrayBuffer()).digest("hex");
const metadata = {
  revision: Bun.env.BUILD_REVISION ?? null,
  chip: read("sysctl", "-n", "machdep.cpu.brand_string"),
  macOS: read("sw_vers", "-productVersion"),
  arch: read("lipo", "-archs", binary),
  minOS: read("xcrun", "vtool", "-show-build", binary)?.match(/minos\s+(\S+)/)?.[1] ?? null,
  bytes: file.size,
  sha256: await digest(),
};
if (metadata.arch !== "arm64") throw new Error("Expected a native arm64 executable");

const initialPower = power();
function checkPower() {
  assert.deepEqual(power(), initialPower, "Power settings changed; repeat the series");
}

async function measure(run: number) {
  if (read("pgrep", "-x", "rtipp")) throw new Error("Quit the other rtipp instance first");
  if (run > 1 && await digest() !== metadata.sha256) throw new Error("Binary changed between runs");
  checkPower();
  const loadAtLaunch = read("sysctl", "-n", "vm.loadavg");
  const utc = new Date().toISOString();
  const child = Bun.spawn([binary], { stdout: "ignore", stderr: "inherit" });
  const stop = () => { child.kill(); process.exit(1); };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  try {
    // Place both endpoints between default 3s display updates, not on the 30s tick.
    const warmupSeconds = 31.5;
    console.error(`Run ${run}/${runs}: leave the default window idle. Warm-up ${warmupSeconds}s + measurement 60s.`);
    await Bun.sleep(warmupSeconds * 1000);
    const first = sample(child.pid);
    let last = first;
    let rss = 0, footprint = 0;
    for (let i = 1; i <= 60; i++) {
      await Bun.sleep(Math.max(0, first.at + i * 1000 - performance.now()));
      last = sample(child.pid);
      if (last.at - first.at - i * 1000 >= 1000) throw new Error("Missed sample; repeat the run");
      rss += last.rss;
      footprint += last.footprint;
    }
    const ms = last.at - first.at;
    // A window can be on screen but covered. Focus is a hint, not proof of visibility.
    const front = read("osascript", "-l", "JavaScript", "-e",
      `ObjC.import('AppKit'); $.NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier === ${child.pid}`);
    checkPower();
    return { ...metadata, run, utc, ...initialPower, loadAtLaunch, frontmostAtEnd: front === null ? null : front === "true",
      warmupSeconds, sampleSeconds: +(ms / 1000).toFixed(3),
      meanRssBytes: Math.round(rss / 60), meanFootprintBytes: Math.round(footprint / 60),
      meanCpuPercentOneCore: +cpuPercent(last.ticks - first.ticks, ms).toFixed(4) };
  } finally {
    child.kill();
    await child.exited;
    process.off("SIGINT", stop);
    process.off("SIGTERM", stop);
  }
}

const results = [];
for (let run = 1; run <= runs; run++) {
  const result = await measure(run);
  console.log(JSON.stringify(result));
  results.push(result);
}
if (runs > 1) console.error({
  cpuPercentOneCore: spread(results.map(r => r.meanCpuPercentOneCore)),
  rssBytes: spread(results.map(r => r.meanRssBytes)),
  footprintBytes: spread(results.map(r => r.meanFootprintBytes)),
});
