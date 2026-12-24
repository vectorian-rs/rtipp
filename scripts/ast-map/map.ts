import { $ } from "bun";
import assert from "node:assert/strict";
const ref = Bun.argv[2] ?? "HEAD";
const rev = (await $`git rev-parse --verify --end-of-options ${ref + "^{commit}"}`.text()).trim();
const compiler = (await $`rustc +nightly --version`.text()).trim();
const out = import.meta.dir + "/../../target/ast-map";
const result = [];
function category(k: string) {
  if (k === "Fn") return "Function";
  if (["If", "Match", "ForLoop", "Loop", "While"].includes(k)) return "Control";
  if (k === "Closure") return "Closure";
  if (["MethodCall", "Call", "MacCall"].includes(k)) return "Call";
  if (["Assign", "AssignOp", "Let", "Local"].includes(k)) return "Binding";
  return "Other";
}
// shortcut: read selected functions from rustc debug output; use a parser before expanding coverage.
for (const [file, names] of [
  ["view", ["reorder", "search_field", "window", "filter"]],
  ["main", ["poll", "setup"]],
  ["sample", ["capture"]],
] as const) {
  const path = `src/${file}.rs`,
    lines = (await $`git show ${rev + ":" + path}`.text()).split("\n");
  for (const name of names) {
    const start = lines.findIndex((l) => l.includes(`fn ${name}(`));
    assert(start >= 0);
    const end = lines.indexOf(lines[start].match(/^ */)![0] + "}", start + 1);
    assert(end > start);
    const src = lines.slice(start, end + 1).join("\n");
    const chars = Array.from(src);
    const offsets = [0];
    chars.forEach((c, i) => {
      if (c === "\n") offsets.push(i + 1);
    });
    const ast =
      await $`rustc +nightly --edition 2024 -Zunpretty=ast-tree - < ${Buffer.from(src)}`.text();
    const nodes = [
        {
          a: 0,
          b: chars.length,
          k: "Fn",
          label: name + "()",
          p: -1,
          kind: "Function",
          compact: true,
        },
      ],
      stack: { i: number; id: number }[] = [];
    for (const line of ast.split("\n")) {
      const s = line.trimStart(),
        i = line.length - s.length;
      if (!s) continue;
      while (stack.length && stack.at(-1).i >= i) stack.pop();
      const top = stack.at(-1);
      if (/^(?:\w+: )?(Expr|Stmt) \{$/.test(s)) {
        stack.push({ i, id: nodes.length });
        nodes.push({ p: top?.id ?? 0, a: -1, b: -1, k: "", label: "", kind: "", compact: false });
        continue;
      }
      if (!top) continue;
      const n = nodes[top.id];
      if (i === top.i + 4) {
        const kind = s.match(/^kind: (\w+)/);
        if (kind) n.k = kind[1];
        const m = s.match(/^span: <anon>:(\d+):(\d+): (\d+):(\d+)/);
        if (m) {
          n.a = offsets[+m[1] - 1] + Number(m[2]) - 1;
          n.b = offsets[+m[3] - 1] + Number(m[4]) - 1;
        }
      }
      if (n.k === "MethodCall" && !n.label && s.startsWith("ident: "))
        n.label = "." + s.slice(7).split("#")[0] + "()";
    }
    assert(nodes.length > 1, `No statements or expressions found in ${name}`);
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
        p = nodes[n.p],
        raw = chars.slice(n.a, n.b).join("").replace(/\s+/g, " ");
      assert(n.k && n.a >= p.a && n.b <= p.b && n.a < n.b, JSON.stringify([n, p]));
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
    result.push({ name, path, line: start + 1, src, nodes, stats });
  }
}
const template = await Bun.file(import.meta.dir + "/page.html").text();
const functions = result.map(({ name, path, line, stats }) => ({ path, line, name, ...stats }));
const payload = JSON.stringify({ rev, compiler, functions: result }).replaceAll("<", "\\u003c");
assert(template.includes("ATLAS_DATA"));
await Bun.write(
  out + "/index.html",
  template.replace("ATLAS_DATA", () => payload),
);
await Bun.write(
  out + "/summary.json",
  JSON.stringify({ rev, compiler, functions }, null, 2) + "\n",
);
console.table(functions);
