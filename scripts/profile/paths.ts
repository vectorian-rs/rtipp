import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { diagnostic } from "../diagnostic";

const fields = [
  "requested",
  "successful",
  "verified",
  "uniquePaths",
  "uniqueDirectories",
  "totalBytes",
  "uniqueBytes",
  "radixBytes",
  "p50Bytes",
  "p95Bytes",
  "maxBytes",
];

// Only forward an allowlisted aggregate, never a subprocess transcript.
export function aggregate(line: string) {
  let row: Record<string, number | null>;
  try {
    row = JSON.parse(line);
  } catch {
    throw Error("Invalid path summary");
  }
  assert(row && Object.keys(row).length === fields.length);
  for (const key of fields) {
    const n = row[key];
    if (!row.verified && ["p50Bytes", "p95Bytes", "maxBytes"].includes(key)) assert(n === null);
    else assert(n !== null && Number.isSafeInteger(n) && n >= 0);
  }
  assert(row.requested! >= row.successful! && row.successful! >= row.verified!);
  assert(row.verified! >= row.uniquePaths! && row.uniquePaths! >= row.uniqueDirectories!);
  assert(row.totalBytes! >= row.uniqueBytes! && row.uniqueBytes! >= row.radixBytes!);
  return row;
}

if (import.meta.main) {
  const [mode, extra] = Bun.argv.slice(2);
  assert((mode === undefined || mode === "--live") && extra === undefined, "Expected [--live]");
  const root = "target/profile";
  mkdirSync(root, { recursive: true });
  const dir = mkdtempSync(`${root}/paths-`);
  const { name, instrument } = diagnostic(dir);
  copyFileSync("scripts/profile/paths.rs", `${dir}/src/main.rs`);
  instrument("sample", [
    ["if paths.is_empty() {", "crate::LOOKUPS.store(paths.len(), std::sync::atomic::Ordering::Relaxed); $&"],
  ]);
  const target = "aarch64-apple-darwin";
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
        `${root}/build`,
        "--manifest-path",
        `${dir}/Cargo.toml`,
        "--bin",
        name,
      ],
      { stderr: "inherit" },
    ).success,
  );
  const bin = `${root}/build/${target}/release/${name}`;
  const run = (...args: string[]) => {
    const result = Bun.spawnSync([bin, ...args]);
    assert(result.success, "Path diagnostic failed");
    return result.stdout.toString().trim().split("\n").map(aggregate);
  };
  const fixtures = run();
  assert.deepEqual(fixtures, [
    {
      requested: 4,
      successful: 0,
      verified: 0,
      uniquePaths: 0,
      uniqueDirectories: 0,
      totalBytes: 0,
      uniqueBytes: 0,
      radixBytes: 0,
      p50Bytes: null,
      p95Bytes: null,
      maxBytes: null,
    },
    {
      requested: 7,
      successful: 6,
      verified: 5,
      uniquePaths: 4,
      uniqueDirectories: 2,
      totalBytes: 23,
      uniqueBytes: 19,
      radixBytes: 10,
      p50Bytes: 5,
      p95Bytes: 5,
      maxBytes: 5,
    },
  ]);
  const live = mode ? run("--live") : undefined;
  if (live) assert(live.length === 1);
  console.log(JSON.stringify({ fixtures, live: live?.[0] }, null, 2));
}
