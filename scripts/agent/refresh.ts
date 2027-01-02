// bun scripts/agent/refresh.ts [rows] [current|legacy|version] [native] — keep the native window uncovered.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, readdirSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

export function buildRefresh(root: string, name: "refresh" | "refresh-base" | "refresh-head") {
  const quick = name !== "refresh";
  const dir = resolve(quick ? "target/quick/" + name : "target/refresh");
  const targetDir = resolve(quick ? "target/quick/build" : "target");
  const read = (file: string) => readFileSync(file, "utf8");
  function put(file: string, value: string) {
    const path = `${dir}/${file}`;
    if (existsSync(path) && read(path) === value) return;
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, value);
  }
  put("Cargo.lock", read(resolve(root, "Cargo.lock")));
  put("Cargo.toml", read(resolve(root, "Cargo.toml")) + `
[[bin]]
name = "${name}"
path = "src/main.rs"
`);
  put("src/refresh.rs", read("scripts/agent/refresh.rs"));

  // Fail closed if a probe site moves. Never change setup or add probes to the shipping app.
  const edits: Record<string, [string,string][]> = {
    "main.rs": [
      ["mod fps;", "#![allow(dead_code)]\nmod refresh;\nmod fps;"],
      ["fn main() {", "fn main() { if refresh::runtime_only() { return; }"],
      ["setup: Some(setup)", "setup: Some(refresh::setup)"],
      ["s.poll()", "refresh::poll(s, tx)"],
      [".with_state(state)", ".with_state(state).on_frame_stage(refresh::stage)"],
      ["self.pins.retain", "let identity = refresh::span(1); self.pins.retain"],
      ["self.capture = Some(capture);", "drop(identity); { let _retire = refresh::span(2); self.capture = Some(capture); }"],
    ],
    "view.rs": [
      ["pub fn reorder(&mut self) {", "pub fn reorder(&mut self) { let _sort = crate::refresh::span(3);"],
      ["overview::summary(p,", "let _dashboard = crate::refresh::span(4); overview::summary(p,"],
    ],
    "view/table.rs": [
      ["let r = s.at(i);", "let _row = crate::refresh::span(5); let r = s.at(i);"],
      ["let (prefix, value) = match column", "let _format = crate::refresh::span(6); let (prefix, value) = match column"],
      ["row_key(s.at(i).pid, emit)", "{ crate::refresh::key(); row_key(s.at(i).pid, emit) }"],
      ['col()\n            .key("rows")', 'let list = col().key("rows")'],
      [".scroll_anchor_off_top()", `.scroll_anchor_off_top()
      .on_visible_rows(|_: &mut State, range| { crate::refresh::VISIBLE.set((range.start, range.end)); false });
      let mode = crate::refresh::MODE.get().unwrap();
      if mode == "legacy" {
          list.virtual_rows(s.order.len(), HEIGHT,
              |s: &State, i| { crate::refresh::key(); format!("pid-{}", s.at(i).pid).into() },
              move |s: &State, i| process(p, s, i))
      } else {
          let list = if mode == "version" { list.virtual_rows_version(Order(s)) } else { list };
          list`],
      ["move |s: &State, i| process(p, s, i),\n            )", "move |s: &State, i| process(p, s, i),\n            ) }"],
      ["use rune::tok::Family;", `use rune::tok::Family;
      struct Order<'a>(&'a State);
      impl std::hash::Hash for Order<'_> {
          fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
              for i in 0..self.0.order.len() { let r = self.0.at(i); (r.pid, r.start).hash(h); }
          }
      }`],
    ],
  };
  const files = readdirSync(resolve(root, "src"), { recursive: true });
  if (quick) {
    for (const file of readdirSync(`${dir}/src`, { recursive: true })) {
      if (file.endsWith(".rs") && file !== "refresh.rs" && !files.includes(file)) unlinkSync(`${dir}/src/${file}`);
    }
  }
  for (const file of files) {
    if (!file.endsWith(".rs")) continue;
    let src = read(resolve(root, "src", file));
    for (const [site, replacement] of edits[file] ?? []) {
      assert.equal(src.split(site).length, 2, `ambiguous probe in ${file}: ${site}`);
      src = src.replace(site, replacement);
    }
    delete edits[file];
    put(`src/${file}`, src);
  }
  assert.deepEqual(Object.keys(edits), []);
  const target = "aarch64-apple-darwin";
  const build = Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target,
    "--target-dir", targetDir, "--manifest-path", `${dir}/Cargo.toml`, "--bin", name],
    { env: { ...Bun.env, ...(quick ? { CARGO_PROFILE_RELEASE_LTO: "off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS: "16",
      CARGO_PROFILE_RELEASE_INCREMENTAL: "true" } : {}), MACOSX_DEPLOYMENT_TARGET: "15.0" }, stderr: "inherit" });
  assert(build.success);
  return `${targetDir}/${target}/release/${name}`;
}

