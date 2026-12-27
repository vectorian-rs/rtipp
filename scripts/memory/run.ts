import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { power, read, sample } from "../usage";
import { report, type Row } from "./report";

function command(...args: string[]) {
  const value = read(...args);
  assert(value, `Cannot read ${args.slice(0, 2).join(" ")}`);
  return value;
}
function build(...args: string[]) {
  const result = Bun.spawnSync(args, { stdout: "inherit", stderr: "inherit" });
  assert(result.success, `${args[0]} build failed`);
}
function unlocked() {
  const session = command("ioreg", "-n", "Root", "-d1", "-a");
  assert(!/CGSSessionScreenIsLocked<\/key>\s*<true\/>/.test(session), "Unlock the screen and repeat");
}
function idle() {
  unlocked();
  assert(!read("pgrep", "-x", "rtipp|cargo|rustc"), "Quit rtipp and finish builds before measuring");
}

assert.equal(Bun.argv.length, 2, "Usage: mise run memory");
assert.equal(command("uname", "-m"), "arm64");
idle();
const target = "aarch64-apple-darwin";
const root = resolve("target/memory");
mkdirSync(root, { recursive: true });
const dir = mkdtempSync(`${root}/run-`);
console.error(`Local evidence: ${dir}`);
const cargo = ["cargo", "build", "--locked", "--release", "--target", target, "--target-dir", resolve("target")];
build(...cargo);
const release = `target/${target}/release`;
copyFileSync(`${release}/rtipp`, `${dir}/rtipp`);
// Reuse the exact manifest, lock and release profile without adding a shipped binary target.
const manifest = await Bun.file("Cargo.toml").text();
const blank = `${root}/blank`;
mkdirSync(blank, { recursive: true });
writeFileSync(`${blank}/Cargo.toml`, `${manifest}\n[[bin]]\nname = "blank-rune"\npath = "blank.rs"\n`);
copyFileSync("Cargo.lock", `${blank}/Cargo.lock`);
copyFileSync("scripts/memory/blank.rs", `${blank}/blank.rs`);
build(...cargo, "--manifest-path", `${blank}/Cargo.toml`, "--bin", "blank-rune");
copyFileSync(`${release}/blank-rune`, `${dir}/blank-rune`);
const clang = ["xcrun", "clang", "-Os", "-fobjc-arc", "-framework", "AppKit", "scripts/memory/window.m"];
build(...clang, "-o", `${dir}/appkit`);
build(...clang, "-DMETAL", "-framework", "Metal", "-framework", "QuartzCore", "-o", `${dir}/metal`);
const binaries = [];
for (const name of ["appkit", "metal", "blank-rune", "rtipp"]) {
  const file = Bun.file(`${dir}/${name}`);
  const hash = new Bun.CryptoHasher("sha256").update(await file.arrayBuffer()).digest("hex");
  binaries.push(`${name}: ${file.size} bytes, SHA-256 ${hash}`);
}
const tree = command("cargo", "tree", "--locked", "--target", target, "-e", "normal", "--prefix", "none");
assert(!/^wgpu(?:-| )/m.test(tree), "wgpu dependency detected; review backend before comparing");
const display = () => command("osascript", "-l", "JavaScript", "-e",
  "ObjC.import('AppKit'); const s=$.NSScreen.mainScreen; [s.backingScaleFactor,s.maximumFramesPerSecond].join(',')");
const screen = display();
const [scale, hz] = screen.split(",").map(Number);
assert(scale > 0 && hz > 0);
const settings = power();
const rune = Bun.TOML.parse(manifest).dependencies.rune;
const date = new Date().toISOString().slice(0, 10);
const metadata = [
  `${command("git", "rev-parse", "HEAD")}${read("git", "status", "--porcelain") ? " (dirty)" : ""}`,
  `${command("sysctl", "-n", "machdep.cpu.brand_string")}, macOS ${command("sw_vers", "-productVersion")}, ${scale}×, ${hz} Hz maximum`,
  `${settings.powerSource}, Low Power Mode ${settings.lowPowerMode ?? "unknown"}`,
  `${command("rustc", "-V")}, Bun ${Bun.version}, ${command("xcrun", "clang", "--version").split("\n")[0]}`,
  `Rune ${rune.rev}: ${rune.features.join(", ")}; no wgpu in normal dependencies`, ...binaries,
];
const cases = { appkit: ["appkit"], metal2: ["metal", "2"], metal3: ["metal", "3"], rune: ["blank-rune"], live: ["rtipp"] };
async function measure(name: keyof typeof cases): Promise<Row> {
  idle();
  const [bin, ...args] = cases[name];
  const utc = new Date().toISOString();
  const load = command("sysctl", "-n", "vm.loadavg");
  const child = Bun.spawn([`${dir}/${bin}`, ...args], { stdout: "pipe", stderr: "ignore" });
  const stop = () => { child.kill(); process.exit(1); };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  const state = () => command("osascript", "-l", "JavaScript", "-e",
    `ObjC.import('AppKit'); const a=$.NSRunningApplication.runningApplicationWithProcessIdentifier(${child.pid}); [a.isActive,a.isHidden].join(',')`);
  try {
    await Bun.sleep(6400);
    const start = state();
    const samples = [];
    for (let i = 0; i < 6; i++) {
      await Bun.sleep(600);
      samples.push(sample(child.pid));
    }
    assert(samples.at(-1)!.at - samples[0].at < 3600, "Missed sample interval");
    const vm = read("vmmap", "-summary", String(child.pid));
    const end = state();
    const mean = (key: "rss" | "footprint") => samples.reduce((sum, s) => sum + s[key], 0) / 6e6;
    return { name, utc, load, start, end, rss: mean("rss"), footprint: mean("footprint"),
      surfaces: vm?.match(/^IOSurface\s+\S+\s+(\S+)/m)?.[1] ?? "—" };
  } finally {
    child.kill();
    await child.exited;
    process.off("SIGINT", stop);
    process.off("SIGTERM", stop);
    if (bin === "metal") assert.equal((await new Response(child.stdout).text()).trim(),
      `${1160 * scale} x ${740 * scale}, ${args[0]} max drawables`, "Metal control failed");
  }
}
const rows: Row[] = [];
const names = Object.keys(cases) as (keyof typeof cases)[];
for (const order of [names, names.toReversed(), [...names.slice(2), ...names.slice(0, 2)]]) {
  for (const name of order) {
    console.error(`${rows.length + 1}/15: ${name}`);
    rows.push(await measure(name));
    unlocked();
    assert.deepEqual(power(), settings, "Power changed; repeat the series");
    assert.equal(display(), screen, "Display changed; repeat the series");
    writeFileSync(`${dir}/series.json`, JSON.stringify({ date, metadata, rows }, null, 2));
  }
}
const path = `${dir}/${date}-result.md`;
writeFileSync(path, report({ date, metadata, rows }));
console.log(path);
