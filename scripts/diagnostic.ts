import assert from "node:assert/strict";
import { copyFileSync, cpSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";

export function diagnostic(dir: string, rows?: "fixture") {
  cpSync("src", `${dir}/src`, { recursive: true });
  copyFileSync("Cargo.lock", `${dir}/Cargo.lock`);
  // Cargo can reuse an earlier copy's dep-info when both crates share a target directory.
  const name = `rtipp-${basename(dir)}`;
  writeFileSync(
    `${dir}/Cargo.toml`,
    readFileSync("Cargo.toml", "utf8") +
      `\n[[bin]]\nname = "${name}"\npath = "src/main.rs"\n`,
  );
  function instrument(file: string, changes: [string, string][]) {
    const path = `${dir}/src/${file}.rs`;
    let source = readFileSync(path, "utf8");
    for (const [anchor, replacement] of changes) {
      assert.equal(source.split(anchor).length, 2, `Review diagnostic: ${anchor}`);
      source = source.replace(anchor, replacement);
    }
    writeFileSync(path, source);
  }
  if (rows === "fixture") {
    copyFileSync("scripts/agent/fixture.rs", `${dir}/src/fixture.rs`);
    instrument("main", [["mod fps;", "mod fps;\nmod fixture;"]]);
  }
  return { name, instrument };
}
