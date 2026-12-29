import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { resolve } from "node:path";
import { diagnostic } from "../scroll/build";

export function build() {
  mkdirSync("target/profile", { recursive: true });
  const dir = `${mkdtempSync("target/profile/probe-")}/performance`;
  const { name, instrument } = diagnostic(dir);
  copyFileSync("scripts/profile/operations.rs", `${dir}/src/operations.rs`);
  instrument("main", [
    ["mod fps;", "mod fps;\nmod operations;"],
    [
      "let result = sampler.capture(all_paths, &ids);",
      `let start = operations::Start::new();
                    $&
                    start.end("capture", result.as_ref().map_or(0, |(c, _)| c.rows.len()));`,
    ],
    [".with_state(state)", "$&\n    .on_frame_stage(operations::stage())"],
    ["encoded(frame.seq());", 'println!("encoded"); $&'],
  ]);
  instrument("sample", [
    ...["pub fn capture(", "fn process_rows(", "fn task_info(", "fn disk_bytes("].map(
      (s) => [s, "#[inline(never)]\n$&"] as [string, string],
    ),
    ["for info in processes {", "let loop_start = crate::operations::Start::new();\n        $&"],
    ["self.previous = next;", 'loop_start.end("processLoop", processes.len());\n        $&'],
  ]);
  const target = "aarch64-apple-darwin",
    out = resolve("target/profile/build");
  assert(
    Bun.spawnSync(
      [
        "cargo",
        "build",
        "--locked",
        "--release",
        "--target",
        target,
        "--target-dir",
        out,
        "--manifest-path",
        `${dir}/Cargo.toml`,
        "--bin",
        name,
      ],
      { env: { ...process.env, CARGO_PROFILE_RELEASE_STRIP: "false" }, stderr: "inherit" },
    ).success,
  );
  const bin = resolve(dir, name);
  copyFileSync(`${out}/${target}/release/${name}`, bin);
  return bin;
}
