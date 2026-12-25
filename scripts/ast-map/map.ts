import { $ } from "bun";
import assert from "node:assert/strict";

function category(k: string) {
  if (["If", "Match", "ForLoop", "Loop", "While"].includes(k)) return "Control";
  if (k === "Closure") return "Closure";
  if (["MethodCall", "Call", "MacCall"].includes(k)) return "Call";
  if (["Assign", "AssignOp", "Let", "Local"].includes(k)) return "Binding";
  return "Other";
}

type Node = {
  a: number;
  b: number;
  k: string;
  label: string;
  p: number;
  kind: string;
  compact: boolean;
};
function measure(nodes: Node[], chars: string[]) {
  const stats = {
    nodes: nodes.length - 1,
    syntaxDepth: 0,
    structureDepth: 0,
    controls: 0,
    controlDepth: 0,
    closures: 0,
  };
  const depth = [0],
    branch = [0],
    structure = [0];
  for (let i = 1; i < nodes.length; i++) {
    const n = nodes[i],
      p = nodes[n.p];
    assert(n.k && n.a >= p.a && n.b <= p.b && n.a < n.b, JSON.stringify([n, p]));
    const raw = chars.slice(n.a, n.b).join("").replace(/\s+/g, " ");
    n.label ||=
      n.k === "Call"
        ? raw.split("(")[0] + "()"
        : n.k === "Let" || n.k === "Local"
          ? raw.split("=")[0].slice(0, 40)
          : ["Lit", "Path", "Field", "MacCall"].includes(n.k)
            ? raw.slice(0, 38)
            : n.k;
    n.kind = category(n.k);
    const chain = p.k === "MethodCall" && n.k === "MethodCall" && p.a === n.a;
    n.compact = n.kind !== "Other" && !chain;
    depth[i] = depth[n.p] + 1;
    structure[i] = structure[n.p] + Number(n.compact);
    branch[i] = branch[n.p] + Number(n.kind === "Control");
    stats.syntaxDepth = Math.max(stats.syntaxDepth, depth[i]);
    stats.structureDepth = Math.max(stats.structureDepth, structure[i]);
    stats.controlDepth = Math.max(stats.controlDepth, branch[i]);
    stats.controls += Number(n.kind === "Control");
    stats.closures += Number(n.kind === "Closure");
  }
  return stats;
}

type Stats = ReturnType<typeof measure>;
type Body = { path: string; line: number; name: string; scope: string; src: string; nodes: Node[] };
type Entry = Body & { stats: Stats };
type Row = { status: string; before?: Entry; after?: Entry; delta?: Record<string, number> };

