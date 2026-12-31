import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { prepareProbe } from "../scroll/build";
import { prepare, renderScope } from "./scope";
import { interior, scheduler, scoped, summarize } from "./scope-client";
import { edges } from "./stacks";

const sample = (us: number, frames = ["main", "paint"], thread = "Main") => ({ at: us * 1000, frames, thread });
const anchors = [4_000_000, 12_100_000];
const markers = anchors.flatMap((t) =>
  Array.from({ length: 16 }, (_, i) => sample(t - 1_000_000 + 500 + i * 1000, ["probe::clock_anchor"])),
);
const trace = {
  cpu: [...markers, sample(5_003_000), sample(5_004_000, ["worker"], "Worker")],
  metal: [{ at: 5_004_000_000, ns: 21000, stage: "Fragment", buffer: "2" }],
};
function log(paused = false) {
  const lines = [
    "size 1160 740",
    "focus 1 1",
    "update 50000 10 5",
    ...anchors.map((t) => `anchor ${t} ${t + 16000}`),
  ];
  if (paused) lines.push("pause 4050000 true");
  else
    for (const t of [6_000_000, 9_000_000])
      lines.push(
        `collection ${t} ${t + 850}`,
        `capture ${t + 860}`,
        `snapshot ${t} ${t + 880}`,
        `update ${t + 950} 400 5`,
        `adopt ${t} ${t + 1050} ${t + 1200}`,
        `reorder ${t + 1100} ${t + 1150}`,
      );
  for (let i = 0; i < 62; i++) {
    const t = Math.min(11_480_000, 5_400_000 + i * 100_000);
    lines.push(
      `draw ${i} ${t + 5000} ${t / 1000 - 5000} 1 4000 3000 1000 500 100 200 50 10`,
      `position ${i} 0 ${i}`,
      `present ${i} ${t + 8000}`,
    );
    if (i) lines.push(`movement ${i}`);
  }
  return [
    ...lines,
    "first_row 6 6001800",
    "stage 6 Commit -6001500",
    "stage 6 Layout -6001600",
    "stage 6 Layout 6002100",
    "stage 6 Commit 6002500",
    "stage 6 Encode -6004500",
  ].join("\n");
}

test("one offset for CPU and Metal; recorded nested markers and unplaced GPU remain distinct", () => {
  const { scope, cpu, metal } = prepare(trace, log());
  expect(scope.uncertaintyUs).toBe(500);
  expect(metal[0].at).toBe(6004000000);
  const m = scope.moves.find((m) => m.seq === 6)!;
  expect(m.gpu).toBeNull();
  expect(m.refreshUs).toBe(8000);
  expect(m.spans.map((s) => s[0])).toEqual([
    "Capture",
    "Published",
    "Poll",
    "Redraw",
    "Adoption",
    "Reorder",
    "Commit",
    "Layout",
    "First row build",
    "After redraw · unknown",
    "Presented",
  ]);
  expect(scoped(cpu, [interior(m)], "Main")).toEqual([sample(6003000)]);
  expect(() => prepare(trace, log().replace("snapshot 6000000 6000880", "snapshot 6000000 6008000"))).toThrow(
    "publish",
  );
  expect(() => prepare({ ...trace, cpu: [sample(1)] }, log())).toThrow("anchors");
  expect(() => prepare(trace, log().replace("anchor 12100000 12116000", "anchor 12104000 12120000"))).toThrow("Uncertain clock");
});

test("snapshot paths require the submitted ID; skipped, discarded and earlier frames stay separate", () => {
  const raw = log().replace("present 5 5908000", "present 5 6002000") +
    "\nsubmitted 6 6000000\nstage 6 Submit -6004700\nstage 6 Submit 6004800\nskip 9000000";
  const { moves, skipped } = prepare(trace, raw).scope;
  expect(skipped).toEqual([9000000]);
  const linked = moves.find((m) => m.seq === 6)!;
  expect(linked.pathUs).toBe(8000);
  expect(linked.outstanding).toEqual([[5, 6002000]]);
  expect(linked.spans).toContainEqual(["Submit", 6004700, 6004800]);
  expect(moves.filter((m) => m.seq !== 6).every((m) => m.snapshot === null && m.refreshUs === null)).toBe(true);
  expect(prepare(trace, raw.replace("stage 6 Submit 6004800", "")).scope.moves.find((m) => m.seq === 6)?.pathUs).toBeNull();
  expect(() => prepare(trace, raw + "\nsubmitted 36 9000000")).toThrow("Ambiguous snapshot");
  expect(() => prepare(trace, raw.replace("submitted 6", "submitted 5"))).toThrow("Incomplete snapshot");
  const discarded = raw.replace("present 6 6008000", "present 6 0").replace("movement 6\n", "");
  expect(prepare(trace, discarded).scope.moves.every((m) => m.snapshot === null)).toBe(true);
});

