import assert from "node:assert/strict";
import { readFileSync, rmSync } from "node:fs";
import { power, read } from "../usage";
import { report } from "./stacks";

export async function metadata(bin: string, seconds: number) {
  return {
    revision: read("git", "rev-parse", "HEAD"), seconds, power: power(),
    dirty: read("git", "status", "--porcelain", "--", "src", "Cargo.toml", "Cargo.lock", "scripts/profile") !== "",
    chip: read("sysctl", "-n", "machdep.cpu.brand_string"), macOS: read("sw_vers", "-productVersion"), rust: read("rustc", "-V"),
    sha256: new Bun.CryptoHasher("sha256").update(await Bun.file(bin).arrayBuffer()).digest("hex"),
  };
}

export async function record(dir: string, command: string[], info: Awaited<ReturnType<typeof metadata>>,
  prepare: (pid: number) => Promise<object>) {
  const raw = `${dir}/sample.txt`;
  const child = Bun.spawn(command, { stdout: "ignore", stderr: "ignore" });
  let profiler: Bun.Subprocess | undefined;
  const stop = () => {
    profiler?.kill();
    child.kill();
    rmSync(raw, { force: true });
    process.exit(1);
  };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  try {
    const measures = await prepare(child.pid);
    profiler = Bun.spawn(["/usr/bin/sample", String(child.pid), String(info.seconds), "1", "-file", raw], { stderr: "inherit" });
    assert.equal(await profiler.exited, 0);
    assert(child.exitCode === null && child.signalCode === null, "Profile interrupted");
    assert.deepEqual(power(), info.power, "Power changed");
    await report(dir, readFileSync(raw, "utf8"), { ...info, ...measures });
  } finally {
    child.kill();
    await child.exited;
    rmSync(raw, { force: true });
  }
}
