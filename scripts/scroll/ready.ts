import assert from "node:assert/strict";
import { power, read } from "../usage";

export function ready() {
  const session = read("ioreg", "-n", "Root", "-d1", "-a");
  assert(session && !/CGSSessionScreenIsLocked<\/key>\s*<true\/>/.test(session), "Unlock the screen");
  assert(
    !read("pgrep", "-x", "rtipp|rtipp-scroll|rtipp-performance|cargo|rustc"),
    "Quit rtipp and finish builds first",
  );
  const screen = read(
    "osascript",
    "-l",
    "JavaScript",
    "-e",
    "ObjC.import('AppKit'); const s=$.NSScreen.mainScreen; [s.backingScaleFactor,s.maximumFramesPerSecond].join(',')",
  );
  assert(screen);
  const supply = power();
  assert(supply.powerSource === "AC Power" && supply.lowPowerMode === 0, "Use AC with Low Power Mode off");
  return { ...supply, screen };
}
