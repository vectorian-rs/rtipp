import { $ } from "bun";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";

function scores(json: string, lint: string) {
  const values: { name?: string; score: number }[] = [];
  for (const line of json.trim().split("\n")) {
    const message = JSON.parse(line).message;
    if (message?.code?.code !== `clippy::${lint}`) continue;
    const score = message.message.match(/\((\d+)\/1\)/);
    assert(score, `Unexpected Clippy diagnostic: ${message.message}`);
    const span = message.spans.find((s: { is_primary: boolean }) => s.is_primary);
    const name = span.text[0].text.match(/\bfn (\w+)/)?.[1];
    values.push({ name, score: Number(score[1]) });
  }
  assert(values.length, `Missing Clippy diagnostics for ${lint}`);
  return values;
}

function change(before: number, after: number, tests = false) {
  const delta = after - before;
  if (!delta) return "Unchanged";
  if (tests || !before) return `${delta > 0 ? "+" : "−"}${Math.abs(delta)}`;
  const percent = Math.abs(delta * 100 / before);
  return `${delta < 0 ? "🟢 −" : "+"}${Number(percent.toFixed(percent < 10 ? 1 : 0))}%`;
}

async function measure(dir: string, revision: string) {
  const cwd = `${dir}/${revision}`;
  await $`mkdir -p ${cwd}`;
  await $`git archive --output=${dir}/source.tar ${revision}`;
  await $`tar -xf ${dir}/source.tar -C ${cwd}`;
  const env = {
    ...process.env,
    CARGO_TARGET_DIR: `${dir}/build`,
    CLIPPY_CONF_DIR: dir,
    MACOSX_DEPLOYMENT_TARGET: "15.0",
  };
  // Reuse dependencies, but never reuse the other revision's binary or diagnostics.
  await $`cargo clean --locked -p rtipp --quiet`.cwd(cwd).env(env);
  const lints = ["-W", "clippy::cognitive_complexity", "-W", "clippy::too_many_lines"];
  const json = await $`cargo clippy --locked --quiet --bin rtipp --no-deps --message-format=json -- ${lints}`
    .cwd(cwd).env(env).text();
  const result = await $`cargo test --locked --quiet`.cwd(cwd).env(env).quiet().nothrow();
  const tests = result.text();
  if (result.exitCode) {
    console.error(tests, result.stderr.toString());
    // A broken baseline must not prevent a fix. Never accept a failing head or build.
    assert(revision !== end && tests.includes("test result: FAILED."), `Tests failed on ${revision}`);
  }
  const passed = [...tests.matchAll(/test result: ok\. (\d+) passed/g)];
  assert(result.exitCode || passed.length, "Missing test results");
  const lines = [];
  for (const path of new Bun.Glob("src/**/*.rs").scanSync({ cwd, absolute: true })) {
    const source = await Bun.file(path).text();
    lines.push(source.split("\n").length - Number(source.endsWith("\n")));
  }
  assert(lines.length, "No Rust sources");
  return {
    complexity: scores(json, "cognitive_complexity"),
    lengths: scores(json, "too_many_lines"),
    largest: Math.max(...lines),
    total: lines.reduce((sum, n) => sum + n, 0),
    tests: result.exitCode ? null : passed.reduce((sum, match) => sum + Number(match[1]), 0),
  };
}

type Metrics = Awaited<ReturnType<typeof measure>>;
function report(before: Metrics, after: Metrics) {
  console.log("| Metric | Before | After | Change |\n|---|---:|---:|---:|");
  function row(label: string, a: number, b: number, tests = false) {
    console.log(`| ${label} | ${a.toLocaleString("en-US")} | ${b.toLocaleString("en-US")} | ${change(a, b, tests)} |`);
  }
  for (const key of ["complexity", "lengths"] as const) {
    const label = key === "complexity" ? "cognitive complexity" : "Clippy lines";
    // Never pair closures or ambiguous names across revisions.
    const left = Object.groupBy(before[key], item => item.name ?? "");
    const right = Object.groupBy(after[key], item => item.name ?? "");
    for (const [name, matches] of Object.entries(left)) {
      if (!name || matches?.length !== 1 || right[name]?.length !== 1) continue;
      const a = matches[0].score;
      const b = right[name]![0].score;
      if (a !== b) row(`\`${name}()\` ${label}`, a, b);
    }
  }
  const count = (values: { score: number }[], min: number) => values.filter(item => item.score >= min).length;
  row("Functions with complexity ≥ 10", count(before.complexity, 10), count(after.complexity, 10));
  row("Functions with ≥ 80 lines", count(before.lengths, 80), count(after.lengths, 80));
  row("Largest source file", before.largest, after.largest);
  const maximum = (metrics: Metrics) => Math.max(...metrics.complexity.map(item => item.score));
  row("Maximum cognitive complexity", maximum(before), maximum(after));
  row("Total Rust source lines", before.total, after.total);
  assert(after.tests !== null);
  if (before.tests === null) console.log(`| Passing tests | **Base tests failed** | ${after.tests} | Not comparable |`);
  else row("Passing tests", before.tests, after.tests, true);
}

const base = Bun.argv[2] ?? "origin/main";
if (base === "--self-check") {
  assert.equal(change(12, 4), "🟢 −67%");
  assert.equal(change(1891, 1939), "+2.5%");
  assert.equal(change(16, 17, true), "+1");
  const message = {
    code: { code: "clippy::cognitive_complexity" },
    message: "the function has a cognitive complexity of (12/1)",
    spans: [{ is_primary: true, text: [{ text: "pub fn window() {" }] }],
  };
  assert.deepEqual(scores(JSON.stringify({ message }), "cognitive_complexity"), [{ name: "window", score: 12 }]);
  assert.throws(() => scores("{}", "too_many_lines"));
  process.exit(0);
}
const start = (await $`git merge-base ${base} HEAD`.text()).trim();
const end = (await $`git rev-parse HEAD`.text()).trim();
const dir = mkdtempSync(`${tmpdir()}/rtipp-`);
try {
  await Bun.write(`${dir}/clippy.toml`, "cognitive-complexity-threshold = 1\ntoo-many-lines-threshold = 1\n");
  const before = await measure(dir, start);
  const after = start === end ? before : await measure(dir, end);
  console.log(`### Measured results\n\n\`${start}\` → \`${end}\` · ${(await $`cargo clippy -V`.text()).trim()}\n`);
  report(before, after);
  console.log("\nAdvisory only. Changed function rows require unique names and diagnostics on both sides. Counts include closures. Physical lines include tests; Clippy measures production code.");
} finally {
  rmSync(dir, { recursive: true, force: true });
}
