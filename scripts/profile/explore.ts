import { mkdirSync, mkdtempSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, join, relative, resolve } from "node:path";
import { parseArgs } from "node:util";
import { Invalid } from "./explorer/adapters";
import { buildReport } from "./explorer/evidence";
import { markdown } from "./explorer/markdown";
import { render } from "./explorer/view";

export async function explore(args: string[]) {
  const { values, positionals } = parseArgs({
    args,
    allowPositionals: true,
    options: { policy: { type: "string" }, out: { type: "string", default: "target/explorer" } },
  });
  if (!positionals.length || !values.out)
    throw new Invalid("Usage: performance:explore -- [--policy FILE] [--out DIR] RUN_DIR ...");
  const options = values.policy === undefined ? {} : await Bun.file(values.policy).json();
  const inputs = await Promise.all(
    positionals.map(async (dir) => ({
      id: basename(resolve(dir)),
      data: await Bun.file(join(dir, "comparison.json")).json(),
    })),
  );
  const report = buildReport(inputs, options);
  mkdirSync(values.out, { recursive: true });
  const root = realpathSync(values.out);
  for (const cohort of report.cohorts)
    for (const cell of cohort.cells)
      for (const link of cell.links) {
        const path = realpathSync(join(root, link.href.split("#")[0]));
        if (relative(root, path).startsWith("..") || !statSync(path).isFile())
          throw new Invalid("Evidence must be a local file inside the output directory");
      }
  // Replace directory entries rather than following existing output symlinks.
  const stage = mkdtempSync(join(root, ".explore-"));
  try {
    const files = {
      "decision.json": JSON.stringify(report, null, 2) + "\n",
      "decision.md": markdown(report),
      "performance.html": render(report),
    };
    for (const [name, content] of Object.entries(files)) writeFileSync(join(stage, name), content);
    for (const name of Object.keys(files)) renameSync(join(stage, name), join(root, name));
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
  return { report, output: join(values.out, "performance.html") };
}

if (import.meta.main) {
  try {
    const { report, output } = await explore(Bun.argv.slice(2));
    for (const e of report.excluded) console.warn(`Excluded ${e.input}: ${e.reason}`);
    for (const c of report.cohorts)
      console.log(`${c.id} (${c.runs.length} runs): ${c.recommendation.headline}`);
    console.log(output);
    if (!report.cohorts.length) process.exitCode = 1;
  } catch (error) {
    console.error(
      error instanceof Invalid
        ? error.message
        : "Check arguments, comparison.json files, policy JSON, local evidence and output permissions.",
    );
    process.exitCode = 1;
  }
}
