import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { diagnostic } from "../scroll/build";

mkdirSync("target", { recursive: true });
const dir = mkdtempSync("target/agent-");
const { name, instrument } = diagnostic(dir, "fixture");
// Replace both state constructors and disconnect setup before any headless tree is written.
instrument("main", [
  ["mod fps;", "#![allow(dead_code)] // The fixture disconnects the sampler.\nmod fps;"],
  ["fn main() {", `fn seeded() -> State {
    let mut s = State::new();
    s.apply((0, Ok(fixture::capture(1, 0))));
    s
  }
  fn main() {`],
  ["let state = State::new();", "let state = seeded();"],
  ["740.0), State::new, view::window", "740.0), seeded, view::window"],
  ["setup: Some(setup),", "setup: None,"],
  ["poll: Some(|s, _, tx|", "poll: Some(|s: &mut State, _, tx|"],
]);
const bin = `target/debug/${name}`;
console.log(`Local Rune fixture: ${bin}, evidence: ${dir}`);
assert(Bun.spawnSync(["cargo", "build", "--locked", "--features", "rune/tooling", "--target-dir", "target",
  "--manifest-path", `${dir}/Cargo.toml`, "--bin", name], { stderr: "inherit" }).success);

const script = `${dir}/input.json`;
writeFileSync(script, JSON.stringify([
  { t: 0.1, type: "move", x: 500, y: 500 },
  { t: 0.2, type: "move", x: 520, y: 500 },
  { t: 0.3, type: "move", x: 520, y: 534 },
  { t: 0.4, type: "wheel", x: 520, y: 534, dy: -340 },
  { t: 0.5, focus_key: "processes" },
  { t: 0.6, type: "key", name: "Down" },
]));

type Node = { key?: string; role: string; rect: number[]; states?: string[]; children?: Node[] };
function selected(n: Node): boolean {
  return (n.key === "pid-4999" && n.states?.includes("selected")) || !!n.children?.some(selected);
}
for (const [at, first] of [[0.05, 4999], [0.35, 4999], [0.48, 4989], [0.9, 4999]]) {
  const tree = `${dir}/${at}.json`;
  const result = Bun.spawnSync([bin, "--script", script, "--tree", tree, "--at", String(at),
    "--size", "1160x740", "--scale", "2", ...(at === 0.9 ? ["--trace", `${dir}/trace.jsonl`] : [])]);
  assert(result.success, result.stderr.toString());
  const { elements, accessibility, warnings } = JSON.parse(readFileSync(tree, "utf8"));
  assert.deepEqual(warnings, []);
  const table = elements.find((n: Node) => n.key === "processes");
  assert.equal(table.role, "listbox");
  const [, top, , height] = table.rect;
  const rows: Node[] = elements.filter((n: Node) => n.role === "option" && n.rect[1] >= top && n.rect[1] < top + height);
  assert(rows.length > 0);
  let y = top;
  for (const [i, row] of rows.entries()) {
    assert.equal(row.key, `pid-${first - i}`);
    assert.equal(row.rect[1], y);
    y += row.rect[3];
  }
  assert(y >= top + height, `Unfilled viewport at ${at}`);
  assert.equal(selected(accessibility), at === 0.9);
  console.log(`${at}s: ${rows.length} visible options from PID ${first}, selection and viewport OK`);
}
