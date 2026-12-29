import assert from "node:assert/strict";
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { power, read as command, spread } from "../usage";
import { metadata, record } from "./record";
import { resolve } from "node:path";
import type { diagnostic } from "../scroll/build";
type Copy = ReturnType<typeof diagnostic> & { dir: string };
const read = (path: string) => readFileSync(path, "utf8");
function build({ dir, instrument }: Copy, packed: boolean) {
  const name = packed ? "combined-packed" : "combined-string";
  const manifest = `${dir}/Cargo.toml`;
  writeFileSync(manifest, read(manifest).replace(/name = "rtipp-(string|packed)"/, `name = "${name}"`));
  const clock = read("scripts/agent/refresh.rs").split("#[derive(Default)]")[0].replace(
    "use rune::{FrameStage, StageBoundary};",
    "",
  ).replace("use std::cell::{Cell, RefCell};", "use std::cell::Cell;").replace(
    "use std::sync::atomic::{AtomicBool, Ordering};",
    "",
  ).replace(/    static DATA:[\s\S]*?\n}/, "\n}");
  writeFileSync(`${dir}/src/combined.rs`, clock + read("scripts/profile/combined-frame.rs"));
  const fixture = read("scripts/profile/names.rs").match(/fn fixture\([\s\S]*?\n}/)![0];
  appendFileSync(
    `${dir}/src/sample.rs`,
    `\n${fixture}\nimpl Capture { pub fn name<'a>(&'a self, r:&'a Row)->&'a str { ${
      packed ? "&self.pool[r.name.clone()]" : "&r.name"
    } } }\n` + read("scripts/profile/combined.rs"),
  );
  instrument("main", [[
    "fn main() {",
    `mod combined;
fn main() { if std::env::args().nth(1).as_deref()==Some("replay"){return combined::replay();}`,
  ]]);
  instrument("view/table", [["let r = s.at(i);", "crate::combined::BUILT.update(|n|n+1); let r = s.at(i);"]]);
  if (packed) {
    const search = read("src/view.rs").match(/fn matches_search\([\s\S]*?\n}/)![0];
    instrument("view", [
      [search, search.replace("row: &Row,", "row: &Row, name:&str,").replace(/row\s*\.name/g, "name")],
      ["matches_search(row, &query, pid)", "matches_search(row,capture.name(row), &query, pid)"],
      [
        "compare(Some(&a.name), Some(&b.name), desc)",
        "compare(Some(capture.name(a)), Some(capture.name(b)), desc)",
      ],
    ]);
    instrument("view/table", [
      [
        "move |s: &State, i| process(p, s, i),",
        `move |s: &State, i| {
          let r=s.at(i);
          let revision=(i,r.start,r.parent,s.capture.as_ref().unwrap().name(r),r.status,r.cpu.map(f32::to_bits),r.cpu_time,r.threads,r.rss,r.runtime);
          rune::memo(format!("row-{}",r.pid),revision,||process(p,s,i))
      },`,
      ],
      ['Name => ("", r.name.clone()),', 'Name => ("", s.capture.as_ref().unwrap().name(r).to_owned()),'],
      ["fn disclosure(p: &Palette,", "fn disclosure(s:&State,p: &Palette,"],
      ["disclosure(p, r, node,", "disclosure(s,p, r, node,"],
      ['format!("{action} {}", r.name)', 'format!("{action} {}", s.capture.as_ref().unwrap().name(r))'],
      ["file.starts_with(&r.name)", "file.starts_with(s.capture.as_ref().unwrap().name(r))"],
      [".unwrap_or(&r.name);", ".unwrap_or(s.capture.as_ref().unwrap().name(r));"],
    ]);
  }
  const target = "aarch64-apple-darwin";
  const result = Bun.spawnSync([
    "cargo",
    "build",
    "--locked",
    "--offline",
    "--release",
    "--target",
    target,
    "--target-dir",
    resolve("target"),
    "--manifest-path",
    manifest,
    "--bin",
    name,
  ], {
    stderr: "inherit",
    env: { ...Bun.env, MACOSX_DEPLOYMENT_TARGET: "15.0", CARGO_PROFILE_RELEASE_STRIP: "false" },
  });
  assert(result.success);
  return `target/${target}/release/${name}`;
}
export async function combined(root: string, base: Copy, candidate: Copy) {
  const bins = [build(base, false), build(candidate, true)];
  await measure(root, bins);
}

const scenarios = ["stable", "one", "offscreen", "tick", "mixed", "scroll"];
const groups = [...scenarios, "ticking", "all"];
export async function measure(root: string, bins: string[]) {
  const info = await Promise.all(bins.map((bin) => metadata(bin, 3)));
  assert.notEqual(info[0].sha256, info[1].sha256);
  const runs = [];
  let expected: string[] | undefined;
  for (const order of ["01", "10", "10", "01", "10", "01", "01", "10"]) {
    for (const arm of order) {
      assert(!command("pgrep", "-x", "rustc"), "Concurrent build");
      const child = Bun.spawnSync([bins[+arm], "replay"], { stderr: "inherit", timeout: 30000 });
      assert(child.success);
      const lines = child.stdout.toString().trim().split("\n").map((l) => l.split(" "));
      assert.equal(lines.length, 120);
      const digest = lines.map((l, i) => {
        assert.equal(l.length, 6);
        assert.equal(l[0], scenarios[Math.floor(i / 20)]);
        assert(+l[1] > 0 && +l[2] > 0 && +l[3] > 0);
        if (arm === "0" || ["tick", "mixed", "scroll"].includes(l[0])) assert(+l[4] > 0, "Missing row builds");
        return l[5];
      });
      expected ??= digest;
      assert.deepEqual(digest, expected, "Snapshot or ordering mismatch");
      assert.deepEqual(power(), info[0].power);
      const values = groups.map((group) => {
        const rows = lines.filter(([name]) =>
          group === "all" || group === name || (group === "ticking" && scenarios.indexOf(name) >= 3)
        );
        const times = rows.map((l) => +l[1]).sort((a, b) => a - b);
        return [
          ...[1, 2, 3, 4].map((k) => rows.reduce((sum, l) => sum + Number(l[k]), 0)),
          times[Math.ceil(times.length * .95) - 1],
        ];
      });
      runs.push({ arm, order, values });
    }
  }
  await Bun.write(`${root}/combined.json`, JSON.stringify({ info, groups, runs }, null, 2));
  for (const [i, group] of groups.entries()) {
    const count = group === "all" ? 120 : group === "ticking" ? 60 : 20;
    const stats = bins.map((_, arm) =>
      spread(runs.filter((r) => +r.arm === arm).map((r) => r.values[i][0] / count))
    );
    console.log(group, stats, (stats[1].median / stats[0].median - 1) * 100);
  }
  for (const [i, bin] of bins.entries()) {
    const dir = `${root}/trace-${i}`;
    mkdirSync(dir);
    await record(dir, ["/usr/bin/env", "MATRIX_TRACE=1", bin, "replay"], info[i], async () => ({ groups }));
  }
}
