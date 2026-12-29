import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { diagnostic } from "../scroll/build";

export function prepareInteraction(dir: string) {
  const {name, instrument} = diagnostic(dir, "fixture");
  copyFileSync("scripts/agent/interaction.rs", `${dir}/src/interaction.rs`);
  copyFileSync("scripts/scroll/work.rs", `${dir}/src/work.rs`);
  instrument("work", [
    ["use crate::probe::", "use crate::interaction::"],
    ["fn cpu_ns()", "pub fn cpu_ns()"],
  ]);
  instrument("main", [
    ["mod fps;", "#![allow(dead_code)]\nmod fps;\nmod interaction;\nmod work;"],
    ["fn main() {", 'fn main() { if std::env::args().nth(1).as_deref() == Some("work") { return interaction::run(); }'],
    ["setup: Some(setup)", "setup: Some(|_: &mut State, _| {})"],
    ["let state = State::new();", "let state = interaction::state();"],
    ["740.0), State::new, view::window", "740.0), interaction::state, view::window"],
  ]);
  instrument("view/table", [
    ["fn process(p: &Palette, s: &State, i: usize) -> El {", "$& crate::interaction::ROWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);"],
    ["s.fps.watch(1)", `{
      let watch = s.fps.watch(1);
      move |p: rune::ScrollPos| {
        crate::interaction::Y.store(p.offset[1] as usize, std::sync::atomic::Ordering::Relaxed);
        watch(p);
      }
    }`],
    ["item.hover(Color::srgb(p.hover))", 'if crate::interaction::NO_HOVER.load(std::sync::atomic::Ordering::Relaxed) { item } else { $& }'],
  ]);
  return {name, instrument};
}

export function fixture(tooling: boolean) {
  mkdirSync("target", {recursive: true});
  const dir = mkdtempSync("target/interaction-");
  const {name} = prepareInteraction(dir);
  const target = "aarch64-apple-darwin";
  const result = Bun.spawnSync(["cargo", "build", "--locked", "--manifest-path", `${dir}/Cargo.toml`, "--target-dir", "target", "--bin", name,
    ...(tooling ? ["--features", "rune/tooling"] : ["--release", "--target", target])],
    {env: {...process.env, MACOSX_DEPLOYMENT_TARGET: "15.0"}, stderr: "inherit"});
  assert(result.success);
  return {dir, bin: `target/${tooling ? 'debug' : `${target}/release`}/${name}`};
}

if (import.meta.main) {
  const {bin} = fixture(false);
  assert(Bun.spawnSync([bin, "work"], {stdout: "inherit", stderr: "inherit"}).success);
}
