import assert from "node:assert/strict";
import { readFileSync, rmSync } from "node:fs";
import { read } from "../usage";

export type Sample = { at: number; thread: string; frames: string[] };
export type Interval = { at: number; ns: number; stage: string; buffer: string; toGpuNs?: number | null };

// One process, one Instruments clock. Multiple GPU stages can share a submission.
export function correlate(metal: Interval[]): Interval[] {
  const first = new Map<string, number>(), hosts = new Set<string>(), reused = new Set<string>();
  for (const { buffer, stage, at } of metal) {
    if (stage !== "Host") first.set(buffer, Math.min(first.get(buffer) ?? Infinity, at));
    else if (hosts.has(buffer)) reused.add(buffer);
    else hosts.add(buffer);
  }
  return metal.map((m) => {
    if (m.stage !== "Host") return m;
    const start = first.get(m.buffer), commit = m.at + m.ns;
    if (!m.buffer || reused.has(m.buffer) || start === undefined || start < commit) return { ...m, toGpuNs: null };
    return { ...m, toGpuNs: start - commit };
  });
}

export type StateSpan = { at: number; ns: number; state: string };
export type Trace = { cpu: Sample[]; metal: Interval[]; mainStates?: StateSpan[] };
const schemas = ["metal-application-command-buffer-submissions", "time-profile", "metal-gpu-intervals"];

// Xcode 26 interleaves definitions and references, including references across tables.
export function parse(xml: string, pid: number, tables: string[], cpuOnly: boolean | "system" = false): Trace {
  const nodes = xml.split("<node xpath=").slice(1);
  assert.equal(nodes.length, cpuOnly === "system" ? 2 : cpuOnly ? 1 : 3);
  const values = new Map<string, string>(),
    frames = new Map<string, string>(),
    stacks = new Map<string, string[]>();
  for (const [, key, value] of xml.matchAll(
    /<(?:start-time|sample-time|duration|weight|gpu-channel-name|thread-state|gpu-state|metal-command-buffer-id) id="(\d+)"[^>]*>([^<]+)</g,
  ))
    values.set(key, value);
  const process = [...xml.matchAll(/<process id="(\d+)"[^>]*><pid [^>]+>(\d+)</g)].find(
    (m) => Number(m[2]) === pid,
  )?.[1];
  assert(process, "Target not found in trace");
  const main = [...xml.matchAll(/<thread id="(\d+)" fmt="Main Thread [^"]*pid: (\d+)\)/g)].find(
    (m) => Number(m[2]) === pid,
  )?.[1];
  const id = (row: string, tag: string) => row.match(new RegExp(`<${tag} (?:id|ref)="(\\d+)"`))?.[1] ?? "";
  function value(row: string, tag: string) {
    const v = values.get(id(row, tag));
    assert(v, `Missing ${tag}`);
    return v;
  }
  function rows(schema: string) {
    const node = nodes.find((n) => tables[Number(n.match(/table\[(\d+)\]/)?.[1]) - 1] === schema);
    assert(node, `Missing ${schema}`);
    return node
      .split("<row>")
      .slice(1)
      .filter((r) => id(r, "process") === process);
  }
  for (const [, key, name] of xml.matchAll(/<frame id="(\d+)" name="([^"]*)"/g)) frames.set(key, name);
  const rust = [...frames].filter(([, name]) => name.startsWith("_R"));
  if (rust.length) {
    const result = Bun.spawnSync(["xcrun", "llvm-cxxfilt", "-n"], {
      stdin: Buffer.from(rust.map((r) => r[1]).join("\n") + "\n"),
    });
    const decoded = result.stdout.toString().trimEnd().split("\n");
    assert(result.success && decoded.length === rust.length);
    rust.forEach(([key], i) => frames.set(key, decoded[i]));
  }
  for (const [, key, body] of xml.matchAll(/<backtrace id="(\d+)">([\s\S]*?)<\/backtrace>/g)) {
    stacks.set(
      key,
      [...body.matchAll(/<frame (?:ref|id)="(\d+)"/g)].map((m) => frames.get(m[1]) ?? "[unknown]").reverse(),
    );
  }
  const cpu = rows(schemas[1]).map((r) => {
    assert(value(r, "thread-state") === "Running" && value(r, "weight") === "1000000", "Expected 1 ms running samples");
    const thread = id(r, "thread");
    return {
      at: Number(value(r, "sample-time")),
      thread: thread === main ? "Main" : `Thread ${thread}`,
      frames: stacks.get(id(r, "backtrace")) ?? ["[missing stack]"],
    };
  });
  assert(cpu.length && cpu.every((r) => Number.isSafeInteger(r.at)), "Incomplete native trace");
  if (cpuOnly === "system") {
    assert(main, "Missing target main thread");
    const mainStates = rows("thread-state").filter((r) => id(r, "thread") === main).map((r) => ({
      at: Number(value(r, "start-time")), ns: Number(value(r, "duration")), state: value(r, "thread-state"),
    }));
    assert(mainStates.length, "No target scheduler events");
    return { cpu, metal: [], mainStates };
  }
  if (cpuOnly) return { cpu, metal: [] };
  const interval = (r: string, stage: string) => ({
    at: Number(value(r, "start-time")),
    ns: Number(value(r, "duration")),
    stage,
    buffer: value(r, "metal-command-buffer-id"),
  });
  const host = rows(schemas[0]).map((r) => interval(r, "Host"));
  const buffers = new Set(host.map((h) => h.buffer));
  const gpu = rows(schemas[2])
    .filter((r) => value(r, "gpu-state") === "Active")
    .map((r) => interval(r, value(r, "gpu-channel-name")))
    .filter((r) => buffers.has(r.buffer));
  const metal = correlate([...host, ...gpu]);
  assert(metal.every((r) => Number.isSafeInteger(r.at) && Number.isSafeInteger(r.ns) && r.ns > 0), "Invalid Metal interval");
  assert(
    metal.some((m) => m.toGpuNs != null),
    `No unambiguous Metal match (${host.length} target submissions, ${gpu.length} active intervals with matching IDs)`,
  );
  return { cpu, metal };
}

