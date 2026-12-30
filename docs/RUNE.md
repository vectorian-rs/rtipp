# Rune in rtipp

**Keep Rune for the UI, Rust for the measurements and chart definitions, and Rune's built-in Metal shaders for drawing.** A WGSL definition describes GPU work. It does not replace the data model, layout, controls or accessibility tree. No custom GPU code is needed to draw our current charts.

See [Scrolling independently of sampling](RENDERING.md) for the worker/UI handoff, native frame measurements and which rendering techniques are worth testing.

## Learn Rune by following a keystroke

Run `mise run app`, choose **Pause**, press ⌘F and type `rtipp` into search. The table changes even though the sampler is stopped. Here's how to build that interaction.

### 1. Give the window some state

Start at the bottom of [src/main.rs](../src/main.rs). This line tells Rune how to create the app's data and how to turn that data into a window:

```rust
AppSpec::new("rtipp", (1160.0, 740.0), State::new, view::window)
```

Notice that `State::new` and `view::window` have no parentheses. We're passing functions for Rune to call, not calling them ourselves. `State` holds the latest readings, the search text and the order of the matching rows.

### 2. Connect an input to that state

In `search_field` in [src/view/controls.rs](../src/view/controls.rs), `row()` arranges children side by side and `col()` stacks them vertically. The search row contains a text input and a label. Look for these two lines on the input:

```rust
.on_edit(|state: &mut State| &mut state.query)
.on_input_change(filter)
```

The first line tells Rune where to edit the text. The `|state: &mut State|` syntax introduces a closure, a small anonymous function. Here it borrows the state mutably (`&mut State`) and hands Rune just the editable `query` field. The second line calls `filter` in [src/view.rs](../src/view.rs) when the text changes:

```rust
fn filter(s: &mut State, tx: &mut Tx) {
    s.reorder();
    if let Some((pid, _)) = s.selected
        && !s.tree.visible.is_empty()
    {
        tx.scroll_into_view(format!("pid-{pid}"));
    } else {
        tx.scroll_to_instant(TABLE, 0.0, 0.0);
    }
}
```

`s.reorder()` updates the matching rows. In tree view, `tx.scroll_into_view(...)` keeps the selected process visible if it still matches. Otherwise, `tx.scroll_to_instant(...)` returns to the top.

### 3. Draw the result

Imagine the snapshot contains `[editor, rtipp, worker]`. Searching for `rtipp` leaves `s.order` equal to `[1]`. The first visible row is now the second process in the snapshot. No process record moved.

In [src/view/table.rs](../src/view/table.rs), `virtual_rows_key_with` takes the row count, row height, a function that identifies each row, and `process`, the function that builds one row. `process` takes `&State`, not `&mut State`: it only needs to read the result. That's a useful pattern for your own GUI: **handle input by changing state, then describe what the screen should look like from that state.**

### Try a small change

In `search_field`, find `format!("{} found", state.order.len())` and replace it with:

```rust
format!("{} matches for {}", state.order.len(), state.query.text.trim())
```

Quit the app, run `mise run app` again, and type a short query. Watch the label change with each edit. Clear the query and the `⌘F` hint returns. You changed the view without adding an event handler or touching the sampler.

## Where changes belong

| Responsibility | Existing home | Rule |
|---|---|---|
| Read the system | [`sample.rs`](../src/sample.rs) and its modules | Return real readings or unavailable values. No Rune elements or sampling during render. |
| Deliver updates | [`main.rs`](../src/main.rs), [`history.rs`](../src/history.rs) | One worker, latest capture and bounded history. Preserve timestamps and gaps when the UI skips a capture. Wake the UI for work, not an animation loop. |
| Decide what is visible | [`view.rs`](../src/view.rs), [`view/tree.rs`](../src/view/tree.rs) | Apply filtering, order, pins, identity and navigation on state changes. `window` composes the result; don't re-sort on paint. |
| Build interactive elements | [`controls.rs`](../src/view/controls.rs), [`table.rs`](../src/view/table.rs) | Keep Rune text editing, keyboard handling, roles and labels. `virtual_rows_key_with` builds visible rows and a small margin rather than a tree for every process. |
| Draw resource history | [`overview.rs`](../src/view/overview.rs), [`theme.rs`](../src/view/theme.rs) | Keep numeric geometry in Rust and colors in the palette. Build one shape per chart, not one UI node per dot. |

