import assert from "node:assert/strict";
import { read } from "./usage";

// Read bounds only. A window above the app can invalidate a run even when rtipp has focus.
function visible(pid: number) {
  const result = read(
    "osascript",
    "-l",
    "JavaScript",
    "-e",
    `
    ObjC.import('CoreGraphics'); ObjC.import('AppKit');
    const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(${pid});
    const windows = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(17, 0)));
    const index = windows.findIndex(w => w.kCGWindowOwnerPID === ${pid} && w.kCGWindowLayer === 0);
    const b = index < 0 ? null : windows[index].kCGWindowBounds;
    const covered = b && windows.slice(0, index).some(w => {
      const a = w.kCGWindowBounds;
      return w.kCGWindowLayer < 2147483630 && w.kCGWindowAlpha > 0 &&
        a.X < b.X+b.Width && a.Y < b.Y+b.Height && a.X+a.Width > b.X && a.Y+a.Height > b.Y;
    });
    const p = $.NSEvent.mouseLocation;
    const y = $.NSScreen.screens.firstObject.frame.size.height - p.y;
    const hover = b && p.x >= b.X && p.x < b.X+b.Width && y >= b.Y && y < b.Y+b.Height;
    JSON.stringify(app.active && !covered && !hover ? b : null)`,
  );
  return result ? JSON.parse(result) : null;
}

export async function foreground(binary: string) {
  const pid = Number(read("pgrep", "-x", "rtipp"));
  assert(Number.isSafeInteger(pid) && pid > 1, "Open exactly one rtipp window");
  assert.equal(read("ps", "-p", String(pid), "-o", "comm="), binary, "Expected the local app bundle");
  assert(read("lsof", "-a", "-p", String(pid), "-d", "txt", "-Fi", binary), "Reopen the rebuilt bundle");
  const start = () => read("ps", "-p", String(pid), "-o", "lstart=");
  const launched = start();
  assert(launched);
  console.error("Focus the uncovered 1160×740 window and move the pointer outside it within 30 seconds.");
  for (let i = 0; i < 30; i++) {
    const bounds = visible(pid);
    if (bounds?.Width === 1160 && bounds.Height === 740) {
      const check = () => {
        assert.equal(start(), launched, "App restarted");
        assert.equal(
          read("pgrep", "-x", "rtipp|rtipp-scroll|rtipp-performance|rustc|cargo"),
          String(pid),
          "Competing instance or build",
        );
        assert.deepEqual(visible(pid), bounds, "Window moved, covered, inactive or hovered");
      };
      return { pid, bounds, check };
    }
    await Bun.sleep(1000);
  }
  throw Error("No eligible foreground window");
}
