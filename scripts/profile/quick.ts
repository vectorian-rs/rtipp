import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { buildRefresh, refresh } from "../agent/refresh";
import { power, read, spread } from "../usage";
import { dashboard } from "./quick-view";

const files = ["0-base.csv", "1-head.csv", "2-head.csv", "3-base.csv"];

export function compare(runs: string[]) {
  assert.equal(runs.length, 4);
  const tables = runs.map(csv => csv.trim().split("\n").map(line => line.split(",")));
  const [header, ...cases] = tables[0];
  assert(cases.length && tables.every(t => t.length === cases.length + 1 && t[0].join() === header.join()));
  return cases.map(([name], i) => {
    const values = (key: string) => tables.map(t => {
      const row = t[i + 1], value = row[header.indexOf(key)];
      assert(row.length === header.length && row[0] === name && value?.trim() && Number.isFinite(+value) && +value >= 0, `Missing ${name} ${key}`);
      return +value;
    });
    const pair = (v: number[]) => [spread([v[0], v[3]]), spread([v[1], v[2]])];
    const cpu = values("cpu");
    const [a, b] = pair(cpu);
    const first = values("first"), end = values("end");
    const matched = new Set(first).size === 1 && new Set(end).size === 1 && end[0] > first[0];
    const signal = !matched ? "Check viewport" : a.max < b.min ? "Higher CPU" : b.max < a.min ? "Lower CPU" : "Overlap";
    const delta = (key: string) => {
      const [base, head] = pair(values(key));
      return matched ? head.median - base.median : null;
    };
    return { case: name, cpu, signal, "base µs": `${a.min}–${a.max}`, "head µs": `${b.min}–${b.max}`,
      "Δ µs": matched ? +(b.median - a.median).toFixed(1) : null, "Δ alloc": delta("alloc"), "Δ bytes": delta("bytes"), "Δ rows built": delta("row") };
  });
}

if (import.meta.main && Bun.argv.length > 2) {
  const { quickRun } = await import("./quick-run");
  await quickRun(Bun.argv.slice(2));
} else if (import.meta.main) {
  const start = performance.now();
  const baseline = "74688959d1a2b9ad6f6368fa2590512a2c6514d4";
  const archive = Bun.spawnSync(["git", "archive", baseline, "src", "Cargo.toml", "Cargo.lock"]);
  assert(archive.success, "Fetch v0.1.0 first");
  mkdirSync("target/quick", { recursive: true });
  const dir = mkdtempSync("target/quick/run-");
  console.log(dir);
  const source = `${dir}/source`;
  let base: string;
  try {
    await new Bun.Archive(archive.stdout).extract(source);
    base = buildRefresh(source, "refresh-base");
  } finally {
    rmSync(source, { recursive: true, force: true });
  }
  const head = buildRefresh(".", "refresh-head");
  const order = [base, head, head, base];
  const settings = power();
  const runs: string[] = [];
  for (const [i, bin] of order.entries()) {
    const csv = await refresh(bin, 700, "current");
    await Bun.write(`${dir}/${files[i]}`, csv);
    runs.push(csv);
  }
  assert.deepEqual(power(), settings, "Power settings changed");
  const results = compare(runs);
  const seconds = +((performance.now() - start) / 1000).toFixed(2);
  const report = { baseline, head: read("git", "rev-parse", "HEAD")!, dirty: !!read("git", "status", "--porcelain"),
    settings, seconds, rows: 700, order: "ABBA", files, results };
  await Bun.write(`${dir}/comparison.json`, JSON.stringify(report, null, 2));
  const html = dashboard(report);
  await Bun.write(`${dir}/performance.html`, html);
  await Bun.write("target/quick/index.html", html.replace("<head>", `<head><base href="${dir.split("/").pop()}/">`));
  console.table(results.map(({ cpu, ...row }) => row));
  console.log(`Dashboard: ${dir}/performance.html · open target/quick/index.html for the latest completed run`);
  console.log(`${seconds}s · v0.1.0 → working tree · headless diagnostic, not release timing. Ranges: two launch medians per side.`);
}
