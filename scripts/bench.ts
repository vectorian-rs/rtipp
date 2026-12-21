import assert from "node:assert/strict";
import { realpathSync } from "node:fs";

function read(...cmd: string[]) {
  const result = Bun.spawnSync(cmd);
  return result.success ? result.stdout.toString().trim() : null;
}

// macOS ps reports cumulative CPU minutes:seconds and resident KiB.
function parseSample(line: string | null) {
  const match = line?.match(/^(\d+):(\d+\.\d+)\s+(\d+)$/);
  if (!match) throw new Error("Missing process or unexpected ps output");
  return { cpu: Number(match[1]) * 60 + Number(match[2]), rss: Number(match[3]) * 1024 };
}

const arg = Bun.argv[2];
if (arg === "--self-check") {
  assert.deepEqual(parseSample("1:02.50  2048"), { cpu: 62.5, rss: 2097152 });
  assert.throws(() => parseSample(null));
  assert.throws(() => parseSample("bad"));
  process.exit(0);
}
if (!arg || Bun.argv.length !== 3) throw new Error("Usage: bun scripts/bench.ts <release-binary>");
const binary = realpathSync(arg);
const file = Bun.file(binary);
const metadata = {
  utc: new Date().toISOString(),
  revision: Bun.env.BUILD_REVISION ?? null,
  chip: read("sysctl", "-n", "machdep.cpu.brand_string"),
  macOS: read("sw_vers", "-productVersion"),
  arch: read("lipo", "-archs", binary),
  minOS: read("xcrun", "vtool", "-show-build", binary)?.match(/minos\s+(\S+)/)?.[1] ?? null,
  bytes: file.size,
  sha256: new Bun.CryptoHasher("sha256").update(await file.arrayBuffer()).digest("hex"),
};
if (metadata.arch !== "arm64") throw new Error("Expected a native arm64 executable");

const child = Bun.spawn([binary], { stdout: "ignore", stderr: "inherit" });
const sample = () => parseSample(read("ps", "-p", String(child.pid), "-o", "time=,rss="));
for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, () => {
    child.kill();
    process.exit(1);
  });
}
try {
  console.error(`PID ${child.pid}: warming up 30s, sampling idle for 60s`);
  await Bun.sleep(30_000);
  const first = sample();
  const start = performance.now();
  let last = first;
  let rss = 0;
  for (let i = 1; i <= 60; i++) {
    await Bun.sleep(Math.max(0, start + i * 1000 - performance.now()));
    last = sample();
    rss += last.rss;
  }
  const elapsed = (performance.now() - start) / 1000;
  const cpu = (last.cpu - first.cpu) * 100 / elapsed;
  console.log(JSON.stringify({ ...metadata, warmupSeconds: 30, sampleSeconds: +elapsed.toFixed(3),
    meanRssBytes: Math.round(rss / 60), meanCpuPercentOneCore: +cpu.toFixed(4) }));
} finally {
  child.kill();
  await child.exited;
}
