import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { diagnostic } from "../scroll/build";
import { power, spread } from "../usage";
import { metadata, record } from "./record";

const rounds = Number(Bun.argv[2] ?? 30);
assert(Number.isInteger(rounds) && rounds >= 6 && rounds <= 600 && rounds % 6 === 0, "Use a multiple of six, 6–600");
const root = "target/profile";
mkdirSync(root, { recursive: true });
const dir = mkdtempSync(`${root}/sampler-`);
const { name, instrument } = diagnostic(dir);
copyFileSync("scripts/profile/sampler.rs", `${dir}/src/main.rs`);
// Keep the two libproc callers visible under release LTO. Never patch the shipping crate.
instrument("sample", [
  ...["fn disk_bytes(", "fn task_info(", "fn process_rows(", "pub fn capture("].map(f => [f, `#[inline(never)]\n${f}`] as [string,string]),
  ["selected: &[Identity],\n    ) -> Result", "selected: &[Identity], mode: usize,\n    ) -> Result"],
  ["let processes = unsafe {", "let processes = if mode == 2 { Some(Vec::new()) } else { unsafe {"],
  [".ok_or(\"Cannot list processes\")?;", "}.ok_or(\"Cannot list processes\")?;"],
  ["let rows = self.process_rows(", `if mode == 2 {
      return Ok((Capture { at, cpu, used, total, overview, rows: Vec::new() }, Paths::new()));
  }
  let rows = self.process_rows(mode,`],
  ["processes: &[Kinfo],", "mode: usize, processes: &[Kinfo],"],
  ["let disk = disk_bytes(pid);", "let disk = if mode == 1 { None } else { disk_bytes(pid) };"],
]);
const target = "aarch64-apple-darwin";
assert(Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", `${root}/build`,
  "--manifest-path", `${dir}/Cargo.toml`, "--bin", name], { env: { ...process.env, CARGO_PROFILE_RELEASE_STRIP: "false" }, stderr: "inherit" }).success);
const bin = `${root}/build/${target}/release/${name}`;
const info = await metadata(bin, rounds);
console.log(dir, "Measuring sampler thread CPU, then full-only stacks");
const run = Bun.spawnSync([bin, String(rounds)], { stderr: "inherit" });
assert(run.success);
const rows: number[][] = run.stdout.toString().trim().split("\n").map(line => JSON.parse(line));
assert.equal(rows.length, rounds);
assert(rows.every(row => row.length === 3 && row.every(n => Number.isSafeInteger(n) && n > 0)));
const ms = (a: number, b?: number) => spread(rows.map(row => (row[a] - (b === undefined ? 0 : row[b])) / 1e6));
const cpuMs = { full: ms(0), noDisk: ms(1), systemOnly: ms(2), diskDelta: ms(0,1), processDelta: ms(0,2) };
console.log(cpuMs);
assert.deepEqual(power(), info.power);
await Bun.write(`${dir}/cpu.json`, JSON.stringify({ ...info, cpuMs, columnsNs: ["full", "noDisk", "systemOnly"], rows }, null, 2));
await record(dir, [bin, "0"], info, async () => {
  await Bun.sleep(3500);
  return { cpuMs };
});
