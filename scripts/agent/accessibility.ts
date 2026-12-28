import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { fixture } from "./interaction";

const {bin, dir} = fixture(true);
type Node = {key?: string; role: string; name: string; states?: string[]; bounds: number[]; scroll?: number[]; children?: Node[]};
type Step = string | {type: string; name?: string; cmd?: boolean; key?: string};
function check(label: string, steps: Step[], size = "1160x740") {
  const script = `${dir}/${label}.input.json`;
  const tree = `${dir}/${label}.tree.json`;
  writeFileSync(script, JSON.stringify(steps.map((step, i) => ({t: (i+1)/20,
    ...(typeof step === "string" ? {type: "key", name: step} : step)}))));
  const result = Bun.spawnSync([bin, "--script", script, "--tree", tree, "--size", size,
    "--at", String(steps.length/20 + 0.2), "--settle"]);
  assert(result.success, result.stderr.toString());
  const {accessibility, warnings} = JSON.parse(readFileSync(tree, "utf8"));
  assert.deepEqual(warnings, []);
  if (size === "720x360") {
    assert.deepEqual(accessibility.bounds, [0, 0, 540, 270]); // 20 pt on a 15 pt base
    assert(!result.stderr.toString().includes('unkeyed sibling shift under "#0/titlebar"'));
  }
  const nodes = new Map<string, Node>();
  function visit(n: Node) {
    if (n.key) nodes.set(n.key, n);
    n.children?.forEach(visit);
  }
  visit(accessibility);
  return (key: string, role: string, state?: string) => {
    const n = nodes.get(key);
    assert(n?.name, `${label}: missing ${key} or name`);
    assert.equal(n.role, role, `${label}: ${key}`);
    if (state) assert(n.states?.includes(state), `${label}: ${key} not ${state}`);
    return n;
  };
}

const find = {type: "key", name: "f", cmd: true};
const search = check("search", [find]);
assert.equal(search("search", "text-input", "focused").name, "Search by process name or exact PID");
search("mode-List", "button", "selected");
check("tab", [find, "Tab"])("mode-Tree", "button", "focused");
const tree = [find, "Tab", "Enter", "Down", "Left"];
for (const [label, steps, open] of [
  ["collapse", tree, false],
  ["expand", [...tree, "Right"], true],
  ["disclosure", [...tree, {type: "tap", key: "branch-4999"}], true],
] as const) {
  const node = check(label, [...steps]);
  node("mode-Tree", "button", "selected");
  node("processes", "list-box", "focused");
  const parent = node("pid-4999", "list-box-option", "selected");
  assert(parent.name.includes(open ? ", expanded," : ", collapsed,"));
  assert.equal(node("branch-4999", "button").name, `${open ? "Collapse" : "Expand"} Worker 1999`);
}
for (const size of ["1160x740", "720x360"]) {
  const zoom = size === "720x360" ? Array(5).fill({type: "key", name: "=", cmd: true}) : [];
  const node = check(size, [...zoom, find, "Escape", ...Array(28).fill("Down"), "Up"], size);
  const table = node("processes", "list-box", "focused");
  assert(table.scroll && table.scroll[1] > 0);
  const row = node("pid-4973", "list-box-option", "selected");
  assert(row.bounds[1] >= table.bounds[1] - 0.1);
  assert(row.bounds[1] + row.bounds[3] <= table.bounds[1] + table.bounds[3] + 0.1);
}
console.log(`Rune focus, disclosure and virtual keyboard selection passed: ${dir}`);