export async function native(dir: string, pid: number, seconds: number, cpuProbe?: string, symbol = "rtipp_performance::", system = false) {
  assert(!system || cpuProbe, "System Trace requires a CPU probe symbol");
  const file = `${dir}/native.trace`,
    xml = `${dir}/lanes.xml`;
  const proc = Bun.spawn(
    [
      "xcrun",
      "xctrace",
      "record",
      "--template",
      ...(cpuProbe ? [] : ["Metal System Trace", "--instrument"]),
      system ? "System Trace" : "Time Profiler",
      "--attach",
      String(pid),
      "--time-limit",
      `${seconds}s`,
      "--no-prompt",
      "--output",
      file,
    ],
    { stdout: "inherit", stderr: "inherit" },
  );
  assert.equal(await proc.exited, 0, "Instruments recording failed");
  const cmd = ["xcrun", "xctrace", "export", "--input", file];
  const toc = read(...cmd, "--toc");
  assert(toc);
  const tables = [...toc.matchAll(/<table [^>]*schema="([^"]+)"/g)].map((m) => m[1]);
  const selected = system ? [schemas[1], "thread-state"] : cpuProbe ? [schemas[1]] : schemas;
  assert(selected.every((s) => tables.includes(s)), "Missing Instruments table");
  const path = `/trace-toc/run[@number="1"]/data/table[${selected.map((s) => `@schema="${s}"`).join(" or ")}]`;
  try {
    assert(Bun.spawnSync([...cmd, "--xpath", path, "--output", xml], { stderr: "inherit" }).success);
    const trace = parse(readFileSync(xml, "utf8"), pid, tables, system ? "system" : !!cpuProbe);
    assert(
      trace.cpu.some((r) => r.frames.some((f) => f.includes(cpuProbe ?? symbol))),
      "Missing application symbols",
    );
    return trace;
  } finally {
    rmSync(xml, { force: true });
  }
}
