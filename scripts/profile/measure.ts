import assert from "node:assert/strict";
import { readFileSync, rmSync } from "node:fs";
import { sample, scale } from "../usage";
import { native } from "./native";

export function operations(lines: string, expected: number) {
  const ops: Record<
    string,
    { calls: number; units: number; ns: number; alloc: number; realloc: number; free: number; requestedBytes: number }
  > = {};
  let encoded = 0;
  for (const line of lines.trim().split("\n")) {
    if (line === "encoded") {
      encoded++;
      continue;
    }
    const [tag, name, ...fields] = line.split(" ");
    const values = fields.map(Number);
    assert(
      tag === "op" && fields.length === 7 && values.every((v) => Number.isSafeInteger(v) && v >= 0),
      "Invalid operation record",
    );
    const [calls, units, ns, alloc, realloc, free, bytes] = values;
    if (name === "capture") assert(units > 0, "Capture failed or empty");
    const op = (ops[name] ??= { calls: 0, units: 0, ns: 0, alloc: 0, realloc: 0, free: 0, requestedBytes: 0 });
    op.calls += calls;
    op.units += units;
    op.ns += ns;
    op.alloc += alloc;
    op.realloc += realloc;
    op.free += free;
    op.requestedBytes += bytes;
  }
  assert(
    ops.capture?.calls === expected &&
      ops.processLoop?.calls === expected &&
      ops.capture.units === ops.processLoop.units,
    "Wrong capture or row count",
  );
  assert(encoded >= expected && ops.redraw?.calls >= expected, "Missing rendered update");
  return { encoded, ops };
}

async function child<T>(bin: string, dir: string, run: (pid: number, path: string) => Promise<T>) {
  const path = `${dir}/operations.txt`;
  const proc = Bun.spawn([bin], { stdout: Bun.file(path), stderr: "ignore" });
  const stop = () => {
    proc.kill();
    process.exit(1);
  };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  try {
    await Bun.sleep(4500);
    const result = await run(proc.pid, path);
    assert(proc.exitCode === null && proc.signalCode === null, "Probe exited");
    return result;
  } finally {
    proc.kill();
    await proc.exited;
    process.off("SIGINT", stop);
    process.off("SIGTERM", stop);
    rmSync(path, { force: true });
  }
}

export const traceRun = (bin: string, dir: string, seconds: number) =>
  child(bin, dir, (pid) => native(dir, pid, seconds));
export const measure = (bin: string, dir: string, seconds: number) =>
  child(bin, dir, async (pid, path) => {
    const warm = readFileSync(path, "utf8");
    const first = sample(pid);
    let last = first,
      rss = 0,
      footprint = 0;
    for (let i = 1; i <= seconds; i++) {
      await Bun.sleep(Math.max(0, first.at + i * 1000 - performance.now()));
      last = sample(pid);
      assert(last.at - first.at - i * 1000 < 500, "Missed resource reading");
      rss += last.rss;
      footprint += last.footprint;
    }
    const ms = last.at - first.at;
    const data = readFileSync(path, "utf8").slice(warm.length);
    return {
      ms,
      cpuPercent: (Number(last.ticks - first.ticks) * scale[0]) / scale[1] / (ms * 1e4),
      rssBytes: Math.round(rss / seconds),
      footprintBytes: Math.round(footprint / seconds),
      ...operations(data, seconds / 3),
    };
  });
