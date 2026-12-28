import assert from "node:assert/strict";
import { mkdtempSync } from "node:fs";
import { sample, scale } from "../usage";
import { metadata, record } from "./record";

const seconds = Number(Bun.argv[2] ?? 30);
assert(Number.isInteger(seconds) && seconds >= 6 && seconds <= 600, "Duration: 6–600 seconds per phase");
const target = "aarch64-apple-darwin";
const root = "target/profile";
const build = Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", `${root}/build`],
  { env: { ...process.env, CARGO_PROFILE_RELEASE_STRIP: "false" }, stdout: "inherit", stderr: "inherit" });
assert(build.success);
const bin = `${root}/build/${target}/release/rtipp`;
const info = await metadata(bin, seconds);
const dir = mkdtempSync(`${root}/${info.revision?.slice(0,7)}-`);
console.log(dir, "Keep the window visible and idle. Warming up for 6.5s, then measuring without a profiler.");
await record(dir, [bin], info, async pid => {
  await Bun.sleep(6500);
  const a = sample(pid);
  await Bun.sleep(seconds * 1000);
  const b = sample(pid);
  const idle = { ms: b.at - a.at, cpuPercent: Number(b.ticks - a.ticks) * scale[0] / scale[1] / ((b.at - a.at) * 1e4),
    rssBytes: b.rss, footprintBytes: b.footprint };
  console.log(idle, "Sampling wall stacks now");
  return { idle };
});
