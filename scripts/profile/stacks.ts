import assert from "node:assert/strict";

type Stack = { frames: string[]; count: number };

// Apple's sample reports inclusive counts; only emit the part not accounted for by children.
export function stacks(raw: string): Stack[] {
  const body = raw.split("Call graph:")[1]?.split("Total number in stack")[0];
  assert(body && raw.includes("Binary Images:"), "Incomplete sample");
  const frames: string[] = [], remaining: number[] = [], leaves: Stack[] = [];
  function unwind(depth: number) {
    while (frames.length > depth) {
      const count = remaining.pop()!;
      if (count) leaves.push({ frames: frames.slice(), count });
      frames.pop();
    }
  }
  for (const line of body.trimEnd().split("\n")) {
    if (!line.trim()) continue;
    const match = line.match(/^([^\d]*)(\d+) (.+)$/);
    assert(match, "Unknown sample row");
    const depth = (match[1].length - 4) / 2, count = Number(match[2]);
    assert(Number.isInteger(depth) && depth >= 0 && depth <= frames.length, "Invalid sample depth");
    unwind(depth);
    if (depth) assert((remaining[depth - 1] -= count) >= 0, "Inconsistent stack weights");
    const symbol = match[3].split(/\s+\(in |\s+\[0x/)[0];
    frames.push(depth ? symbol : /com.apple.main-thread/.test(symbol) ? "main" : "background");
    remaining.push(count);
  }
  unwind(0);
  assert(leaves.length);
  return leaves;
}

// For one selected symbol, each neighbor contributes at most once per sample per direction.
export function edges(samples: { frames: string[] }[], symbol: string) {
  const incoming = new Map<string, number>(), outgoing = new Map<string, number>();
  for (const { frames } of samples) {
    if (!frames.includes(symbol)) continue;
    const parents = new Set<string>(), children = new Set<string>();
    frames.forEach((name, i) => {
      if (name !== symbol) return;
      if (i) parents.add(frames[i - 1]);
      if (i + 1 < frames.length) children.add(frames[i + 1]);
    });
    for (const name of parents) incoming.set(name, (incoming.get(name) ?? 0) + 1);
    for (const name of children) outgoing.set(name, (outgoing.get(name) ?? 0) + 1);
  }
  return { incoming: rank(incoming), outgoing: rank(outgoing) };
}

const wait = /^_*(mach_msg2?_trap|workq_kernreturn|psynch_cvwait|semaphore_(timed)?wait_trap|ulock_wait2?|semwait_signal|kevent(_id|64)?|select|poll)$/;
const rank = (counts: Map<string, number>) => [...counts].sort((a,b) => b[1] - a[1]);

export function summarize(leaves: Stack[]) {
  const waits = new Map<string, number>(), self = new Map<string, number>(), paths = new Map<string, number>();
  const callers = new Map<string, number>();
  let total = 0, shown = 0;
  for (const { frames, count } of leaves) {
    const leaf = frames.at(-1)!;
    total += count;
    if (wait.test(leaf)) {
      waits.set(leaf, (waits.get(leaf) ?? 0) + count);
      continue;
    }
    shown += count;
    // Attribute each observation once; a generic worker frame isn't a sampler call site.
    const caller = frames.findLast(f => /^<?rtipp(?:_sampler_\w+)?::sample::/.test(f));
    if (caller) {
      const key = caller.replaceAll(/rtipp_sampler_\w+::/g, "rtipp::");
      callers.set(key, (callers.get(key) ?? 0) + count);
    }
    self.set(leaf, (self.get(leaf) ?? 0) + count);
    const path = frames.map(f => f.replaceAll(";", ",")).join(";");
    paths.set(path, (paths.get(path) ?? 0) + count);
  }
  return { total, shown, nearestSamplerFrames: rank(callers), excludedWaitLeaves: rank(waits), hottestLeaves: rank(self).slice(0,20), paths: rank(paths) };
}

export function svg(paths: [string,number][], shown: number, title = `${shown} wall stack samples excluding common waits (NOT CPU or GPU time) · green: rtipp · blue: Rune · hover for counts`, changes?: Map<string,number>) {
  const width = 1600, row = 19;
  const nodes: string[] = [];
  let height = 0;
  function draw(rows: Stack[], depth: number, x: number, prefix = "") {
    const groups = new Map<string, Stack[]>();
    for (const item of rows) {
      const name = item.frames[depth];
      if (!name) continue;
      if (!groups.has(name)) groups.set(name, []);
      groups.get(name)!.push(item);
    }
    for (const [name, group] of groups) {
      const n = group.reduce((a,b) => a + b.count, 0), w = width * n / shown;
      const y = -(depth + 1) * row;
      height = Math.max(height, -y);
      const label = Bun.escapeHTML(name);
      const path = prefix + name;
      const delta = changes?.get(path) ?? 0;
      const color = changes ? (delta > 0 ? "#ff9586" : delta < 0 ? "#70d6b3" : "#ddd") : name.includes("rtipp") ? "#70d6b3" : name.includes("rune_") ? "#8ec5fa" : "#ffbd77";
      const detail = changes ? `Δ ${delta} samples` : `${n} (${(100*n/shown).toFixed(2)}%)`;
      nodes.push(`<svg x="${x}" y="${y}" width="${w}" height="18"><title>${label} · ${detail}</title><rect width="100%" height="18" fill="${color}" stroke="white"/>${w > 10 ? `<text x="3" y="13">${label}</text>` : ""}</svg>`);
      draw(group, depth+1, x, path + ";");
      x += w;
    }
  }
  draw(paths.map(([path,count]) => ({frames:path.split(";"),count})),0,0);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height+38}" viewBox="0 ${-height-38} ${width} ${height+38}" font-family="monospace" font-size="12"><rect y="${-height-38}" width="100%" height="100%" fill="white"/><text x="8" y="${-height-15}">rtipp · ${Bun.escapeHTML(title)}</text>${nodes.join("")}</svg>`;
}

export async function report(dir: string, raw: string, metadata: object) {
  const leaves = stacks(raw);
  const names = [...new Set(leaves.flatMap(s => s.frames).filter(f => f.startsWith("_R")))];
  assert(names.length, "Missing Rust symbols");
  const demangle = Bun.spawnSync(["xcrun", "llvm-cxxfilt", "-n"], {stdin: Buffer.from(names.join("\n") + "\n")});
  assert(demangle.success);
  const decoded = demangle.stdout.toString().trimEnd().split("\n");
  assert.equal(decoded.length, names.length);
  const symbols = new Map(names.map((s,i) => [s,decoded[i]]));
  for (const stack of leaves) stack.frames = stack.frames.map(f => symbols.get(f) ?? f);
  const { paths, ...stats } = summarize(leaves);
  assert(stats.shown, "No stacks left after wait filtering");
  await Bun.write(`${dir}/flame.svg`, svg(paths, stats.shown));
  await Bun.write(`${dir}/stacks.folded`, paths.map(([path,count]) => `${path} ${count}\n`).join(""));
  const result = { ...metadata, unit: "wall stack observations, not CPU/GPU time", ...stats, topStacks: paths.slice(0,10) };
  await Bun.write(`${dir}/summary.json`, JSON.stringify(result, null, 2));
  console.log(dir, stats.shown, "non-wait samples", stats.hottestLeaves.slice(0,5));
}