For example, a new history metric should have a defined unit and unavailable state, a bounded sample in history, a Rust value selector passed to `trace` where the scale fits, and a labelled canvas. `network_dots` has its own geometry because it mirrors receive/send around a gap with one common peak. Missing samples draw nothing. The 121 chart slots are sample positions, not seconds. CPU, GPU and network use the same fixed spacing even across interval changes. There is no need to upload a process table to the GPU.

`window` already memoizes the overview separately from the table. When adding a visual input, verify the memo key changes when that input changes and that unrelated selection or typing doesn't rebuild charts unnecessarily. Test with invented data and Rune's runtime, then check native presentation. Don't introduce a second retained scene, a parallel event loop or a generic chart language.

Enable `retained-paint` so Rune can reuse unchanged drawing commands during row hover. In the [fixed-work hover test](https://github.com/vectorian-rs/rtipp/issues/22#issuecomment-8169525311), frame CPU fell about 63% with the same 119 paints, at the cost of about 1 MB more headless footprint. This measures CPU work, not presentation FPS.

## WGSL, WebGPU, wgpu and Metal are different things

| Term | Role here |
|---|---|
| [WebGPU](https://www.w3.org/TR/webgpu/) | Graphics and compute API. rtipp does not create a WebGPU device or queue. |
| [WGSL](https://www.w3.org/TR/WGSL/) | WebGPU shading language. Its source can also be translated outside a browser. Seeing WGSL in Rune does **not** imply a wgpu dependency. |
| [wgpu](https://docs.rs/wgpu/latest/wgpu/) | Rust graphics library that can target Metal. Not in this release's normal dependency graph. |
| [Metal and MSL](https://developer.apple.com/metal/resources/) | Apple's native GPU API and shader language. Rune owns submission and uses precompiled Metal libraries for our built-ins. |

Two different paths at the [pinned Rune revision](../Cargo.toml):

```text
rtipp today: Rust elements and shapes → Rune renderer → built-in .metallib functions → Metal
optional:    custom WGSL → Rune runtime compiler → MSL → Metal compilation → Metal
```

Rune's [Metal shader loader](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-gpu/src/metal/shader.rs#L1-L14) can resolve built-in functions without parsing their WGSL. The optional [compiler features](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune/Cargo.toml#L468-L474) are off. See the [dependency checks](memory/README.md#interpreting-memory-and-rune) when updating Rune.

### Which definitions could we reuse?

- **Colors, thresholds, units and scales:** reuse the meaning, expressed once in Rust. Avoid parallel WGSL constants that can drift from labels, themes or accessible descriptions.
- **Uniform structs or bindings:** only relevant if we write a shader. Rune's [element shader contract](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-el/src/el/shader.rs#L488-L510) already assigns the source texture, sampler, uniforms and auxiliary textures. Another project's `@group(0) @binding(0)` may conflict. A Rust struct is not automatically layout-compatible with a WGSL buffer; check [alignment and stride](https://www.w3.org/TR/WGSL/#memory-layouts) before sharing bytes.
- **Fragment effects:** Rune's `El::shader` first renders the subtree to an offscreen texture, shades it and composites it back. That's useful for an actual pixel effect, not a free shortcut for plotting points. Unsupported shaders can fall back to the unshaded element. A static shader need not animate, but the extra pass can cost memory and GPU time.

Revisit custom shaders only for a specific effect Rune primitives cannot express or a measured rendering bottleneck. Compare the same invented history, zoom, themes and missing data against `Shape`; verify unshaded fallback, binary size, idle redraws, footprint and actual presentation intervals using the [decision rubric](memory/README.md#decision-rubric). A blank-window RSS gap alone is not evidence that chart drawing is expensive.
