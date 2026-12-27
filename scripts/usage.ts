import assert from "node:assert/strict";
import { dlopen, ptr } from "bun:ffi";

export function read(...cmd: string[]) {
  const result = Bun.spawnSync(cmd);
  return result.success ? result.stdout.toString().trim() : null;
}

// Read only the child, without spawning ps during a capture. Darwin rusage_info_v0:
// UUID, then ten uint64_t fields. User and system time are Mach ticks on arm64.
const { symbols } = dlopen("/usr/lib/libSystem.B.dylib", {
  proc_pid_rusage: { args: ["i32", "i32", "ptr"], returns: "i32" },
  mach_timebase_info: { args: ["ptr"], returns: "i32" },
});
export const scale = new Uint32Array(2);
assert.equal(symbols.mach_timebase_info(ptr(scale)), 0);
assert(scale[0] && scale[1]);
const usage = new BigUint64Array(12);
export function sample(pid: number) {
  if (symbols.proc_pid_rusage(pid, 0, ptr(usage)) !== 0) throw new Error("Cannot read child usage");
  return { at: performance.now(), ticks: usage[2] + usage[3], rss: Number(usage[8]), footprint: Number(usage[9]) };
}

export function spread(values: number[]) {
  values.sort((a, b) => a - b);
  const mid = (values.length - 1) / 2;
  const median = (values[Math.floor(mid)] + values[Math.ceil(mid)]) / 2;
  return { min: values[0], median, max: values.at(-1) };
}

export function power() {
  const source = read("pmset", "-g", "batt")?.match(/drawing from '([^']+)'/)?.[1];
  const mode = read("pmset", "-g")?.match(/lowpowermode\s+(\d+)/)?.[1];
  if (!source) throw new Error("Cannot verify power source");
  return { powerSource: source, lowPowerMode: mode === undefined ? null : Number(mode) };
}
