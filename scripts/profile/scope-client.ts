import { edges } from "./stacks";
import type { Recording } from "./scope";
import type { Sample, StateSpan } from "./native";

type Move = Recording["scope"]["moves"][number];
type Node = { n: number; children: Map<string, Node>; example: number };
export function summarize(samples: Sample[]) {
  const rank = new Map<string, { name: string; self: number; inclusive: number; callers: Map<string, number> }>();
  const root: Node = { n: samples.length, children: new Map(), example: 0 };
  samples.forEach(({ frames }, i) => {
    let node = root;
    const seen = new Set<string>();
    frames.forEach((name, j) => {
      const r = rank.get(name) ?? { name, self: 0, inclusive: 0, callers: new Map() };
      if (j === frames.length - 1) r.self++;
      if (!seen.has(name)) {
        seen.add(name);
        r.inclusive++;
        const parent = frames[j - 1] ?? "[root]";
        r.callers.set(parent, (r.callers.get(parent) ?? 0) + 1);
      }
      rank.set(name, r);
      if (!node.children.has(name)) node.children.set(name, { n: 0, children: new Map(), example: i });
      node = node.children.get(name)!;
      node.n++;
    });
  });
  return { root, rank: [...rank.values()] };
}

export function scoped(cpu: Sample[], windows: number[][], thread: string) {
  let i = 0;
  return cpu.filter((s) => {
    while (i < windows.length && s.at >= windows[i][1]) i++;
    return i < windows.length && s.at >= windows[i][0] && (!thread || s.thread === thread);
  });
}
// Clip to the selected wall interval. Unrecorded time is not a wait.
export function scheduler(states: StateSpan[], start: number, end: number) {
  const totals = new Map<string, number>();
  let missing = end - start;
  for (const { at, ns, state } of states) {
    if (at >= end) break;
    const overlap = Math.min(end, at + ns) - Math.max(start, at);
    if (overlap <= 0) continue;
    totals.set(state, (totals.get(state) ?? 0) + overlap);
    missing -= overlap;
  }
  if (!totals.size) return null;
  if (missing > 0) totals.set("Unknown", (totals.get("Unknown") ?? 0) + missing);
  return totals;
}

export function interior(m: Pick<Move, "end" | "redraw">) {
  return [(m.end - m.redraw + 1000) * 1000, (m.end - 1000) * 1000 + 1];
}

// The classic script in timeline.html owns the shared raw stack and Metal viewer.
declare const data: Recording,
  short: (name: string) => string,
  inspectWindow: (start: number, end: number) => void;
