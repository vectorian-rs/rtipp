import assert from "node:assert/strict";
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { diagnostic } from "../scroll/build";
import { power, read, spread } from "../usage";
import { metadata, record } from "./record";

const variants = ["string", "inline", "bytes", "reuse", "packed"] as const;
const cases = ["stable", "churn", "search", "sort"];
if (Bun.argv.includes("--live")) cases.push("live");
const source = (file: string) => readFileSync(file, "utf8");
mkdirSync("target", { recursive: true });
const root = mkdtempSync("target/names-");
console.log(root);
const bin = (mode: string, counters = false) => `${root}/${mode}${counters ? "-count" : ""}/probe`;

function prepare(mode: typeof variants[number], counters = false) {
  const dir = `${root}/${mode}${counters ? "-count" : ""}`;
  const { name, instrument } = diagnostic(dir);
  instrument("sample", [
    ["pub struct Sampler {", "pub struct Sampler { pool: String,"],
    ["candidates: Candidates::new(),", "pool: String::new(), candidates: Candidates::new(),"],
    ["pub struct Capture {", "pub struct Capture { pool: String,"],
    ["let mut capture = Capture {", "let mut capture = Capture { pool: String::new(),"],
    ["Ok((capture, paths))", "capture.pool = std::mem::take(&mut self.pool); Ok((capture, paths))"],
    ["interval.unwrap_or_default().as_secs_f64(),", "interval.unwrap_or_default().as_secs_f64(), None,"],
    ["seconds: f64,\n    ) -> Vec<Row>", "seconds: f64, fixture: Option<&[Task]>,\n    ) -> Vec<Row>"],
    ["let disk = disk_bytes(pid);", "let disk = if fixture.is_some() {Some((1,2))} else {disk_bytes(pid)};"],
    [
      "if let Some(task) = task_info(pid)",
      "if let Some(task) = match fixture {Some(f) => Some(f[rows.len()]), None => task_info(pid)}",
    ],
  ]);
  let search = source("src/view.rs").match(/fn matches_search\([\s\S]*?\n}/)![0];
  search = search.replace("pid: Option<u32>", "pid: Option<u32>, _pool: &str");
  let display = "std::borrow::Cow::Borrowed(&r.name)";
  let compare = "a.name.cmp(&b.name)";
  if (mode === "inline") {
    appendFileSync(`${dir}/src/sample.rs`, source("scripts/profile/inline.rs"));
    instrument("sample", [
      ["pub name: String,", "pub name: ProcessName,"],
      ["self.name = String::from_utf8_lossy(raw).into_owned();", "self.name = ProcessName::from_raw(raw);"],
      [
        "Some(name) => name.to_string(),\n                None => String::from_utf8_lossy(raw).into_owned(),",
        "Some(name) => name.as_ref().into(), None => ProcessName::from_raw(raw),",
      ],
    ]);
    display = "std::borrow::Cow::Borrowed(r.name.as_str())";
    compare = "a.name.as_bytes().cmp(b.name.as_bytes())";
    search = search.replace("row.name.is_ascii()", "row.name.as_bytes().is_ascii()").replace(
      "row.name.to_lowercase()",
      "row.name.as_str().to_lowercase()",
    );
  } else if (mode === "packed") {
    instrument("sample", [
      ["pub name: String,", "pub name: std::ops::Range<usize>,"],
      [
        "let mut next = HashMap::with_capacity(processes.len());",
        "self.pool = String::with_capacity(processes.len()*16); let mut next = HashMap::with_capacity(processes.len());",
      ],
      ["                    rows.len(),", "                    rows.len(), &mut self.pool,"],
      [
        "&info.comm, &mut self.candidates, rows.len());",
        "&info.comm, &mut self.candidates, rows.len(), &mut self.pool);",
      ],
      [
        "candidates: &mut Candidates, index: usize)",
        "candidates: &mut Candidates, index: usize, pool: &mut String)",
      ],
      [
        "self.name = String::from_utf8_lossy(raw).into_owned();",
        "let start=pool.len();pool.push_str(&String::from_utf8_lossy(raw));self.name=start..pool.len();",
      ],
      [
        `capture.rows[index].name = match &cached.name {
                Some(name) => name.to_string(),
                None => String::from_utf8_lossy(raw).into_owned(),
            };`,
        `let start=self.pool.len();match &cached.name {
                Some(name) => self.pool.push_str(name), None => self.pool.push_str(&String::from_utf8_lossy(raw))
            } capture.rows[index].name=start..self.pool.len();`,
      ],
    ]);
    search = search.replace(/row\s*\.name/g, "(&_pool[row.name.clone()])");
    display = "std::borrow::Cow::Borrowed(&_pool[r.name.clone()])";
    compare = "_pool[a.name.clone()].cmp(&_pool[b.name.clone()])";
  } else if (mode === "reuse") {
    // Share the existing counter lookup; don't add a second pass or a second map.
    const src = source(`${dir}/src/sample.rs`);
    const call = src.match(/                row\.set_name\(\n[\s\S]*?\n                \);/)![0];
    instrument("sample", [
      ["pub name: String,", "pub name: std::sync::Arc<str>,"],
      ["struct Previous {", "struct Previous { name: std::sync::Arc<str>,"],
      [call, ""],
      [
        "next.insert(key, Previous { ticks, disk });",
        `${
          call.replace("rows.len(),", "rows.len(), old,")
        }\nnext.insert(key, Previous { ticks, disk, name: row.name.clone() });`,
      ],
      [
        "                }\n\n            } else {\n                // The BSD",
        `                } else {\n${
          call.replace("rows.len(),", "rows.len(), None,")
        }\n                }\n            } else {\n                // The BSD`,
      ],
      ["&info.comm, &mut self.candidates, rows.len());", "&info.comm, &mut self.candidates, rows.len(), None);"],
      [
        "candidates: &mut Candidates, index: usize)",
        "candidates: &mut Candidates, index: usize, old: Option<&Previous>)",
      ],
      [
        "self.name = String::from_utf8_lossy(raw).into_owned();",
        `self.name = match old { Some(prev) if prev.name.as_bytes()==raw => prev.name.clone(), _ => String::from_utf8_lossy(raw).as_ref().into() };`,
      ],
      [
        "Some(name) => name.to_string(),\n                None => String::from_utf8_lossy(raw).into_owned(),",
        "Some(name) => name.as_ref().into(), None => String::from_utf8_lossy(raw).as_ref().into(),",
      ],
    ]);
  } else if (mode === "bytes") {
    instrument("sample", [
      ["pub name: String,", "pub name: Box<[u8]>,"],
      ["self.name = String::from_utf8_lossy(raw).into_owned();", "self.name = raw.into();"],
      [
        "Some(name) => name.to_string(),\n                None => String::from_utf8_lossy(raw).into_owned(),",
        "Some(name) => name.as_bytes().into(), None => raw.into(),",
      ],
    ]);
    display = "String::from_utf8_lossy(&r.name)";
    compare = "display(a,_pool).cmp(&display(b,_pool))";
    search = search.replace(".as_bytes()", "").replace(
      "row.name.to_lowercase()",
      "display(row,_pool).to_lowercase()",
    );
  }
  return { name, instrument, dir, search, display, compare };
}