test("legacy capture is tentative; paused control must have a pause and no refreshes", () => {
  const legacy = log().replace(/^(adopt|snapshot|reorder) .*$/gm, "");
  expect(prepare(trace, legacy).scope.moves.find((m) => m.refresh)?.spans[0][0]).toBe("Prior capture?");
  const paused = prepare(trace, log(true), true).scope.moves;
  expect(paused.some((m) => m.refresh || m.pathUs !== null)).toBe(false);
  expect(paused.some((m) => m.interval >= 25000 && m.snapshot === null)).toBe(true);
  expect(() => prepare(trace, log(true).replace("pause 4050000 true", ""), true)).toThrow("pause");
  expect(() => prepare(trace, log(true))).toThrow("sample count");
});

test("guard short redraws, exclude neighboring samples, count recursion once per stack", () => {
  const samples = [
    sample(1000),
    sample(2000, ["root", "foo", "foo"]),
    sample(3000, ["root", "foo", "bar"]),
    sample(4000),
  ];
  expect(scoped(samples, [interior({ end: 3000, redraw: 529 })], "")).toHaveLength(0);
  const { root, rank } = summarize(scoped(samples, [[2000000, 4000000]], ""));
  expect(root.children.get("root")?.children.get("foo")?.n).toBe(2);
  expect(rank.find((r) => r.name === "foo")).toEqual({
    name: "foo",
    self: 1,
    inclusive: 2,
    callers: new Map([["root", 2]]),
  });
});

test("main thread scheduler evidence clips boundaries and leaves missing time unknown", () => {
  const mainStates = [
    { at: 20, ns: 100, state: "Blocked" },
    { at: 120, ns: 4, state: "Runnable" },
    { at: 130, ns: 90, state: "Running" },
  ];
  const aligned = prepare({ ...trace, mainStates }, log());
  const offset = aligned.scope.clock!.offsetUs * 1000;
  expect(scheduler(aligned.mainStates, offset + 50, offset + 150)).toEqual(new Map([
    ["Blocked", 70], ["Runnable", 4], ["Running", 20], ["Unknown", 6],
  ]));
  expect(scheduler(prepare(trace).mainStates, 50, 150)).toBeNull();
  expect(scheduler(mainStates, 220, 300)).toBeNull();
  expect(() => prepare({ ...trace, mainStates: [...mainStates, mainStates[0]] })).toThrow("overlapping");
});

test("call graph counts distinct selected edges without changing outermost caller rankings", () => {
  const selected = scoped([
    sample(1, ["A", "leaf"]),
    sample(2, ["B", "leaf"]),
    sample(3, ["A", "leaf", "leaf", "leaf", "A", "leaf", "end"]),
    sample(4, ["excluded", "leaf"], "Worker"),
    sample(5, ["late", "leaf"]),
  ], [[1000, 5000]], "Main");
  expect(edges(selected, "leaf")).toEqual({
    incoming: [["A", 2], ["B", 1], ["leaf", 1]],
    outgoing: [["leaf", 1], ["A", 1], ["end", 1]],
  });
  expect(summarize(selected).rank.find((r) => r.name === "leaf")).toEqual({
    name: "leaf", self: 2, inclusive: 3, callers: new Map([["A", 2], ["B", 1]]),
  });
  expect(edges([sample(1, ["single"])], "single")).toEqual({ incoming: [], outgoing: [] });
  expect(edges([], "missing")).toEqual({ incoming: [], outgoing: [] });
});

test("offline CPU-only output escapes symbols; diagnostic patches apply to a temporary copy only", async () => {
  const dir = mkdtempSync(join(tmpdir(), "rtipp-scope-"));
  try {
    prepareProbe(dir, "default");
    const input = join(dir, "cpu.json"),
      raw = JSON.stringify({ cpu: [sample(1, ["</script><img>"])] });
    await Bun.write(input, raw);
    const html = await Bun.file(await renderScope([input])).text();
    expect(html).toContain("Refresh FlameScope");
    expect(html).not.toContain("</script><img>");
    expect(html).not.toContain("TRACE_JSON");
    const pair = await Bun.file(await renderScope([input, input])).text();
    expect(pair).toContain("Stack depth");
    expect(pair).not.toContain("</script><img>");
    expect(await Bun.file(input).text()).toBe(raw);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