declare let selected: number;
declare function show(): void;
declare function draw(): void;
function explorer({ cpu, metal, mainStates, scope, provenance: p }: Recording) {
  const { moves, clock, collections, uncertaintyUs } = scope;
  const el = (id: string) => document.getElementById(id)!;
  const input = (id: string) => el(id) as HTMLInputElement;
  const select = (id: string) => el(id) as HTMLSelectElement;
  const thread = select("thread"),
    basis = select("basis");
  const ms = (us: number | null) => (us == null ? "—" : (us / 1000).toFixed(3));
  const text = (tag: string, s: string) => Object.assign(document.createElement(tag), { textContent: s });
  function button(label: string, fn: () => void) {
    const b = text("button", label);
    b.onclick = fn;
    return b;
  }
  function row(id: string, values: (string | number | HTMLElement)[], header = false) {
    const tr = document.createElement("tr");
    for (const v of values) {
      const td = document.createElement(header ? "th" : "td");
      td.append(v instanceof HTMLElement ? v : String(v));
      tr.append(td);
    }
    el(id).append(tr);
  }
  el("origin").textContent = [
    p.source,
    p.settings?.mode,
    p.settings?.revision.slice(0, 9),
    p.settings?.dirty ? "dirty" : "",
    clock ? `Probe clock · anchor half-spread ${ms(uncertaintyUs)} ms · 1 ms redraw guard` : "Trace clock only",
    metal.length ? "Metal intervals" : "No timed GPU intervals",
  ]
    .filter(Boolean)
    .join(" · ");
  el("provenance").textContent =
    "Source times preserved on disk. Probe time = trace time + offset. Anchor spread estimates disagreement, not an error bound. Outside the anchors alignment is extrapolated. No command-buffer → frame identity inferred.\n" +
    JSON.stringify({ ...p, clock }, null, 2);
  const finish = metal.reduce((t, m) => Math.max(t, m.at + m.ns), cpu.at(-1)!.at + 1e6);
  for (const name of new Set(cpu.map((s) => s.thread))) thread.add(new Option(name, name));
  let windows = [[0, finish]],
    context = windows[0],
    label = "Whole trace";
  function canvas(id: string, height: number) {
    const c = el(id) as HTMLCanvasElement;
    c.width = 1200;
    c.height = height;
    return c.getContext("2d")!;
  }
  let redrawHeat = () => {};
  function heatmap() {
    const aligned = basis.selectedIndex === 1,
      bin = aligned ? 1e6 : 1e7;
    const origins = aligned
      ? collections.map(([a]) => a * 1000 - 1e7)
      : Array.from({ length: Math.ceil(finish / 1e9) }, (_, i) => i * 1e9);
    const counts = origins.map(() => Array(100).fill(0));
    for (const s of cpu) {
      if (thread.value && thread.value !== s.thread) continue;
      const i = aligned ? origins.findIndex((t) => t <= s.at && t + 100 * bin > s.at) : Math.floor(s.at / 1e9);
      if (i >= 0) counts[i][Math.floor((s.at - origins[i]) / bin)]++;
    }
    const max = Math.max(1, ...counts.map((r) => Math.max(...r)));
    const ctx = canvas("heat", origins.length * 19),
      c = ctx.canvas;
    el("heatinfo").textContent =
      `Brighter = more samples · scale 0–${max} · ${aligned ? "−10 to +90 ms from capture" : "0–1000 ms per row"}`;
    redrawHeat = () => {
      ctx.clearRect(0, 0, c.width, c.height);
      ctx.font = "15px monospace";
      origins.forEach((t, i) => {
        ctx.fillStyle = "#bad2e7";
        ctx.fillText(aligned ? `${((t + 1e7) / 1e9).toFixed(4)} s` : `${i} s`, 4, i * 19 + 15);
        counts[i].forEach((n, j) => {
          const at = t + j * bin,
            x = 100 + j * 11,
            y = i * 19;
          ctx.fillStyle = n ? `hsl(171 68% ${20 + (55 * n) / max}%)` : "#233449";
          ctx.fillRect(x, y, 10, 17);
          if (windows.some(([a, b]) => b > a && a < at + bin && b > at)) {
            ctx.strokeStyle = "#ffb663";
            ctx.strokeRect(x, y, 10, 17);
          }
        });
      });
    };
    redrawHeat();
    const cell = (e: PointerEvent) => {
      const box = c.getBoundingClientRect();
      const i = Math.max(
        0,
        Math.min(origins.length - 1, Math.floor(((e.clientY - box.top) / box.height) * origins.length)),
      );
      const j = Math.max(0, Math.min(99, Math.floor((((e.clientX - box.left) / box.width) * 1200 - 100) / 11)));
      return { i, j, at: origins[i] + j * bin };
    };
    let begin: ReturnType<typeof cell> | undefined;
    c.onpointerdown = (e) => {
      begin = cell(e);
      c.setPointerCapture(e.pointerId);
    };
    c.onpointermove = (e) => {
      const { i, j, at } = cell(e);
      c.title = `${at / 1e6} ms · ${counts[i][j]} samples`;
      if (begin) {
        redrawHeat();
        ctx.strokeStyle = "white";
        ctx.strokeRect(100 + 11 * j, i * 19, 10, 17);
      }
    };
    c.onpointerup = (e) => {
      if (!begin) return;
      const { at, i } = cell(e);
      if (!aligned || i === begin.i) range(Math.min(begin.at, at), Math.max(begin.at, at) + bin);
      else el("scopeCount").textContent = "Select within one capture row; rows are not contiguous.";
      begin = undefined;
    };
  }
  function range(a: number, b: number) {
    if (!Number.isFinite(a + b) || a >= b) {
      el("scopeCount").textContent = "Choose a finite increasing range";
      return;
    }
    windows = [[a, b]];
    context = windows[0];
    label = "Custom range";
    render();
  }
  function render() {
    redrawHeat();
    const samples = scoped(cpu, windows, thread.value),
      { root, rank } = summarize(samples);
    const count = el("scopeCount");
    count.className = samples.length < 30 ? "warn" : "";
    count.textContent = `${label} · ${thread.value || "all threads"} · ${samples.length} running samples${samples.length < 30 ? " · WEAK (<30; heuristic)" : ""}${!samples.length ? " · no stack attribution" : ""}`;
    const [a, b] = context;
    input("startMs").value = String(a / 1e6);
    input("stopMs").value = String(b / 1e6);
    inspectWindow(a, b);
    const flame = el("flame");
    flame.replaceChildren();
    function branch(parent: Node, x: number, depth: number) {
      for (const [name, node] of parent.children) {
        const w = (node.n / root.n) * 100;
        const b = button(short(name), () => {
          const sample = samples[node.example];
          inspectWindow(sample.at - 2e6, sample.at + 2e6);
          selected = cpu.indexOf(sample);
          show();
          draw();
          el("title").scrollIntoView({ block: "nearest" });
        });
        b.title = `${node.n} × ${name}`;
        b.style.cssText = `left:${x}%;top:${depth * 21}px;width:${w}%;background:hsl(${18 + (name.length % 34)} 85% ${65 + (depth % 5) * 4}%)`;
        flame.append(b);
        branch(node, x, depth + 1);
        x += w;
      }
    }
    branch(root, 0, 0);
    flame.style.height = "290px";
    flame.scrollTop = 0;
    function ranks() {
      const key = select("sort").selectedIndex ? "inclusive" : "self";
      el("rank").replaceChildren();
      row("rank", ["Function / outermost caller", "Self", "Incl."], true);
      for (const r of rank.sort((a, b) => b[key] - a[key])) {
        const d = document.createElement("details");
        d.title = r.name;
        d.append(text("summary", short(r.name)));
        d.ontoggle = () => {
          if (d.open && d.children.length === 1) {
            d.append(text("pre", r.name));
            const { incoming, outgoing } = edges(samples, r.name);
            d.append(text("strong", "Call graph · samples"));
            for (const [f, n] of incoming) d.append(text("pre", `${n} × ${f} → here`));
            for (const [f, n] of outgoing) d.append(text("pre", `${n} × here → ${f}`));
            if (!incoming.length && !outgoing.length) d.append(text("pre", "No adjacent frames"));
            d.append(text("strong", "Outermost callers"));
            for (const [f, n] of [...r.callers].sort((a, b) => b[1] - a[1])) d.append(text("pre", `${n} × ${f}`));
          }
        };
        row("rank", [d, r.self, r.inclusive]);
      }
    }
    select("sort").onchange = ranks;
    ranks();
  }
  basis.disabled = !collections.length;
  basis.onchange = heatmap;
  thread.onchange = () => {
    heatmap();
    render();
  };
  el("apply").onclick = () => range(input("startMs").valueAsNumber * 1e6, input("stopMs").valueAsNumber * 1e6);
  el("whole").onclick = () => {
    thread.value = "";
    basis.selectedIndex = 0;
    heatmap();
    range(0, finish);
  };
  el("motion").hidden = !moves.length;
  if (!clock) {
    heatmap();
    render();
    return;
  }
  const normal = moves.filter((m) => m.interval <= 12500),
    late = moves.filter((m) => m.interval >= 25000),
    refresh = moves.filter((m) => m.refresh);
  const peak = Math.max(...moves.map((m) => m.interval));
  const frames = select("frames");
  for (const m of moves) frames.add(new Option("#" + m.seq + " · " + ms(m.interval) + " ms"));
  frames.onchange = () => frame(moves[frames.selectedIndex]);
  const chart = canvas("intervals", 90),
    c = chart.canvas;
  const at = (x: number) => moves[Math.min(moves.length - 1, Math.floor((x / c.clientWidth) * moves.length))];
  c.onclick = (e) => frame(at(e.offsetX));
  c.onmousemove = (e) => {
    const m = at(e.offsetX);
    c.title = `#${m.seq} · ${ms(m.interval)} ms · ${m.refresh ? "update" : "no update"}`;
  };
  el("scale").textContent =
    `${moves.length} movements · 0–${ms(peak)} ms · amber ≥25 ms (not scanout counters) · white = context frame`;
  function frame(m: Move, group = [m], name = `#${m.seq}`) {
    frames.selectedIndex = moves.indexOf(m);
    const i = frames.selectedIndex;
    el("adjacent").replaceChildren();
    row("adjacent", ["Frame", "Interval", "Redraw", "GPU", "End → present"], true);
    for (const f of moves.slice(Math.max(0, i - 2), i + 3)) {
      const jump = button("#" + f.seq, () => frame(f));
      jump.classList.toggle("on", f === m);
      row("adjacent", [jump, ms(f.interval), ms(f.redraw), ms(f.gpu), ms(f.at - f.end)]);
    }
    const start = m.end - m.redraw;
    chart.clearRect(0, 0, c.width, c.height);
    moves.forEach((f, i) => {
      chart.fillStyle = f === m ? "white" : f.interval >= 25000 ? "#ffa959" : "#53bcae";
      chart.fillRect(
        (i * c.width) / moves.length,
        90,
        Math.max(1, c.width / moves.length),
        (-88 * f.interval) / peak,
      );
    });
    el("sequence").textContent =
      `#${m.seq} · ${ms(m.interval)} ms · ${m.refresh ? "update associated" : "no update"} · ${m.rows} builds`;
    const total = (us: number) => us ? ms(us) : "0*";
    el("numbers").textContent =
      `Redraw ${ms(m.redraw)} · commit ${total(m.commit)} · layout ${total(m.layout)} · text ${total(m.text)} · paint ${total(m.paint)} · acquire ${total(m.acquire)} · image wait ${ms(m.image)} · GPU ${ms(m.gpu)} · end → present ${ms(m.at - m.end)} ms`;
    const states = scheduler(mainStates, m.end * 1000, m.at * 1000);
    el("scheduler").textContent = "Main thread · redraw end → presentation · " + (states
      ? [...states].map(([state, ns]) => state + " " + ms(ns / 1000) + " ms").join(" · ") +
        " · anchor half-spread " + ms(uncertaintyUs) + " ms. Overlap, not cause."
      : "scheduler durations unknown");
    el("path").replaceChildren();
    const source = m.snapshot === null ? (scope.linked ? "No snapshot link" : "Legacy · timing only")
      : "Snapshot " + m.snapshot + " → #" + m.seq + (m.pathUs === null ? " · incomplete" : " · " + ms(m.pathUs) + " ms");
    row("path", [source, "Start", "ms", "Elapsed"], true);
    const left = Math.min(...m.spans.map((s) => s[1])),
      right = Math.max(...m.spans.map((s) => s[2]));
    for (const [title, a, b] of m.spans) {
      const rail = text("div", "");
      rail.className = "rail";
      const bar = text("i", "");
      bar.style.marginLeft = `${(100 * (a - left)) / (right - left)}%`;
      bar.style.width = `${(100 * (b - a)) / (right - left)}%`;
      rail.append(bar);
      row("path", [title, ms(a - start), a === b ? "•" : ms(b - a), rail]);
    }
    windows = group.map(interior);
    context = [Math.min(left, m.at - m.interval, start - 2000) * 1000, (m.at + 1000) * 1000];
    frameContext = context;
    label = `${name} · guarded redraws (${group.length} frames${group.length < 5 ? ", small group" : ""}; ${windows.filter(([a, b]) => b <= a).length} too short) · range fields = #${m.seq} context`;
    thread.value = clock!.thread;
    basis.selectedIndex = m.refresh && collections.length ? 1 : 0;
    heatmap();
    render();
  }
  const out = el("outliers");
  for (const m of late) out.append(button(`#${m.seq} · ${ms(m.interval)} ms`, () => frame(m)));
  let frameContext = context;
  out.append(
    button("Full frame context", () => {
      thread.value = "";
      heatmap();
      range(frameContext[0], frameContext[1]);
    }),
  );
  if (scope.skipped.length) out.append(text("div", "Superseded snapshots · " + scope.skipped.join(", ")));
  for (const m of moves) if (m.snapshot !== null)
    out.append(button("Snapshot " + m.snapshot + " → #" + m.seq + " · " + ms(m.pathUs) + " ms", () => frame(m)));
  const chain = refresh.filter((m) => m.refreshUs != null).sort((a, b) => a.refreshUs! - b.refreshUs!);
  if (chain.length) {
    const n = chain.length,
      mid = chain[(n - 1) >> 1],
      max = chain[n - 1];
    const line = text(
      "div",
      "Capture → present (association, n=" +
        n +
        ", median " +
        ms((mid.refreshUs! + chain[n >> 1].refreshUs!) / 2) +
        " ms) ",
    );
    for (const [name, m] of [
      ["Lower middle", mid],
      ["Slowest", max],
    ] as const)
      line.append(button(name + " #" + m.seq + " · " + ms(m.refreshUs) + " ms", () => frame(m)));
    out.append(line);
  }
  row("groups", ["Guarded redraws", "n", "Median gap ms", "Median draw ms", "Cases"], true);
  for (const [name, group] of [
    ["Normal ≤12.5", normal],
    ["Long ≥25", late],
    ["Update", refresh],
    ["No update", moves.filter((m) => !m.refresh)],
  ] as const) {
    if (!group.length) {
      row("groups", [name, 0, "—", "—", "—"]);
      continue;
    }
    const sorted = [...group].sort((a, b) => a.redraw - b.redraw),
      middle = sorted[(sorted.length - 1) >> 1],
      slow = sorted.at(-1)!;
    const median = (values: number[]) => {
      const n = values.length;
      return ms((values[(n - 1) >> 1] + values[n >> 1]) / 2);
    };
    const choices = text("div", "");
    choices.append(
      button("Mid", () => frame(middle)),
      button("Max", () => frame(slow)),
    );
    row("groups", [
      button(name, () => frame(middle, group, name)),
      group.length,
      median(group.map((m) => m.interval).sort((a, b) => a - b)),
      median(sorted.map((m) => m.redraw)),
      choices,
    ]);
  }
  el("groups").after(
    text("small", "Group = pooled stacks. Mid / Max = lower middle / slowest by redraw, not end-to-end refresh."),
  );
  frame(moves.find((m) => m.interval === peak)!);
}
if (typeof document !== "undefined") explorer(data);
