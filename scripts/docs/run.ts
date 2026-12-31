import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { check, page, type Pages } from "./markdown";

function git(...args: string[]) {
  const result = Bun.spawnSync(["git", ...args], { stderr: "inherit" });
  assert(result.success, `git ${args[0]} failed`);
  return result.stdout.toString();
}

const [task, revision] = Bun.argv.slice(2);
const paths = new Set(git("ls-files", "--cached", "--others", "--exclude-standard", "-z")
  .split("\0").filter(path => path && existsSync(path)));
const docs = (path: string) => path.startsWith("docs/") && path.endsWith(".md");
const current: Pages = new Map();
for (const path of paths) {
  if (docs(path) || (task === "check" && /^[^/]+\.md$/.test(path))) current.set(path, page(readFileSync(path, "utf8")));
}

function totals(pages: Pages) {
  const total = { pages: pages.size, lines: 0, words: 0, prose: 0, sentences: 0, long: 0, archiveWords: 0 };
  for (const [path, { counts }] of pages) {
    for (const key of ["lines", "words", "prose", "sentences", "long"] as const) total[key] += counts[key];
    if (path.startsWith("docs/archive/")) total.archiveWords += counts.words;
  }
  return { ...total, mean: +(total.prose / (total.sentences || 1)).toFixed(1),
    longPct: +(100 * total.long / (total.sentences || 1)).toFixed(1), minutes: +(total.prose / 200).toFixed(1) };
}

if (task === "check") {
  for (const path of paths) {
    const parts = path.split("/");
    for (let i = 1; i < parts.length; i++) paths.add(parts.slice(0, i).join("/") + "/");
  }
  const { errors, warnings } = check(current, paths);
  for (const message of warnings) console.warn("Review:", message);
  for (const message of errors) console.error("Error:", message);
  console.log(`${current.size} pages · ${errors.length} errors · ${warnings.length} review items`);
  if (errors.length) process.exitCode = 1;
} else if (task === "metrics") {
  console.table([...current].map(([path, doc]) => ({ path, ...doc.counts })));
  console.table([totals(current)]);
} else {
  assert(task === "compare" && revision && Bun.argv.length === 4, "Usage: mise run docs:compare -- <revision>");
  const base = git("rev-parse", "--verify", "--end-of-options", `${revision}^{commit}`).trim();
  const original: Pages = new Map();
  for (const path of git("ls-tree", "-rz", "--name-only", base, "docs").split("\0").filter(docs)) {
    original.set(path, page(git("show", `${base}:${path}`)));
  }
  console.log(`${base} → working tree · docs/**/*.md`);
  const changes = [];
  for (const path of new Set([...original.keys(), ...current.keys()])) {
    const a = original.get(path)?.counts, b = current.get(path)?.counts;
    if (!a || !b || a.words !== b.words || a.prose !== b.prose) changes.push({ path, before: a?.words ?? 0,
      after: b?.words ?? 0, saved: (a?.words ?? 0) - (b?.words ?? 0), proseSaved: (a?.prose ?? 0) - (b?.prose ?? 0) });
  }
  if (changes.length) console.table(changes);
  const a = totals(original), b = totals(current);
  console.table([{ version: "before", ...a }, { version: "after", ...b }]);
  for (const key of ["words", "prose"] as const) {
    const saved = a[key] - b[key];
    console.log(`${key} saved: ${saved} (${a[key] ? (100 * saved / a[key]).toFixed(1) + "%" : "no baseline"})`);
  }
}
