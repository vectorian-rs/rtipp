import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { buildRefresh, refresh } from "../agent/refresh";
import { power, read, spread } from "../usage";

export function compare(runs: string[]) {
  assert.equal(runs.length, 4);
  const tables = runs.map(csv => csv.trim().split("\n").map(line => line.split(",")));
  const [header, ...cases] = tables[0];
  assert(cases.length && tables.every(t => t.length === cases.length + 1 && t[0].join() === header.join()));
  return cases.map(([name], i) => {
    const pair = (key: string) => {
      const column = header.indexOf(key);
      const values = tables.map(t => {
        const row = t[i + 1];
        assert(row[0] === name && row[column]?.trim() && Number.isFinite(+row[column]), `Missing ${name} ${key}`);
        return +row[column];
      });
      return [spread([values[0], values[3]]), spread([values[1], values[2]])];
    };
    const [a, b] = pair("cpu");
    const delta = (key: string) => {
      const [base, head] = pair(key);
      return head.median - base.median;
    };
    return { case: name, "base µs": `${a.min}–${a.max}`, "head µs": `${b.min}–${b.max}`,
      "Δ µs": +(b.median - a.median).toFixed(1), "Δ alloc": delta("alloc"), "Δ bytes": delta("bytes"), "Δ rows built": delta("row") };
  });
}

if (import.meta.main) {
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
    await Bun.write(`${dir}/${i}-${bin === base ? "base" : "head"}.csv`, csv);
    runs.push(csv);
  }
  assert.deepEqual(power(), settings, "Power settings changed");
  const results = compare(runs);
  const seconds = +((performance.now() - start) / 1000).toFixed(2);
  await Bun.write(`${dir}/comparison.json`, JSON.stringify({ baseline, head: read("git", "rev-parse", "HEAD"),
    dirty: !!read("git", "status", "--porcelain"), settings, seconds, rows: 700, order: "ABBA", results }, null, 2));
  console.table(results);
  console.log(`${seconds}s · v0.1.0 → working tree · headless diagnostic, not release timing. Ranges: two launch medians per side.`);
}
