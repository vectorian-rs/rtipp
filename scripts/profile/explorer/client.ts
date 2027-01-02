import type { Cell, Cohort, DecisionReport, Recommendation } from "./model";
import type { charts } from "./charts";

// Embedded by view.ts. Only numeric positions from the fragment can address report data.
export function client(report: DecisionReport, ui: ReturnType<typeof charts>) {
  const { esc, name, get, signed, pct, delta, spread, arms, unique } = ui;
  const main = document.querySelector("main")!;
  const dialog = document.querySelector("dialog")!;
  const memoryKeys = ["retained", "peak", "bytes"];
  const cohorts = report.cohorts;
  const exclusions = report.excluded.length ? `<details ${cohorts.length ? "" : "open"}><summary>Excluded inputs (${report.excluded.length})</summary><ul>${report.excluded.map(x => `<li>${esc(x.input)}: ${esc(x.reason)}</li>`).join("")}</ul></details>` : "";
  const limits = (c: Cohort) => c.limitations.map(x => `<p>${esc(x)}</p>`).join("");
  const params = () => new URLSearchParams(location.hash.slice(1));
  const index = (key: string, count: number, fallback: number) => {
    const value = params().get(key);
    return value && /^\d+$/.test(value) && Number(value) < count ? Number(value) : fallback;
  };
  function select(id: string, label: string, labels: string[], selected: number) {
    return `<label>${label}<select id="${id}">${selected < 0 ? '<option value="" selected disabled>Choose…</option>' : ""}${labels.map((s, i) => `<option value="${i}" ${i === selected ? "selected" : ""}>${s}</option>`).join("")}</select></label>`;
  }
  function reasons(c: Cohort, r: Recommendation, current?: Cell) {
    return `<details><summary>Decision rules & evidence</summary>${esc(r.action)} · ${esc(r.reasons.join(", "))}
      <p>${r.evidence.map(id => {
        const i = c.cells.findIndex(x => x.id === id);
        return i < 0 || current === c.cells[i] ? esc(id) : `<button data-cell="${i}">${esc(id)}</button>`;
      }).join(" ")}</p></details>`;
  }
  function summary(c: Cohort) {
    const r = c.recommendation, p = c.primary;
    const primary = p && r.evidence.map(id => c.cells.find(x => x.id === id && x.workload === p.workload))
      .find(x => x && get(x, p.metric));
    const effect = primary && p && get(primary, p.metric);
    return `<section class="decision"><small>${esc(c.title)} · Control: ${esc(c.control)} · ${c.runs.length} independent run${c.runs.length === 1 ? "" : "s"}</small>
      <h1>${esc(r.headline)}</h1>
      <div class="brief">
        ${p && primary && effect ? `<div class="impact"><b>Primary effect · ${name(p.metric)}</b>
          <strong>${ui.display(effect.unit, Math.abs(effect.delta))(effect.delta)} <span>${pct(effect.percent)}</span></strong>
          ${esc(primary.candidate)} vs ${esc(c.control)} · ${esc(p.workload)} · ${esc(primary.work)} ${c.title === "Path storage" ? "verified paths" : ""}
          <button data-cell="${c.cells.indexOf(primary)}">Inspect evidence →</button></div>`
          : `<div><b>Primary effect</b>${p ? `${esc(p.workload)} · ${name(p.metric)}: no matched primary effect cited.` : "No primary declared. Choose a workload and metric below."}</div>`}
        <div><b>Counterpoint</b> ${esc(r.caveat)}</div><div><b>Next check</b> ${esc(r.next)}</div>
      </div>${reasons(c, r)}</section>`;
  }
  function weights(c: Cohort) {
    if (!c.weighted.length) return "";
    return `<details><summary>Workload weights & sensitivity</summary><p>Rate × CPU change per operation. These estimates do not replace guardrails.</p>${c.weighted.map(w => `
      <h3>${esc(w.candidate)} · ${signed(w.cpuDeltaNsPerSecond)} ns CPU/s</h3>
      <p>Source: ${esc(w.source)}<br>Sensitivity: ${esc(w.sensitivity)}</p>
      <table><caption>Unweighted CPU changes, including counterexamples</caption><thead><tr><th>Workload</th><th>Operations/s</th><th>CPU Δ</th></tr></thead><tbody>
      ${c.cells.flatMap((x, i) => {
        if (x.candidate !== w.candidate) return [];
        const e = get(x, "cpu");
        const rate = Object.hasOwn(w.ratesPerSecond, x.workload) ? w.ratesPerSecond[x.workload] : null;
        return [`<tr><th><button data-cell="${i}">${esc(x.workload)}</button></th><td>${rate ?? "Unknown"}</td><td>${e ? delta(e) : "Not measured"}</td></tr>`];
      }).join("")}</tbody></table>`).join("")}</details>`;
  }

  // Allow only local descendants with a simple optional selection fragment. No URL decoding.
  function local(href: string) {
    return /^(?:\.\/)?(?:[\w-][\w.-]*\/)*[\w-][\w.-]*(?:#[\w.,=&:+-]+)?$/.test(href);
  }
  function evidence(c: Cohort, cell: Cell, selected: string[]) {
    const r = cell.recommendation;
    const links = cell.links.filter(l => local(l.href));
    const runs = new Map(c.runs.map(run => [run.id, run]));
    const metrics = unique([...selected, ...Object.keys(cell.metrics)]);
    return `<button class="close" autofocus>Close ×</button><h2 id="selection">${esc(cell.candidate)} vs ${esc(c.control)}</h2>
      ${esc(c.title)} · ${esc(cell.workload)} · work ${esc(cell.work)} · ${esc(cell.id)}
      <h3>${esc(r.headline)}</h3>${esc(r.caveat)}<p><b>Next check</b> ${esc(r.next)}</p>
      ${reasons(c, r, cell)}${limits(c)}${exclusions}
      <h3>Source & profiling</h3>${links.length ? `<ul>${links.map(l => `<li>${esc(l.run)} · ${esc(l.association)} · <a href="${esc(l.href)}">${esc(l.label)}</a></li>`).join("")}</ul>
      Samples are not calls. Stack depth is not cost. Timing alone does not establish cause.` : "No usable local recording or source link. Attribution unknown."}
      <h3>Matched launches & revision history</h3>
      <p>Each row is one execution. Arm summaries are medians of run medians. Changes are paired medians; ranges are not confidence intervals.</p>
      ${metrics.map(key => {
        const e = get(cell, key);
        if (!e) return `<p>${name(key)}: not measured</p>`;
        const pairs = [...e.pairs].sort((a, b) => {
          const first = runs.get(a.run)?.started, second = runs.get(b.run)?.started;
          if (!first || !second) return Number(!!second) - Number(!!first);
          return first.localeCompare(second);
        });
        return `<details ${selected.includes(key) ? "open" : ""}><summary>${name(key)} · ${delta(e)} · ${esc(e.direction)}</summary>
          <p>${arms(e)} · range ${spread(e)} · ${pairs.length} runs</p>
          <table><caption>Launches in arm order · ${esc(e.unit)}</caption><thead><tr><th>Run / revision</th><th>${esc(c.control)}</th><th>${esc(cell.candidate)}</th><th>Paired Δ</th></tr></thead><tbody>
          ${pairs.map(pair => {
            const run = runs.get(pair.run);
            return `<tr><th scope="row">${esc(pair.run)}<small>${esc(run?.started ?? "Undated")} · ${esc(run?.revisions.join(", ") || "Unknown revision")}</small></th>
              <td>${pair.control.join(", ")}</td><td>${pair.candidate.join(", ")}</td><td>${signed(pair.delta)} ${esc(e.unit)}<small>${pct(pair.percent)}</small></td></tr>
              <tr><td colspan="4"><small>${Object.entries(run?.provenance ?? {}).map(([k, v]) => `${esc(k)}: ${esc(v)}`).join(" · ") || "Provenance unavailable"}</small></td></tr>`;
          }).join("")}</tbody></table></details>`;
      }).join("")}`;
  }

  // Reveal the chosen workload locally, without scrolling the document or moving focus.
  function revealColumn() {
    const scroller = main.querySelector<HTMLElement>(".scroll");
    const column = scroller?.querySelector<HTMLElement>("th.current");
    if (!scroller || !column) return;
    const label = scroller.querySelector("th")!.offsetWidth;
    const left = column.getBoundingClientRect().left - scroller.getBoundingClientRect().left;
    if (left < label || left + column.offsetWidth > scroller.clientWidth)
      scroller.scrollLeft += left - label - (scroller.clientWidth - label - column.offsetWidth) / 2;
  }
  window.onresize = revealColumn;
  let lastBase: string | undefined;
  function draw() {
    if (dialog.open) dialog.close();
    if (!cohorts.length) {
      main.innerHTML = `<h1>No compatible runs</h1><p>Check exclusions and supply matched control and candidate launches.</p>${exclusions}`;
      return;
    }
    const n = index("cohort", cohorts.length, 0), c = cohorts[n];
    const workloads = unique(c.cells.map(x => x.workload));
    const metrics = unique(c.cells.flatMap(x => Object.keys(x.metrics)));
    const i = index("cell", c.cells.length, -1);
    const w = i >= 0 ? workloads.indexOf(c.cells[i].workload)
      : index("workload", workloads.length, c.primary ? workloads.indexOf(c.primary.workload) : -1);
    const m = index("metric", metrics.length, c.primary ? metrics.indexOf(c.primary.metric) : -1);
    const y = index("memory", memoryKeys.length, 0);
    const workload = workloads[w], metric = metrics[m];
    const base = [n, w, m, y].join(":");
    if (base !== lastBase) {
      lastBase = base;
      const picker = cohorts.length > 1
        ? select("cohort", "Compatibility cohort", cohorts.map(x => esc(`${x.title} · ${x.id}`)), n) : "";
      const comparison = metrics.length ? `<section><div class="filters"><h2>Compare against ${esc(c.control)}</h2>
        ${select("workload", "Workload", workloads.map(esc), w)}${select("metric", "Metric", metrics.map(name), m)}</div>
        ${m < 0 || w < 0 ? "<p>Select a workload and metric to compare candidates.</p>" :
          `${ui.ranges(c, metric, workload)}<h3>Workload matrix</h3>${ui.matrix(c, metric, workload)}`}
        ${weights(c)}</section>` : "<p>No measurements. Supply matched runs and check exclusions.</p>";
      const plot = w < 0 || !metrics.length ? "" : `<section><h2>CPU vs memory · ${esc(workload)}</h2>
        ${select("memory", "Vertical axis", memoryKeys.map(name), y)}${ui.scatter(c, workload, memoryKeys[y])}</section>`;
      main.innerHTML = picker + summary(c) + comparison + plot + limits(c) + exclusions;
      revealColumn();
      main.querySelectorAll("button").forEach((button, j) => button.id = `return-${j}`);
    }
    if (i >= 0) {
      const selected = params().has("plot") ? ["cpu", memoryKeys[y]] : [metric ?? "cpu"];
      dialog.innerHTML = evidence(c, c.cells[i], selected);
      dialog.showModal();
      dialog.scrollTop = 0;
    } else if (history.state?.focus) {
      const target = document.getElementById(history.state.focus);
      const details = target?.closest("details");
      if (details) details.open = true;
      target?.focus({ preventScroll: true });
    }
  }
  function navigate(p: URLSearchParams, focus?: string) {
    history.pushState({ focus, detail: p.has("cell") }, "", `#${p}`);
    draw();
  }
  main.onchange = event => {
    const field = event.target as HTMLSelectElement;
    const p = field.id === "cohort" ? new URLSearchParams() : params();
    history.replaceState({ focus: field.id }, "");
    p.set(field.id, field.value);
    navigate(p, field.id);
  };
  document.onclick = event => {
    const button = (event.target as Element).closest("button");
    if (!button) return;
    const p = params();
    if (button.classList.contains("close")) {
      if (history.state?.detail) return history.back();
      p.delete("cell");
      p.delete("plot");
    } else if (button.dataset.cell) {
      if (!dialog.open) {
        history.replaceState({ focus: button.id }, "");
        if (button.closest(".plane, .points")) p.set("plot", "1");
        if (button.closest(".impact")) p.delete("metric");
      }
      p.set("cell", button.dataset.cell);
    }
    navigate(p);
  };
  dialog.oncancel = event => {
    event.preventDefault();
    dialog.querySelector<HTMLButtonElement>(".close")!.click();
  };
  window.onpopstate = draw;
  draw();
}
