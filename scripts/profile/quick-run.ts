import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { buildRefresh, refresh } from "../agent/refresh";
import { power, read } from "../usage";
import { matrix, schedule, type Launch, type Sample } from "./quick-matrix";
import { matrixView } from "./quick-matrix-view";

const variants = ["map", "packed", "sized", "interned", "trie"];
const inputs = {
  empty: [0, 0],
  one: [1, 1],
  sparse: [7, 7],
  shared: [700, 35],
  distinct: [700, 700],
  large: [2000, 250],
};
const source = "scripts/profile/path-work.rs";
function compile(dir: string) {
  for (const mode of ["cpu", "count"]) {
    const args = mode === "count" ? ["--cfg", "count"] : [];
    assert(
      Bun.spawnSync(["rustc", "--edition", "2024", "-O", ...args, source, "-o", `${dir}/${mode}`], {
        stderr: "inherit",
      }).success,
    );
  }
}

function paths(dir: string, arm: string): Sample[] {
  const readRows = (mode: string) => {
    const csv = read(`${dir}/${mode}`, arm);
    assert(csv);
    return csv.split("\n").map((line) => line.split(","));
  };
  const times = readRows("cpu"),
    counts = readRows("count");
  assert.equal(times.length, Object.keys(inputs).length);
  assert.equal(counts.length, times.length);
  return times.map((row, i) => {
    const [name, work, cpu] = row;
    const values = counts[i];
    const [expected, [entries]] = Object.entries(inputs)[i];
    assert(name === expected && work === String(entries));
    assert(row.length === 3 && values.length === 8 && name === values[0] && work === values[1]);
    assert([...row, ...values].every((s) => s.trim()) && +cpu > 0);
    const [alloc, realloc, free, bytes, retained, peak] = values.slice(2).map(Number);
    assert(free === alloc && peak >= retained && bytes >= peak);
    return { name, work, cpu: +cpu, counters: { alloc, realloc, free, bytes, retained, peak } };
  });
}

async function buildRef(dir: string, sha: string, index: number) {
  const archive = Bun.spawnSync(["git", "archive", sha, "src", "Cargo.toml", "Cargo.lock"]);
  assert(archive.success);
  const root = `${dir}/source`;
  try {
    await new Bun.Archive(archive.stdout).extract(root);
    const bin = buildRefresh(root, "refresh-base");
    copyFileSync(bin, `${dir}/arm-${index}`);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

async function ui(bin: string): Promise<Sample[]> {
  const [header, ...rows] = (await refresh(bin, 700, "current")).split("\n").map((s) => s.split(","));
  return rows.map((row) => {
    const get = (k: string) => {
      const s = row[header.indexOf(k)];
      assert(s?.trim());
      return +s;
    };
    const first = get("first"),
      end = get("end");
    assert(end > first);
    return {
      name: row[0],
      work: `${first}…${end}`,
      cpu: get("cpu"),
      counters: { alloc: get("alloc"), bytes: get("bytes"), rows: get("row"), keys: get("keys") },
    };
  });
}

export async function quickRun([mode, ...names]: string[]) {
  assert(mode === "paths" || mode === "refs", "Expected paths [arms...] or refs BASE HEAD ...");
  const pathMode = mode === "paths";
  const arms = pathMode && !names.length ? variants : names;
  const order = schedule(arms);
  if (pathMode)
    assert(
      arms.every((a) => variants.includes(a)),
      "Expected map, packed, sized, interned or trie",
    );
  mkdirSync("target/quick", { recursive: true });
  const dir = mkdtempSync("target/quick/matrix-");
  console.log(dir);
  const refs: string[] = [];
  if (pathMode) compile(dir);
  else
    for (const [i, arm] of arms.entries()) {
      const sha = read("git", "rev-parse", "--verify", "--end-of-options", `${arm}^{commit}`);
      assert(sha && /^[0-9a-f]{40}$/.test(sha));
      refs.push(sha);
      await buildRef(dir, sha, i);
    }
  const settings = power();
  const launches: Launch[] = [];
  const started = new Date().toISOString();
  for (const arm of order) {
    assert.equal(
      Bun.spawnSync(["pgrep", "-x", "cargo|rustc|clang|ld"]).exitCode,
      1,
      "Concurrent build or guard unavailable",
    );
    const cases = pathMode ? paths(dir, arm) : await ui(`${dir}/arm-${arms.indexOf(arm)}`);
    launches.push({ arm, cases });
  }
  assert.deepEqual(power(), settings, "Power settings changed");
  const floor = pathMode ? 10 : 1;
  const comparisons = matrix(arms, launches, floor);
  const report = {
    schema: "rtipp.quick.matrix.v1",
    started,
    mode,
    settings,
    refs,
    arms,
    control: arms[0],
    launchesPerArm: 2 * arms.length,
    workload: pathMode
      ? {
          verifiedAndDistinct: inputs,
          scope: "post-verification build, read all full paths once, drop; no kernel, sorting or UI",
          cpu: "rustc -O; thread ns per cycle averaged over floor(24000 / max(1, entries)) after one checked warmup",
          counters:
            "separate instrumented cycle: alloc/realloc/free calls; bytes = cumulative requests; retained = live requested bytes after build; peak = max live requested bytes; not RSS",
        }
      : {
          rows: 700,
          work: "viewport first…end",
          cpu: "thread µs, median of five laps",
          counters: "alloc includes realloc; requested bytes, row builds and key scans",
        },
    head: read("git", "rev-parse", "HEAD"),
    dirty: !!read("git", "status", "--porcelain"),
    rust: read("rustc", "-V"),
    os: read("sw_vers", "-productVersion"),
    chip: read("sysctl", "-n", "machdep.cpu.brand_string"),
    probe: read("git", "hash-object", pathMode ? source : "scripts/agent/refresh.rs"),
    unit: pathMode ? "ns" : "µs",
    floor,
    policy:
      "Disjoint CPU ranges and |median delta| >= max(5% baseline, floor). Slower rejects; otherwise counter increases need review, faster needs replication. No automatic acceptance.",
    comparisons,
    launches,
  };
  await Bun.write(`${dir}/comparison.json`, JSON.stringify(report, null, 2));
  const html = matrixView(report);
  await Bun.write(`${dir}/performance.html`, html);
  await Bun.write(
    "target/quick/index.html",
    html.replace("<head>", `<head><base href="${dir.split("/").pop()}/">`),
  );
  console.table(comparisons.map(({ rows, ...summary }) => summary));
  console.log(`${dir}/performance.html · ${dir}/comparison.json`);
}
