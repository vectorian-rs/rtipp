import assert from "node:assert/strict";
import { createInterface } from "node:readline";
import { Readable } from "node:stream";
import { appendFileSync, copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { diagnostic } from "../diagnostic";
import { power, read, sample, spread } from "../usage";

const minutes = Number(Bun.argv[2] ?? 0);
assert([0, 10, 60, 480].includes(minutes) && Bun.argv.length <= 3, "Expected 0, 10, 60 or 480 minutes");
const root = "target/profile";
mkdirSync(root, { recursive: true });
const dir = mkdtempSync(`${root}/lifetimes-`);
console.log(dir);
function build(track: boolean) {
  const path = mkdtempSync(`${dir}/${track ? "tracked" : "control"}-`);
  const { name, instrument } = diagnostic(path, "fixture");
  copyFileSync("scripts/profile/lifetimes.rs", `${path}/src/main.rs`);
  copyFileSync("scripts/profile/operations.rs", `${path}/src/operations.rs`);
  if (!track) {
    instrument("main", [["const TRACK: bool = true;", "const TRACK: bool = false;"]]);
    instrument("operations", [["#[global_allocator]", ""]]);
  }
  // Reallocation replaces the old layout, even when the pointer stays put.
  instrument("operations", [
    ["add(1, n);", "$& RELEASED.set(RELEASED.get() + l.size() as u64);"],
    ["add(2, 0);", "$& RELEASED.set(RELEASED.get() + l.size() as u64);"],
  ]);
  appendFileSync(`${path}/src/operations.rs`, `
thread_local! { static RELEASED: Cell<u64> = const { Cell::new(0) }; }
pub fn counts() -> [u64; 5] {
    let [a, r, f, bytes] = COUNTS.get();
    [a, r, f, bytes, RELEASED.get()]
}
`);
  const target = "aarch64-apple-darwin";
  assert(Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", `${root}/build`,
    "--manifest-path", `${path}/Cargo.toml`, "--bin", name], { stderr: "inherit" }).success);
  const bin = `${path}/probe`;
  copyFileSync(`${root}/build/${target}/release/${name}`, bin);
  return bin;
}

const settings = power();
if (minutes) assert(settings.powerSource === "AC Power" && settings.lowPowerMode === 0, "Use AC with Low Power Mode off");
const metadata = {
  revision: read("git", "rev-parse", "HEAD"), dirty: !!read("git", "status", "--porcelain"), minutes, settings,
  chip: read("sysctl", "-n", "machdep.cpu.brand_string"), os: read("sw_vers", "-productVersion"),
};
const tracked = build(true), control = build(false);
assert.deepEqual(power(), settings);
await Bun.write(`${dir}/settings.json`, JSON.stringify(metadata));
const batches = { tracked: [] as number[], control: [] as number[] };
for (const bin of [control, tracked, tracked, control, tracked, control, control, tracked]) {
  const run = Bun.spawnSync([bin, "0"], { stderr: "inherit" });
  assert(run.success);
  const lines = run.stdout.toString().trim().split("\n");
  const ns = Number(lines.pop()?.match(/^batch (\d+)$/)?.[1]);
  assert(ns > 0);
  batches[bin === tracked ? "tracked" : "control"].push(ns / 1e6);
  if (bin === tracked) {
    const phases = lines.slice(1).map((line) => {
      const [phase, ...values] = line.split(" ");
      const [alloc, realloc, free, requested, released, outstanding] = values.map(Number);
      return { phase, alloc, realloc, free, requested, released, outstanding };
    });
    assert.deepEqual(phases.map((p) => p.phase), ["create", "grow", "shrink", "replace", "evict", "release"]);
    assert(phases[1].realloc && phases[2].realloc && phases[4].outstanding > 0 && phases[5].outstanding === 0);
    if (batches.tracked.length === 1) console.table(phases);
    appendFileSync(`${dir}/phases.jsonl`, JSON.stringify(phases) + "\n");
  }
}
await Bun.write(`${dir}/batches.json`, JSON.stringify(batches));
console.log("Wall ms / 100 cycles", { control: spread(batches.control), tracked: spread(batches.tracked) });
assert.deepEqual(power(), settings);
if (minutes) {
  const child = Bun.spawn([tracked, String(minutes)], { stdin: "pipe", stdout: "pipe", stderr: "inherit" });
  let next = 0;
  try {
    for await (const line of createInterface({ input: Readable.fromWeb(child.stdout) })) {
      if (!line.startsWith("minute ")) continue;
      const [, minute, ms] = line.split(" ").map(Number);
      assert.equal(minute, next++);
      assert(Math.abs(ms - minute * 60000) < 3000, "Missed checkpoint");
      assert.deepEqual(power(), settings);
      const { rss, footprint } = sample(child.pid);
      const point = { minute, ms, rss, footprint };
      appendFileSync(`${dir}/memory.jsonl`, JSON.stringify(point) + "\n");
      console.log(point);
      child.stdin.write("\n");
      await child.stdin.flush();
    }
    assert.equal(await child.exited, 0);
    assert.equal(next, minutes + 1);
  } finally {
    if (child.exitCode === null) child.kill();
  }
}
