# Refresh probe — `dfda582` plus the row-key change

Run `bun scripts/agent/refresh.ts 700 current` from the checkout. Substitute `legacy` for the old `format!` keys or `version` for stack keys plus hashing ordered `(pid, start)` into `virtual_rows_version`. Use 100 or 5000 instead of 700 to check scaling. Append `native` for a 1160×740 Rune window; keep it visible and untouched throughout. Run sequentially, not alongside builds. The probe copies and instruments source in `target/refresh`, with a separate binary and the locked arm64 release profile. No sampler runs. No new dependency or shipping hooks.

Each transition starts with a reset to baseline. One warm-up lap, then five measured laps; CSV reports independent medians and total CPU min/max. Default mode uses Rune `Runtime::update_if` and one `frame(0.05)` per step, not a Metal presentation. Native mode wakes every 50 ms and counts work through the next poll, including follow-up frames; it rejects missing views/paint or unexpected scroll positions. R9 is a simultaneous instant scroll request from 136 to 272 pt and refresh, not wheel momentum. Compare the same scroll without delivery. Fixed order, history growth and retained scroll state can affect subsequent cases; compare **within** a case, not by subtracting R0 from others.

UI-thread CPU starts after fixture creation and `Latest::publish`, so includes polling, replacement/destruction, sorting and Rune work, not publication or sampling. `identity` covers pin retention and tree refresh with neither active; `order` includes filtering and sorting, empty query, default CPU order. `field` includes formatting and accessibility description assembly. Scopes overlap; clocks and counters have overhead. Allocations are thread-local Rust alloc/zeroed/realloc requests, counting full requested sizes, not net memory or Cocoa/Metal allocations. The probe isolates row changes by holding timestamp and history fixed; R1 advances wall time alone, R2 changes aggregate/core CPU and pushes history. A real sample generally advances both. R3/R5/R6/R9 vary CPU, status, threads, CPU time, RSS and runtime, not identity, name or missing readings. R4 changes only the last RSS. R8 replaces four identities at constant count.

## Runtime results

M1 Max, macOS 15.7.7, AC, Rust 1.99.1, Rune `fdd556d`. 700 rows, 13 intersecting. Each R case had one acceptance, identity pass, retirement, order pass and runtime frame. Scroll alone had only the frame. Counts below are for current keys; legacy had the same key and builder counts. CPU in µs, allocation columns in requests/requested bytes. These are diagnostic costs, not estimates of application CPU or frame rate.

|Case|Legacy CPU|Current CPU (range)|Legacy alloc/B|Current alloc/B|Keys|Dashboard|Rows/fields|
|---|---:|---:|---:|---:|---:|---:|---:|
|R0 identical|4097|4333 (3949–4554)|1990/42142|590/25342|700|0|22/176|
|R1 timestamp|2372|2510 (2339–2850)|2215/90923|815/74123|700|1|22/176|
|R2 dashboard|2627|2381 (2353–2806)|2225/110875|825/94075|700|1|22/176|
|R3 first visible|2538|2216 (2083–2624)|1836/40275|436/23475|700|0|22/176|
|R4 offscreen|2426|2284 (2214–2599)|1849/53044|449/36244|700|0|22/176|
|R5 visible range|2790|2845 (2721–3272)|1843/36623|443/19823|700|0|22/176|
|R6 all, order stable|3091|2927 (2830–3147)|1837/36270|437/19470|700|0|22/176|
|R7 reverse rank|3169|3146 (3066–3643)|2511/117603|1107/100755|702|0|19/152|
|R8 remove/add|2828|2669 (2511–2968)|1978/53738|574/36890|702|0|22/176|
|R9 scroll + R6|7000|6898 (3972–7818)|2880/94025|1480/77225|700|0|72/576|
|Scroll alone|2221|1836 (1781–3432)|9/6649|9/6649|0|0|0/0|

R6 current: 15.9 µs poll including 0.2 identity, 7.2 retirement, 7.6 order; 151.2 µs rows including 47.3 fields. R9 rows/fields rose to 515/160 µs. R1/R2 dashboard cost 69/55 µs. Reversing launch order reproduced the allocation counts but R6 CPU changed from 3091→2927 to 3043→3139 µs. No consistent CPU win. R6 removed 200/2400, 1400/16800 and 10000/120000 requests/bytes at 100, 700 and 5000 rows respectively. Five-digit fixture PIDs cause the legacy temporary string to grow; do not assume two requests for every real PID.

## Native observations and decisions

Two complete visible legacy laps of an earlier 100 ms pilot before occlusion (not a five-lap comparison): R0/R4 each had 1 view, 1 layout, 0 text, 1 paint and 0 encode events. R0 view/layout/paint took 339–342/37/1603–1611 µs. R6 had 1/1/0/1/1 events, 338–344/298–309/0/1559–1601/97–98 µs respectively. R1 text took 184–200 µs; R8 text events fell from 9 to 0 on repeat. R9 built 30 rows, not the runtime's 72; 2 layouts, 3 text stages, 2–3 paints. Text stages are not glyph counts; paint isn't proof of presentation. Covered windows accepted captures with no view. A full matched native run remains outstanding.

- Keep `virtual_rows_key_with`: exact same `pid-N` targets, no heap formatting or cache invalidation. Still enumerates all keys.
- Reject version hashing: 0 key calls on stable order but still an O(n) identity pass, unchanged allocations and row/field builds. R6 at 700 was 2929 vs 2927 µs current; 5000 was 3246 vs 3480. Reorder/replacement still needed 702 keys at 700. No shared revision state added.
- Do not skip acceptance/sort, memoize rows or weaken dashboard invalidation. R0/R4 rebuild mounted rows despite no visible change, but row formatting is a small fraction of total work. Correct reuse would have to track identity, values, controls, paths, selection, pins, tree, palette, zoom and accessibility. R1 rebuilds the summary, but timestamp and history currently invalidate it on fresh samples. These are design rejections, not measured cache implementations. No change to delivery, cadence or state.
