import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { prepareInteraction } from "../agent/interaction";
import { sample, power, read, spread } from "../usage";
import { native, type Sample } from "./native";
import { chart } from "./hover-chart";
import { svg } from "./stacks";
import { attribution } from "./snapshot";

const variants = ["direct", "retained"];
const text = (path: string) => readFileSync(path, "utf8");
function build(dir: string) {
  const { name, instrument } = prepareInteraction(dir);
  instrument("view/table", [
    [
      "else { item.hover(Color::srgb(p.hover)) }",
      "else if crate::interaction::INSTANT.load(std::sync::atomic::Ordering::Relaxed) { item.hover(Color::srgb(p.hover)).hover_motion(rune::Anim::INSTANT,rune::Anim::INSTANT) } $&",
    ],
  ]);
  const interaction = `${dir}/src/interaction.rs`;
  const parts = text(interaction).split("pub fn run() {");
  assert.equal(parts.length, 2);
  writeFileSync(
    interaction,
    parts[0] +
      text("scripts/profile/hover.rs") +
      "\nmod counter {\n" +
      text("scripts/profile/operations.rs") +
      "\npub fn counts()->[u64;4]{COUNTS.get()}\n}\n",
  );
  const manifest = `${dir}/Cargo.toml`,
    cargo = text(manifest);
  const pin = cargo.match(/\[dependencies.rune\]\n(git = .*\nrev = .*\ndefault-features = false)/);
  assert(pin && cargo.includes("strip = true"));
  writeFileSync(
    manifest,
    cargo.replace(', "retained-paint"', "").replace("strip = true", "strip = false") + `\n[dependencies.rune-present]\n${pin[1]}\n`,
  );
  const target = "aarch64-apple-darwin";
  // Expose Rune's own stage hook; no new package in the resolved graph.
  assert(read("cargo", "tree", "--offline", "--manifest-path", manifest, "--target", target));
  for (const mode of variants) {
    const args = [
      "--locked",
      "--offline",
      "--manifest-path",
      manifest,
      "--target",
      target,
      ...(mode === "direct" ? [] : ["--features", "rune/retained-paint"]),
    ];
    const features = read("cargo", "tree", ...args, "-e", "features", "-f", "{p} [{f}]");
    assert(features);
    const paint = features.split("\n").find((l) => l.includes("rune-runtime-paint v"));
    assert(paint && paint.includes("retained-paint") === (mode === "retained"));
    console.log(paint);
    assert(
      Bun.spawnSync(["cargo", "build", ...args, "--target-dir", "target", "--bin", name, "--release"], {
        stderr: "inherit",
      }).success,
    );
    copyFileSync(`target/${target}/release/${name}`, `${dir}/${mode}`);
  }
  return name.replaceAll("-", "_") + "::";
}

