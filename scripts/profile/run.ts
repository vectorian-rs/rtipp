import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { power, read, sample, scale } from "../usage";
import { report } from "./stacks";

const seconds = Number(Bun.argv[2] ?? 30);
assert(Number.isInteger(seconds) && seconds >= 6 && seconds <= 600, "Duration: 6–600 seconds per phase");
const target = "aarch64-apple-darwin";
const root = "target/profile";
const revision = read("git", "rev-parse", "HEAD");
const dirty = read("git", "status", "--porcelain", "--", "src", "Cargo.toml", "Cargo.lock") !== "";
const build = Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", `${root}/build`],
  { env: { ...process.env, CARGO_PROFILE_RELEASE_STRIP: "false" }, stdout: "inherit", stderr: "inherit" });
assert(build.success);
const bin = `${root}/build/${target}/release/rtipp`;
const sha256 = new Bun.CryptoHasher("sha256").update(await Bun.file(bin).arrayBuffer()).digest("hex");
const dir = mkdtempSync(`${root}/${revision?.slice(0,7)}-`);
const raw = `${dir}/sample.txt`;
const metadata = { revision, dirty, sha256, seconds, power: power(), chip: read("sysctl", "-n", "machdep.cpu.brand_string"),
  macOS: read("sw_vers", "-productVersion"), rust: read("rustc", "-V") };
console.log(dir, "Keep the window visible and idle. Warming up for 6.5s, then measuring without a profiler.");
const child = Bun.spawn([bin], { stdout: "ignore", stderr: "ignore" });
let profiler: Bun.Subprocess | undefined;
const stop = () => {
  profiler?.kill();
  child.kill();
  rmSync(raw, { force: true });
  process.exit(1);
};
process.once("SIGINT", stop);
process.once("SIGTERM", stop);
try {
  await Bun.sleep(6500);
  const a = sample(child.pid);
  await Bun.sleep(seconds * 1000);
  const b = sample(child.pid);
  const idle = { ms: b.at - a.at, cpuPercent: Number(b.ticks - a.ticks) * scale[0] / scale[1] / ((b.at - a.at) * 1e4),
    rssBytes: b.rss, footprintBytes: b.footprint };
  console.log(idle, "Sampling wall stacks now");
  profiler = Bun.spawn(["/usr/bin/sample", String(child.pid), String(seconds), "1", "-file", raw], { stderr: "inherit" });
  assert.equal(await profiler.exited, 0);
  assert(child.exitCode === null && child.signalCode === null, "Profile interrupted");
  assert.deepEqual(power(), metadata.power, "Power changed");
  await report(dir, readFileSync(raw, "utf8"), { ...metadata, idle });
} finally {
  child.kill();
  await child.exited;
  rmSync(raw, { force: true });
}