// shortcut: rustc's debug format is unstable; check the fixture when changing nightly.
async function parse(path: string, source: string) {
  const chars = Array.from(source.replaceAll("\r\n", "\n"));
  const offsets = [0];
  chars.forEach((c, i) => {
    if (c === "\n") offsets.push(i + 1);
  });
  const ast =
    await $`rustc +nightly --edition 2024 -Zunpretty=ast-tree - < ${Buffer.from(source)}`.text();
  const items: {
    indent: number;
    a: number;
    b: number;
    line: number;
    kind: string;
    name: string;
    fn?: Body;
  }[] = [];
  const stack: { indent: number; id: number }[] = [];
  const functions: Body[] = [];
  for (const line of ast.split("\n")) {
    const s = line.trimStart(),
      i = line.length - s.length;
    while (items.length && items.at(-1)!.indent >= i) items.pop();
    while (stack.length && stack.at(-1)!.indent >= i) stack.pop();
    if (s === "Item {") {
      items.push({ indent: i, a: -1, b: -1, line: 0, kind: "", name: "" });
      continue;
    }
    const item = items.at(-1);
    if (!item) continue;
    const m = s.match(/^span: <anon>:(\d+):(\d+): (\d+):(\d+)/);
    const start = m ? offsets[+m[1] - 1] + Number(m[2]) - 1 : -1;
    const end = m ? offsets[+m[3] - 1] + Number(m[4]) - 1 : -1;
    if (i === item.indent + 4) {
      if (m) {
        item.line = +m[1];
        item.a = start;
        item.b = end;
      }
      if (s.startsWith("kind: ")) {
        item.kind = s.slice(6).split("(")[0];
        if (["Impl", "Mod", "Trait"].includes(item.kind)) {
          item.name = chars
            .slice(item.a, item.b)
            .join("")
            .split("{")[0]
            .replace(/^.*?\b(?:impl|mod|trait)\s*/s, "")
            .replace(/\s+/g, " ")
            .trim();
        }
      }
    }
    if (item.kind !== "Fn") continue;
    if (i === item.indent + 12) {
      if (s.startsWith("ident: ")) item.name = s.slice(7).replace(/#\d+,$/, "");
      if (s === "body: Some(") {
        const { name, a, b, line } = item;
        assert(name && a >= 0 && b > a && b <= chars.length, `Missing function span in ${path}`);
        const scope = items
          .slice(0, -1)
          .map((it) => it.name)
          .filter(Boolean)
          .join("::");
        const nodes = [
          { a: 0, b: b - a, k: "Fn", label: name + "()", p: -1, kind: "Function", compact: true },
        ];
        item.fn = { name, scope, path, line, src: chars.slice(a, b).join(""), nodes };
        functions.push(item.fn);
      }
    }
    if (!item.fn) continue;
    const nodes = item.fn.nodes,
      top = stack.at(-1);
    if (/^(?:\w+: )?(Expr|Stmt) \{$/.test(s)) {
      stack.push({ indent: i, id: nodes.length });
      nodes.push({
        p: top && top.indent > item.indent ? top.id : 0,
        a: -1,
        b: -1,
        k: "",
        label: "",
        kind: "",
        compact: false,
      });
      continue;
    }
    if (!top || top.indent < item.indent) continue;
    const n = nodes[top.id];
    if (i === top.indent + 4) {
      const kind = s.match(/^kind: (\w+)/);
      if (kind) n.k = kind[1];
      if (m) {
        n.a = start - item.a;
        n.b = end - item.a;
      }
    }
    if (n.k === "MethodCall" && !n.label && s.startsWith("ident: "))
      n.label = "." + s.slice(7).split("#")[0] + "()";
  }
  return functions.map((fn) => ({ ...fn, stats: measure(fn.nodes, Array.from(fn.src)) }));
}

async function snapshot(rev: string) {
  const paths = (await $`git ls-tree -r -z --name-only ${rev}`.text()).split("\0");
  const functions: Entry[] = [];
  for (const path of paths) {
    if (!path.endsWith(".rs") || path.startsWith("neohtop/")) continue;
    functions.push(...(await parse(path, await $`git show ${rev + ":" + path}`.text())));
  }
  assert(functions.length, `No Rust function bodies found at ${rev}`);
  return functions;
}

function compare(before: Entry[], after: Entry[]) {
  const key = (fn: Entry) => JSON.stringify([fn.path, fn.scope, fn.name]);
  const left = Object.groupBy(before, key),
    right = Object.groupBy(after, key);
  const rows: Row[] = [];
  for (const id of new Set([...Object.keys(right), ...Object.keys(left)])) {
    const a = left[id] ?? [],
      b = right[id] ?? [];
    if (a.length > 1 || b.length > 1) {
      for (const before of a) rows.push({ status: "ambiguous", before });
      for (const after of b) rows.push({ status: "ambiguous", after });
    } else if (!a.length) rows.push({ status: "added", after: b[0] });
    else if (!b.length) rows.push({ status: "removed", before: a[0] });
    else {
      const delta: Record<string, number> = {};
      for (const k of Object.keys(b[0].stats) as (keyof Stats)[])
        delta[k] = b[0].stats[k] - a[0].stats[k];
      const status = Object.values(delta).some(Boolean) ? "changed" : "unchanged";
      rows.push({ status, before: a[0], after: b[0], delta });
    }
  }
  return rows;
}
function summary({ path, scope, name, line, stats }: Entry) {
  return { path, scope, name, line, ...stats };
}
async function revision(ref: string) {
  return (await $`git rev-parse --verify --end-of-options ${ref + "^{commit}"}`.text()).trim();
}

const args = Bun.argv.slice(2),
  diff = args[0] === "--compare";
if (args[0] === "--self-check") {
  const source = `// fn fake() {}
    impl A { fn new<T>() { let _ = "🧭"; if true { loop { break; } } } }
    impl B { fn new() {} }
    mod tests { fn outer(){fn inner(){} inner()} }
    unsafe extern "C" { fn foreign(); }`;
  const found = await parse("src/demo.rs", source);
  assert.deepEqual(
    found.map((f) => [f.scope, f.name]),
    [
      ["A", "new"],
      ["B", "new"],
      ["tests", "outer"],
      ["tests::outer", "inner"],
    ],
  );
  assert.equal(found[0].stats.controlDepth, 2);
  const condition = found[0].nodes.find((n) => n.k === "If")!;
  assert.equal(
    Array.from(found[0].src).slice(condition.a, condition.b).join(""),
    "if true { loop { break; } }",
  );
  assert.equal(found[1].stats.nodes, 0);
  const after = await parse(
    "src/demo.rs",
    "impl A { fn new<T>() {} } impl B { fn new() {} } fn added() {}",
  );
  const rows = compare(found, after);
  assert.deepEqual(
    rows.map((r) => r.status),
    ["changed", "unchanged", "added", "removed", "removed"],
  );
  assert.equal(rows[0].delta?.controlDepth, -2);
  assert(compare([found[0], found[0]], after).filter((r) => r.status === "ambiguous").length === 3);
  process.exit(0);
}
assert(args.length <= (diff ? 3 : 1), "Usage: map.ts [revision] | --compare [base [head]]");
const rev = await revision((diff ? args[2] : args[0]) ?? "HEAD");
const base = diff
  ? (await $`git merge-base ${await revision(args[1] ?? "origin/main")} ${rev}`.text()).trim()
  : undefined;
const compiler = (await $`rustc +nightly --version`.text()).trim();
const functions = await snapshot(rev);
const rows: Row[] = base
  ? compare(base === rev ? functions : await snapshot(base), functions)
  : functions.map((after) => ({ after, status: "" }));
const changes = base
  ? rows
      .filter((row) => row.status !== "unchanged")
      .map(({ status, before, after, delta }) => ({
        status,
        before: before && summary(before),
        after: after && summary(after),
        delta,
      }))
  : undefined;
const out = import.meta.dir + "/../../target/ast-map";
const template = await Bun.file(import.meta.dir + "/page.html").text();
const payload = JSON.stringify({ rev, base, compiler, rows }).replaceAll("<", "\\u003c");
assert(template.includes("ATLAS_DATA"));
await Bun.write(
  out + "/index.html",
  template.replace("ATLAS_DATA", () => payload),
);
const report = { rev, base, compiler, functions: functions.map(summary), changes };
await Bun.write(out + "/summary.json", JSON.stringify(report, null, 2) + "\n");
console.log(`${base ? base + " → " : ""}${rev} · ${functions.length} functions`);
if (changes?.length === 0) console.log("No metric changes.");
else if (changes) {
  console.log("Metric deltas (after − before); blank cells are unpaired.");
  console.table(
    changes.map(({ status, before, after, delta }) => {
      const f = after ?? before!;
      return { status, path: f.path, scope: f.scope, name: f.name, ...delta };
    }),
  );
} else console.table(report.functions);
