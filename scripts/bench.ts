import assert from "node:assert/strict";
import { realpathSync } from "node:fs";
import { power, read, sample, scale, spread } from "./usage";
import { foreground } from "./visible";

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
const attach = arg === "--attach";
const mode = attach ? Bun.argv[3] : null;
if (attach) assert(mode === "idle" || mode === "paused", "Specify idle or paused (set manually in rtipp)");
const minutes = attach ? Number(Bun.argv[4] ?? 1) : 1;
assert(Number.isInteger(minutes) && minutes >= 1 && minutes <= 60, "Expected 1–60 minutes");
const seconds = minutes * 60;
const runs = attach ? 1 : Number(Bun.argv[3] ?? 1);
if (!arg || Bun.argv.length > (attach ? 5 : 4) || !Number.isSafeInteger(runs) || runs < 1)
  throw new Error("Usage: bun scripts/bench.ts <release-binary> [runs]");
if (runs > 1 && !Bun.env.BUILD_REVISION) throw new Error("Set BUILD_REVISION to the release binary's git revision");
const binary = realpathSync(attach ? "target/rtipp.app/Contents/MacOS/rtipp" : arg);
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
if (attach) {
  assert(initialPower.powerSource === "AC Power" && initialPower.lowPowerMode === 0, "Use AC with Low Power Mode off");
  assert(Bun.spawnSync(["codesign", "--verify", "--strict", "target/rtipp.app"]).success);
}
function checkPower() {
  assert.deepEqual(power(), initialPower, "Power settings changed; repeat the series");
}

async function measure(run: number) {
  const attached = attach ? await foreground(binary) : null;
  if (!attached && read("pgrep", "-x", "rtipp")) throw new Error("Quit the other rtipp instance first");
  if (run > 1 && await digest() !== metadata.sha256) throw new Error("Binary changed between runs");
  checkPower();
  const loadAtLaunch = read("sysctl", "-n", "vm.loadavg");
  const utc = new Date().toISOString();
  const child = attached ? null : Bun.spawn([binary], { stdout: "ignore", stderr: "inherit" });
  const pid = attached?.pid ?? child!.pid;
  const stop = () => { child?.kill(); process.exit(1); };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  const guard = () => {
    attached?.check();
    checkPower();
  };
  try {
    // Place both endpoints between default 3s captures, not on the 30s tick.
    const warmupSeconds = 31.5;
    console.error(`Run ${run}/${runs}: leave the default window idle. Warm-up ${warmupSeconds}s + measurement ${seconds}s.`);
    const until = performance.now() + warmupSeconds * 1000;
    if (attached) {
      while (performance.now() + 2000 < until) {
        guard();
        await Bun.sleep(1800);
      }
      guard();
    }
    await Bun.sleep(Math.max(0, until - performance.now()));
    const first = sample(pid);
    let last = first;
    let rss = 0, footprint = 0;
    const memory = [];
    for (let i = 1; i <= seconds; i++) {
      await Bun.sleep(Math.max(0, first.at + i * 1000 - performance.now()));
      last = sample(pid);
      if (last.at - first.at - i * 1000 >= 1000) throw new Error("Missed sample; repeat the run");
      rss += last.rss;
      footprint += last.footprint;
      if (attached) {
        memory.push([last.rss, last.footprint]);
        if (i % 2 === 0) guard();
      }
    }
    const ms = last.at - first.at;
    // A window can be on screen but covered. Focus is a hint, not proof of visibility.
    const front = read("osascript", "-l", "JavaScript", "-e",
      `ObjC.import('AppKit'); $.NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier === ${pid}`);
    checkPower();
    if (attached) {
      assert.equal(front, "true");
      assert.equal(await digest(), metadata.sha256, "App rebuilt during measurement");
    }
    return { ...metadata, ...(attached && { operatorMode: mode, bounds: attached.bounds, rssFootprintBytes: memory }), run, utc, ...initialPower, loadAtLaunch, frontmostAtEnd: front === null ? null : front === "true",
      warmupSeconds, sampleSeconds: +(ms / 1000).toFixed(3),
      meanRssBytes: Math.round(rss / seconds), meanFootprintBytes: Math.round(footprint / seconds),
      meanCpuPercentOneCore: +cpuPercent(last.ticks - first.ticks, ms).toFixed(4) };
  } finally {
    if (child) {
      child.kill();
      await child.exited;
    }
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