export async function refresh(bin: string, n: number, mode: string, native = false) {
  const child = Bun.spawn([bin, String(n), mode, native ? "native" : "runtime"], { stdout: "pipe", stderr: "inherit", timeout: 30000 });
  const output = await new Response(child.stdout).text();
  assert.equal(await child.exited, 0);
  const raw = output.trim().split("\n").map(line => line.split(/[\s,\[\]]+/).filter(Boolean).map(Number));
  assert.equal(raw.length, 55);
  const phases = ["poll", "identity", "retire", "order", "dashboard", "row", "field", "view", "layout", "text", "paint", "encode"];
  if (!native) phases[10] = "runtimeFrame";
  console.error(`rows=${n} mode=${mode} native=${native} median of 5; UI CPU µs (inclusive, not additive); Rust alloc+realloc`);
  const measured = phases.flatMap((name, i) => native || i < 7 || name === "runtimeFrame" ? [i] : []);
  const lines = [["case", "cpuMin", "cpu", "cpuMax", "alloc", "bytes", "keys", "first", "end",
    ...measured.map(i => phases[i]), ...measured.map(i => phases[i] + "Us")].join(",")];
  for (let i = 0; i <= 10; i++) {
    const rows = raw.filter(r => r[0] === i);
    assert.equal(rows.length, 5);
    for (const r of rows) {
      assert.equal(r.length, 31);
      assert(r[6] > r[5] && r[17] > 0 && (!native || i === 10 || r[14] > 0) && r.slice(19).every(t => t >= 0),
        "Missing view or incomplete frame; keep window uncovered");
      assert.equal(r[7], Number(i !== 10), "Unexpected snapshot acceptance count");
      if (i < 9 && mode !== "version") assert(r[4] >= n, "Missing key scan");
      assert(i < 9 ? r[5] === 0 : r[5] > 4, "Unexpected viewport; rerun without input");
    }
    const sorted = (k: number) => rows.map(r => r[k]).sort((a,b) => a-b);
    const us = (ns: number) => +(ns/1000).toFixed(1);
    const median = (k: number) => sorted(k)[2];
    lines.push([i === 10 ? "scroll" : `R${i}`, ...[0, 2, 4].map(j => us(sorted(1)[j])),
      ...[2, 3, 4, 5, 6].map(median), ...measured.map(j => median(7 + j)),
      ...measured.map(j => us(median(19 + j)))].join(","));
  }
  return lines.join("\n");
}

if (import.meta.main) {
  const n = Number(Bun.argv[2] ?? 700);
  const mode = Bun.argv[3] ?? "current";
  assert(Number.isSafeInteger(n) && n >= 100 && n <= 100000);
  const native = Bun.argv[4] === "native";
  assert(["current", "legacy", "version"].includes(mode) && (Bun.argv.length <= 4 || (native && Bun.argv.length === 5)));
  console.log(await refresh(buildRefresh(".", "refresh"), n, mode, native));
}