type Run = {
  case: string;
  steps: number[][];
  stages: number[];
  ns: number[];
  alloc: number[];
  hits: number;
  misses: number;
  built: number;
  rows: number;
  offset: number;
};
export function stats(runs: Run[]) {
  const metric = (f: (r: Run) => number) => spread(runs.map(f));
  const sum = (r: Run, i: number) => r.steps.reduce((s, t) => s + t[i], 0) / 1e6;
  for (const r of runs) {
    assert.equal(r.steps.length, 120);
    assert.deepEqual(r.stages, runs[0].stages);
    assert(r.steps.every(([input, frame, paint]) => input >= 0 && frame >= paint && paint >= 0));
    assert.equal(
      r.ns[0],
      r.steps.reduce((s, t) => s + t[2], 0),
    );
    if (r.case === "between") assert.equal(r.stages[0], 119);
    assert.equal(r.offset, runs[0].offset);
    assert.equal(r.rows, runs[0].rows);
  }
  return {
    input: metric((r) => sum(r, 0)),
    frame: metric((r) => sum(r, 1)),
    paint: metric((r) => sum(r, 2)),
    p95: metric((r) => r.steps.map((t) => t[1]).sort((a, b) => a - b)[113] / 1e6),
    stages: runs[0].stages.map((_, i) => metric((r) => r.stages[i])),
    alloc: runs[0].alloc.map((_, i) => metric((r) => r.alloc[i])),
    hits: metric((r) => r.hits),
    misses: metric((r) => r.misses),
    built: metric((r) => r.built),
  };
}
export async function collectHover(dir: string, symbol: string) {
  const context = {
    revision: read("git", "rev-parse", "HEAD"),
    chip: read("sysctl", "-n", "machdep.cpu.brand_string"),
    os: read("sw_vers", "-productVersion"),
    power: power(),
    symbol,
  };
  const runs: Record<string, Run[][]> = { direct: [], retained: [] };
  for (let pair = 0; pair < 6; pair++)
    for (const mode of pair % 2 ? variants.toReversed() : variants) {
      assert.deepEqual(power(), context.power);
      const result = Bun.spawnSync([`${dir}/${mode}`, "work"], { stderr: "inherit" });
      assert(result.success);
      const rows = result.stdout
        .toString()
        .trim()
        .split("\n")
        .map((l) => JSON.parse(l));
      assert.deepEqual(
        rows.map((r) => r.case),
        ["between", "within", "no-hover", "hold", "instant", "hold-instant", "slow"],
      );
      runs[mode].push(rows);
    }
  await Bun.write(`${dir}/runs.json`, JSON.stringify({ context, runs }));
  const summary = Object.fromEntries(
    runs.direct[0].map(({ case: key }, i) => {
      const [a, b] = variants.map((mode) => stats(runs[mode].map((row) => row[i])));
      assert.equal(runs.direct[0][i].offset, runs.retained[0][i].offset);
      assert.equal(runs.direct[0][i].rows, runs.retained[0][i].rows);
      console.log(key, a.frame.median, b.frame.median, a.paint.median, b.paint.median, b.hits.median);
      return [key, { direct: a, retained: b }];
    }),
  );
  await Bun.write(`${dir}/summary.json`, JSON.stringify(summary, null, 2));
  return { summary, context, repeats: runs.direct.length };
}
export async function traceHover(dir: string, mode: string, symbol: string) {
  const out = `${dir}/${mode}-trace`;
  mkdirSync(out);
  const child = Bun.spawn([`${dir}/${mode}`, "work", "trace"], { stderr: "inherit" });
  let trace;
  try {
    const memory = [];
    for (let i = 0; i < 3; i++) {
      await Bun.sleep(1000);
      const { rss, footprint } = sample(child.pid);
      memory.push({ rss, footprint });
    }
    await Bun.write(`${out}/memory.json`, JSON.stringify(memory));
    trace = await native(out, child.pid, 5, symbol);
  } finally {
    child.kill();
    await child.exited;
  }
  const p = attribution(trace);
  await Bun.write(`${out}/cpu.json`, JSON.stringify(trace));
  await Bun.write(`${out}/profile.json`, JSON.stringify(p));
  await Bun.write(
    `${out}/flame.svg`,
    svg(p.paths, p.samples, `${mode} · ${p.samples} running CPU samples · continuous crossings, not fixed work`),
  );
  await Bun.write(`${out}/stacks.folded`, p.paths.map(([path, n]) => `${path} ${n}\n`).join(""));
  const hover = JSON.parse(text(`${dir}/summary.json`)).between;
  const html = text("scripts/profile/timeline.html").replace("TRACE_JSON", () =>
    JSON.stringify({ ...trace, mode, hover }).replaceAll("<", "\\u003c"),
  );
  await Bun.write(`${out}/timeline.html`, html);
  return trace.cpu;
}
if (import.meta.main) {
  mkdirSync("target", { recursive: true });
  const dir = mkdtempSync("target/hover-");
  console.log(dir);
  const symbol = build(dir);
  const { summary, context, repeats } = await collectHover(dir, symbol);
  const cpu: Record<string, Sample[]> = {};
  for (const mode of variants) cpu[mode] = await traceHover(dir, mode, symbol);
  assert(context.chip);
  await Bun.write(`${dir}/hover.svg`, chart(cpu, summary.between, context.chip, repeats));
}
