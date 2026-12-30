import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { resolve } from "node:path";
import { diagnostic } from "../diagnostic";

// Keep all diagnostic hooks (including forced redraws) out of the shipped application.
type Variant = "default" | "double" | "damage" | "large";
export function prepareProbe(dir: string, variant?: Variant) {
  const { name, instrument } = diagnostic(dir, "fixture");
  copyFileSync("scripts/scroll/probe.rs", `${dir}/src/probe.rs`);
  copyFileSync("scripts/scroll/work.rs", `${dir}/src/work.rs`);
  instrument("main", [
    ["mod fps;", "mod fps;\nmod probe;\nmod work;"],
    ["fn main() {", 'fn main() { if std::env::args().nth(2).as_deref() == Some("work") { return work::run(); }'],
    ["    AppSpec {", "    probe::observe(AppSpec {"],
    ["    .run();", "    ).run();"],
    ["            s.poll()", "            probe::poll(s, tx)"],
    ["move |frame| presented(frame.seq(), frame.presented_at())", 'move |frame| { probe::present(frame); presented(frame.seq(), if probe::case() == "no-fps" { None } else { frame.presented_at() }); }'],
    ["match result {\n                        Ok((capture, paths))", "if probe::withhold() { continue; } match result {\n                        Ok((capture, paths))"],
  ]);
  instrument("view/table", [
    [".virtual_overscan(0.5, 0.1)", ""],
    ["    let table = col()", `    let rows = if crate::probe::case() == "baseline" { rows } else { rows.virtual_overscan(0.5, 0.1) };
    let table = col()`],
    ["s.fps.watch(1)", "{ let watch = s.fps.watch(1); move |p: rune::ScrollPos| { crate::probe::Y.store(p.offset[1] as usize, std::sync::atomic::Ordering::Relaxed); watch(p); } }"],
    ["fn process(p: &Palette, s: &State, i: usize) -> El {", "$& crate::probe::ROWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);"],
  ]);
  if (variant) {
    copyFileSync("scripts/scroll/evidence.rs", `${dir}/src/evidence.rs`);
    const option = variant === "double" ? ".frame_latency(1)" : variant === "large" ? ".retain_large_damage(true)" : "";
    instrument("main", [
      ["mod probe;", "$& mod evidence;"],
      ["probe::observe(AppSpec {", "evidence::observe(probe::observe(AppSpec {"],
      ["    ).run();", `    ${option})).run();`],
      ["let result = sampler.capture(all_paths, &ids);", 'let begin = Instant::now(); id_us = probe::us(begin); $& println!("collection {} {}",probe::us(begin),probe::us(Instant::now()));'],
      ['    reading: Option<Reading>,', '$&\n    snapshot_id: u64,'],
      ['let (reading, paths) = match command', 'let mut id_us = 0; $&'],
      ['slot.publish((generation, result), sampler.last);', 'if slot.reading.is_some() { println!("skip {}", slot.snapshot_id); } $& slot.snapshot_id = id_us;'],
      ['drop(slot);\n            wake();', 'let published = Instant::now(); $& if id_us != 0 { println!("snapshot {id_us} {}",probe::us(published)); }'],
      ['let reading = slot.reading.take();', '$& let snapshot_id = slot.snapshot_id;'],
      ['let changed = reading.is_some_and(|r| self.apply(r));', 'let adopting = reading.as_ref().is_some_and(|(_,result)| current && result.is_ok()); let start = Instant::now(); $& if adopting { evidence::adopted(snapshot_id); println!("adopt {snapshot_id} {} {}",probe::us(start),probe::us(Instant::now())); }'],
      ['self.capture = Some(capture);\n                self.reorder();', 'self.capture = Some(capture); let start = Instant::now(); self.reorder(); println!("reorder {} {}",probe::us(start),probe::us(Instant::now()));'],
      ["fn toggle(&mut self) {", '$& println!("pause {} {}",probe::us(Instant::now()), !self.paused);'],
    ]);
    instrument("view/table", [
      ['crate::probe::ROWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);', 'if crate::probe::ROWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0 { crate::evidence::first_row(); }'],
    ]);
    instrument("probe", [
      ["fn us(", "pub fn us("],
      ['if index == 0 {\n                    let [draw', 'if index == 0 { crate::evidence::rows(seq); let [draw'],
      ['case() == "paused"', 'matches!(case(), "paused" | "trace-paused")'],
      ["if t >= 12_500_000 {", `if case() == "gesture" {
          let changed = s.poll();
          if changed { println!("update {t} {} {}",now.elapsed().as_micros(),s.order.len()); }
          return changed;
        }
        if case().starts_with("trace") { crate::evidence::poll(t); }
        if t >= (if case().starts_with("trace") { 19_000_000 } else { 12_500_000 }) {`],
      ["if let Some(label)", 'println!("size {} {}",rt.viewport.0,rt.viewport.1); if let Some(label)'],
    ]);
    instrument("fps", [
      ["viewport.set(offset);", '$& println!("offset {} {axis} {}",crate::probe::us(Instant::now()),offset[axis]);'],
      ["queue.push_back((seq, viewport.get()));", '$& let [x,y]=viewport.get(); println!("position {seq} {x} {y}");'],
      ["count(at, moved);", 'if moved { println!("movement {seq}"); } $&'],
      ["published = Some(now);", '$& println!("publish {} {rate} {} {}",crate::probe::us(now),frames.len(),span.as_micros());'],
    ]);
  }
  return name;
}

export function build(dir: string, variant?: Variant) {
  const name = prepareProbe(dir, variant);
  const target = "aarch64-apple-darwin";
  const result = Bun.spawnSync(["cargo", "build", "--locked", "--release", "--target", target,
    ...(variant ? ["--config", "profile.release.strip=false"] : []),
    ...(variant === "damage" || variant === "large" ? ["--features", "rune/partial-damage"] : []),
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