function build(mode: typeof variants[number], counters: boolean) {
  const { name, instrument, dir, search, display, compare } = prepare(mode, counters);
  const manifest = `${dir}/Cargo.toml`;
  writeFileSync(
    manifest,
    source(manifest).replace(/\[dependencies.rune\][\s\S]*?(?=\[dependencies.sysinfo\])/, "").replace(
      "strip = true",
      "strip = false",
    ),
  );
  const ops = source("scripts/profile/operations.rs").split("pub struct Start")[0].replace(/^use rune::.*$/m, "")
    .replace("use std::time::Instant;", "");
  const cpu = source("scripts/profile/sampler.rs").split("fn main()")[0];
  writeFileSync(
    `${dir}/src/main.rs`,
    cpu + (counters ? ops : "") + `
fn counts() -> [u64;4] { ${counters ? "COUNTS.get()" : "[0;4]"} }
fn main(){sample::replay(&std::env::args().nth(1).unwrap(),std::env::args().len()>2);}`,
  );
  instrument("main", [["use std::time::{Duration, Instant};", ""]]);
  appendFileSync(
    `${dir}/src/sample.rs`,
    `\n${search}
fn display<'a>(r:&'a Row,_pool:&'a str)->std::borrow::Cow<'a,str>{${display}}
fn name_cmp(a:&Row,b:&Row,_pool:&str)->std::cmp::Ordering{${compare}}
${source("scripts/profile/names.rs")}`,
  );
  const target = resolve(root, "build");
  assert(
    Bun.spawnSync([
      "cargo",
      "build",
      "--offline",
      "--release",
      "--target-dir",
      target,
      "--manifest-path",
      manifest,
      "--bin",
      name,
    ], { stderr: "inherit" }).success,
  );
  writeFileSync(bin(mode, counters), readFileSync(`${target}/release/${name}`), { mode: 0o755 });
}

if (Bun.argv.includes("--combined")) {
  const { combined } = await import("./combined");
  await combined(root, prepare("string"), prepare("packed"));
  process.exit(0);
}
for (const counters of [false, true]) for (const mode of variants) build(mode, counters);
const start = power();
const info = await Promise.all(variants.map((mode) => metadata(bin(mode), 3)));
const results = [];
for (const scenario of cases) {
  const runs = [];
  // Rotate a balanced five-way order and its reverse to cover all immediate predecessors.
  const orders = variants.flatMap((_, i) => {
    const ids = [0, 1, 4, 2, 3].map((n) => (n + i) % variants.length);
    return [ids.join(""), ids.reverse().join("")];
  });
  for (const order of [...orders, "count"]) {
    if (order === "count" && scenario === "live") break;
    for (const id of order === "count" ? "01234" : order) {
      assert(!read("pgrep", "-x", "rustc"), "Concurrent build");
      const mode = variants[Number(id)];
      const p = Bun.spawnSync([bin(mode, order === "count"), scenario], { stderr: "inherit" });
      assert(p.success);
      const [row, previous, n, units, ns, alloc, realloc, free, bytes] = p.stdout.toString().trim().split(" ").map(
        Number,
      );
      assert(ns > 0 && n > 0 && (scenario === "live" ? units > 0 : units === 850 * n));
      if (order === "count") assert(alloc > 0 && free > 0 && bytes > 0);
      runs.push({ mode, order, row, previous, units, n, ns, alloc, realloc, free, bytes });
    }
  }
  assert.deepEqual(power(), start);
  const times = variants.map((mode) =>
    spread(runs.filter((r) => r.mode === mode && r.order !== "count").map((r) => r.ns / r.n))
  );
  const pct = times.map((t) => 100 * (t.median / times[0].median - 1));
  results.push({ scenario, times, pct, runs });
  console.log(scenario, times, pct);
  await Bun.write(`${root}/runs.json`, JSON.stringify({ variants, info, results }, null, 2));
}
for (const [i, mode] of variants.entries()) {
  const dir = `${root}/${mode}/trace`;
  mkdirSync(dir);
  await record(dir, [bin(mode), "stable", "trace"], info[i], async () => ({ mode, scenario: "stable" }));
}
