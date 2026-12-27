# rtipp · Native Metal and the browser

**Maintain one native application for Apple Silicon Macs. For Windows, Linux and other devices, target a browser URL rather than another installer.** The natural first web product is a viewer for demonstration data or a file the user chooses. It would not be a live monitor of the computer running the browser.

There are two separate decisions: **how to draw a frame** and **where to get the readings**. WebGPU helps with the first. It grants no additional access to the second. Only the native Mac app exists today; the web options below are design choices, not release commitments.

## Where does WGSL come first?

![Two inputs meet at each graphics API: native Rune uses Metal with precompiled libraries; browser Rune would send commands and WGSL to WebGPU.](landscape-pipelines.svg)

Think of a dot in CPU History. Rust selects a sample, calculates its position from elapsed time and utilization, and gives Rune a round mark to draw. A **draw command** tells the GPU which geometry to render. A **shader** tells it how to process vertices or color pixels. Both are inputs to rendering. Shaders can be compiled once and used across many frames.

**WGSL comes first when it is the source language of a shader.** It does not sit between every Rust function and Metal. There are three useful cases:

| Path | Shader preparation | Who owns the graphics backend? |
|---|---|---|
| **Native rtipp today** | Rune loads built-in functions from precompiled `.metallib` libraries. No runtime WGSL translation. | Rune uses Metal directly. |
| **Optional custom Rune effect on Mac** | WGSL → Metal Shading Language (MSL) → Metal compiler. This runtime compiler is off in rtipp. | Rune still uses Metal directly. No WebGPU API required. |
| **Possible Rune browser build** | Rune supplies WGSL to the browser's WebGPU shader module API. The browser validates and compiles it for the available device. | The browser selects a backend, for example Metal on macOS, Direct3D 12 on Windows or Vulkan on Linux. These are examples, not guarantees. |

Our [pinned Rune version](../Cargo.toml) has both a [native Metal loader](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-gpu/src/metal/shader.rs#L1-L14) and a [browser implementation that passes WGSL to `createShaderModule`](https://github.com/anomalyco/rune/blob/fdd556d06cf154b9c5667f1b04d272b6dcada424/crates/rune-gpu/src/webgpu/pipeline.rs#L284-L297). That makes reusing Rune worth testing. It does **not** make the current macOS application browser-compatible.

### Similar names, different jobs

| Name | What it is | What we would maintain |
|---|---|---|
| [Metal](https://developer.apple.com/metal/) | Apple's graphics and compute API. [MSL](https://developer.apple.com/metal/resources/) is its shader language. | The existing Rust/Rune app, not a second renderer. |
| [WebGPU](https://www.w3.org/TR/webgpu/) | A graphics and compute API exposed by supporting browsers. | A web build and browser compatibility tests. |
| [WGSL](https://www.w3.org/TR/WGSL/) | The shader language accepted by WebGPU. It can also be translated outside the browser. | No custom shader source for today's charts; Rune provides the built-ins. |
| [WebAssembly (Wasm)](https://developer.mozilla.org/en-US/docs/WebAssembly) | A compilation target for application logic, including Rust. **Wasm runs the application; WGSL describes GPU work.** | If using Rune on the web, a `.wasm` module, JavaScript bindings and web assets served together. |
| [wgpu](https://docs.rs/wgpu/latest/wgpu/) | A Rust graphics library with native and web backends. Not the browser API itself. | Not needed here. Choosing native wgpu would still leave us building and distributing native apps. |
| [Dawn](https://dawn.googlesource.com/dawn/+/refs/heads/main/README.md) | One WebGPU implementation, used by Chromium. | The browser vendor maintains the backend, not rtipp. |

## What can a browser actually monitor?

![The current Mac sampler reads live counters. A browser can read a selected snapshot but cannot enumerate the host operating system's processes.](landscape-access.svg)

An ordinary web page has no standard API to enumerate all host processes, identify them by PID and start time, or read their CPU, memory and disk counters. [Wasm runs inside the host sandbox](https://webassembly.org/docs/security/); compiling Rust to Wasm cannot make macOS Mach or IOKit calls available on a PC. Even Chrome's separate [extension processes API](https://developer.chrome.com/docs/extensions/reference/api/processes) concerns browser processes, not the whole operating system.

| What someone wants to do | No Windows/Linux rtipp executable? | What supplies the data? |
|---|---|---|
| Monitor this Mac live | Yes | The existing native app and local sampler. |
| Explore rtipp on another device | Yes | Invented rows and history bundled with the web page. |
| Inspect a saved capture in a browser | Yes | A compatible file explicitly selected by the user. An import format and any export feature would be new work. |
| Watch a remote machine live | Yes, for the viewer | An existing authorized monitoring service or a collector on the monitored machine. This introduces a network and security design outside rtipp's current local-only scope. |
| Monitor this Windows/Linux machine live from a normal web page alone | **No, not with the page alone** | Some trusted source outside the page must already have OS access. WebGPU cannot replace it. |

A [progressive web app](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_installable) can add an app icon and standalone window. It does not remove the sandbox. A browser URL avoids per-OS executables, not testing on the devices we claim to support.

## Which web target should we try?

**Start with one small comparison, not a port.** Use the same invented rows, search query and two-minute dot chart. Make the native screenshot or geometry checks the visual reference; never use live process data in shared examples.

| Candidate | Best reason to choose it | What to verify |
|---|---|---|
| **Rune → Wasm → browser WebGPU** | Reuse Rust view code and the existing design if practical. | Can a minimal Rune table, text field and chart start without macOS bindings? Check download size, first usable frame, scrolling, keyboard editing and screen reader behavior. |
| **HTML + CSS + SVG** | Broad reach for a read-only table and small charts without requiring WebGPU. | A second view implementation must match sorting, themes and accessibility. Use a semantic HTML table and labelled [SVG](https://developer.mozilla.org/en-US/docs/Web/SVG) charts. |
| **Canvas 2D** | An alternative if measured chart density makes SVG costly. | Keep controls and descriptions in HTML. A [canvas](https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API) is a drawing surface, not a semantic process table. |

For a Rune trial, serve over HTTPS or local development on localhost. Check [`navigator.gpu` and `requestAdapter()`](https://developer.mozilla.org/en-US/docs/Web/API/GPU/requestAdapter), then device creation. An exposed API does not guarantee a usable adapter. Test on actual Windows and Linux browser/GPU combinations. If WebGPU is unavailable, show an explicit message during the trial; don't assume Rune automatically supplies a fallback.

**Choose one web UI to maintain.** Prefer Rune if reuse and browser coverage hold up. Otherwise, a small HTML/SVG viewer may be cheaper than maintaining two rendering paths. A direct WebGL renderer, custom WGSL library or desktop web wrapper would add work without solving access to system readings.

For the first experiment, keep processing local to the page, use only invented data and leave native collection untouched. If file import is added later, use the [browser File API](https://developer.mozilla.org/en-US/docs/Web/API/File_API/Using_files_from_web_applications), validate size and schema, and never upload the file. No server, telemetry, remote control or new platform dependency belongs in the current Mac release.

Related: [Rune structure and shader decisions](RUNE.md) · [Native memory investigation](memory/README.md) · [Product scope](SPEC.md)
