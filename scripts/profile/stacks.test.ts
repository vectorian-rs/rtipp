import { expect, test } from "bun:test";
import { stacks, summarize } from "./stacks";

const raw = `Call graph:
    12 Thread_40 DispatchQueue_1: com.apple.main-thread
    + 12 start  (in dyld) + 1
    +   10 draw  (in rtipp) + 2
    +   ! 6 paint  (in rtipp) + 3
    +   ! 2 paint  (in rtipp) + 4
    +   2 mach_msg2_trap  (in libsystem_kernel.dylib)
    5 Thread_41
      5 sample  (in rtipp)
Total number in stack
Binary Images:`;

test("wall stacks preserve self samples, aggregate equal branches and separate waits", () => {
  const r = summarize(stacks(raw));
  expect([r.total, r.shown]).toEqual([17,15]);
  expect(r.paths).toEqual([["main;start;draw;paint",8],["background;sample",5],["main;start;draw",2]]);
  expect(r.excludedWaitLeaves).toEqual([["mach_msg2_trap",2]]);
});

test("inconsistent or incomplete captures are not profiles", () => {
  expect(() => stacks(raw.replace("6 paint", "16 paint"))).toThrow();
  expect(() => stacks(raw.split("Binary Images:")[0])).toThrow();
});
