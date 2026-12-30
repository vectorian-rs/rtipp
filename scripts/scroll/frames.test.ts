import { expect, test } from "bun:test";
import { align, evidence } from "./frames";

const raw = [
  "focus 1 1",
  ...[1, 10, 18, 26, 34, 42, 100, 110, 176].map((ms, seq) => {
    const t = ms * 1000;
    const y = seq === 7 ? 5 : seq;
    return `draw ${seq} ${t - 100} ${y} 0 3100 800 0 0 0 10 0 15
position ${seq} 0 ${y}
damage ${seq} 0 ${seq}
period ${seq} 8333 8333
present ${seq} ${seq === 6 ? 0 : t}${seq && seq !== 6 && seq !== 7 ? `\nmovement ${seq}` : ""}`;
  }),
  "publish 176000 36 6 166000",
  "label 177000 36 FPS",
].join("\n");

test("motion bounds the window; stationary presentations count but discards do not", () => {
  const r = evidence(raw, false);
  expect(r.publications[0].gaps).toEqual([8000, 8000, 8000, 8000, 68000, 66000]);
  expect(r.publications[0].presentations).toBe(7);
  expect(() => evidence(raw.replace("36 6", "30 6"), false)).toThrow("FPS calculation");
  expect(r.moves.at(-1)?.interval).toBe(66000);
  expect(r.moves.at(-1)?.movementGap).toBe(134000);
  expect(r.partialWhole).toEqual([0, 8]);
  expect(r.discarded).toBe(1);
  expect(r.timesUs.image).toBeNull();
  expect(r.timesUs.acquire?.p95).toBe(15);
  expect(() => evidence(raw.replace("movement 2", "movement 6"), false)).toThrow("mismatch");
  expect(() => evidence(raw.replace("166000", "200000"), false)).toThrow("window mismatch");
});

test("discarded frames defer the refresh association, stationary presentations consume it", () => {
  const r = evidence(raw + "\nupdate 12000 50 700\nupdate 96000 50 700", false);
  expect(r.moves.filter((m) => m.refresh).map((m) => m.seq)).toEqual([2]);
});

test("separate time between draws from input dispatch and redraw work", () => {
  const r = evidence(raw + "\ninput 5000 2000\ninput 13000", false);
  expect(r.moves[0].betweenDraws).toBe(5900);
  expect(r.moves[0].inputToDispatch).toBe(3000);
  expect(r.moves[0].dispatchToRedraw).toBe(1800);
  expect(r.moves[1].inputToDispatch).toBeNull();
  expect(r.moves[2].dispatchToRedraw).toBeNull();
});

test("only samples within the aligned redraw on the anchor thread count", () => {
  const markers = [-100000, 500000].flatMap((t) =>
    Array.from(
      { length: 16 },
      (_, i) => ({ at: (t + 200000 + i * 1000 + 500) * 1000, thread: "Main", frames: ["probe::clock_anchor"] }),
    )
  );
  const sample = { at: 374000000, thread: "Main", frames: ["paint"] };
  const r = evidence(raw + "\nanchor -100000 -84000\nanchor 500000 516000", false, [...markers, sample, {
    ...sample,
    thread: "worker",
  }, { ...sample, at: 375800000 }]);
  expect(r.late.stacks?.self).toEqual([["paint", 1]]);
  expect(r.normal.stacks).toBeNull();
  expect(() => align([], [])).toThrow("Missing sampled");
  expect(() => align([[-100000, -84000], [504000, 520000]], markers)).toThrow("Uncertain");
});
