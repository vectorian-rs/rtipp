import assert from "node:assert/strict";
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";

export function diagnostic(dir: string) {
  cpSync("src", `${dir}/src`, { recursive: true });
  copyFileSync("scripts/agent/fixture.rs", `${dir}/src/fixture.rs`);
  copyFileSync("Cargo.lock", `${dir}/Cargo.lock`);
  // Cargo can reuse an earlier copy's dep-info when both crates share a target directory.
  const name = `rtipp-${basename(dir)}`;
  writeFileSync(`${dir}/Cargo.toml`, readFileSync("Cargo.toml", "utf8") +
    `\n[[bin]]\nname = "${name}"\npath = "src/main.rs"\n`);
  function instrument(file: string, changes: [string, string][]) {
    const path = `${dir}/src/${file}.rs`;
    let source = readFileSync(path, "utf8");
    for (const [anchor, replacement] of changes) {
      assert.equal(source.split(anchor).length, 2, `Review diagnostic: ${anchor}`);
      source = source.replace(anchor, replacement);
    }
    writeFileSync(path, source);
  }
  instrument("main", [["mod fps;", "mod fps;\nmod fixture;"]]);
  return { name, instrument };
}

// Keep all diagnostic hooks (including forced redraws) out of the shipped application.
export function build(dir: string) {
  const { name, instrument } = diagnostic(dir);
  copyFileSync("scripts/scroll/probe.rs", `${dir}/src/probe.rs`);
  copyFileSync("scripts/scroll/work.rs", `${dir}/src/work.rs`);
  instrument("main", [
    ["mod fps;", "mod fps;\nmod probe;\nmod work;"],
    ["fn main() {", 'fn main() { if std::env::args().nth(2).as_deref() == Some("work") { return work::run(); }'],
    ["    AppSpec {", "    probe::observe(AppSpec {"],
    ["    .run();", "    ).run();"],
    ["            s.poll()", "            probe::poll(s, tx)"],
    ["if let Some(at) = frame.presented_at() {", "probe::present(frame); if probe::case() != \"no-fps\" && let Some(at) = frame.presented_at() {"],
    ["match result {\n                        Ok((capture, paths))", "if probe::withhold() { continue; } match result {\n                        Ok((capture, paths))"],
  ]);
  instrument("view/table", [
    [".virtual_overscan(0.5, 0.1)", ""],
    ["    let table = col()", `    let rows = if crate::probe::case() == "baseline" { rows } else { rows.virtual_overscan(0.5, 0.1) };
    let table = col()`],
    [".key(TABLE)", ".key(TABLE).on_scroll_offset(|p| crate::probe::Y.store(p.offset[1] as usize, std::sync::atomic::Ordering::Relaxed))"],
    ["fn process(p: &Palette, s: &State, i: usize) -> El {", "$& crate::probe::ROWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);"],
  ]);
  const target = "aarch64-apple-darwin";
  const result = Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target,
    "--target-dir", resolve("target"), "--manifest-path", `${dir}/Cargo.toml`, "--bin", name],
    { stdout: "inherit", stderr: "inherit" });
  assert(result.success, "Scroll probe build failed");
  const bin = `${dir}/rtipp-scroll`;
  copyFileSync(`target/${target}/release/${name}`, bin);
  return bin;
}

if (import.meta.main) {
  mkdirSync("target", { recursive: true });
  const bin = build(mkdtempSync("target/scroll-"));
  console.log(bin);
  for (const mode of ["baseline", "live", "live", "baseline", "baseline", "live"]) {
    console.log(mode);
    assert(Bun.spawnSync([bin, mode, "work"], { stdout: "inherit", stderr: "inherit" }).success);
  }
}
