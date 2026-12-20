# Solemn4D

Solemn4D is a Rust comic/drawing studio built to be **fully operable by AI agents**. It runs native vector tools (strokes, shapes, panels, bubbles, text, layers, SFX) through an in-process MCP server — no image generation, no text-to-image. Agents draw on the live document and get back real, structured results.

## Design

- **Light theme only**: paper-white canvas, red `#DC2626` accents, ink `#111827` strokes, monospace instrumentation type. No dark theme, no neon cyan.
- **Shell**: `eframe`/`egui` 0.27.2. Crates: `solemn-engine` (document, commands, MCP/HTTP server) + `solemn-app` (UI shell).
- **Threading**: the UI thread owns the document. The MCP server never touches the document directly — it forwards tool calls over a `Job { name, args, reply }` channel and the UI thread applies them and replies with the real result.
- **Minimal dependencies**: native `std::net` HTTP/MCP server. No `reqwest`, `tiny_http`, or `rfd`.

## Drawing compiler (Form -> Project -> Select -> Hand)

The drawing core is a compiler, not a pixel generator:

```
Ink source  ->  Mark IR  ->  raster (app preview)  /  SVG (vector export)
(form + design)  (editable primitives)
```

- **Ink** (`ink/*.ink`) is the authoring layer: a small Lisp with SDF forms,
  camera projections (`F`, `P`, `K`, `on`), pens and gestures, patches, loops,
  parameters (`; @param name default min max`), `derive` and `lens`. No anatomy
  lives in Rust; `ink/head_form.ink` *is* the plate.
- **Form** is a signed-distance expression (sphere, ellipsoid, capsule, box,
  half-space; union, smooth union, subtract, intersect, translate, rotate,
  mirror). The engine sphere-traces it through an orthographic camera into a
  depth / normal / visibility G-buffer.
- **Select** differentiates the G-buffer into the curves a draughtsman keeps:
  silhouette, interior occlusion and crease (gated by `do_crease`), and the
  light terminator. Curves are traced, simplified and relaxed without shrinking
  (Taubin), so the contour tracks its own fill boundary instead of sitting
  inside it.
- **Hand** cuts curves into hand-sized overlapping pulls and gives each one a
  pen gesture (pressure envelope, elliptical nib, flow, dry brush), producing
  ordinary `Mark`s: exact fills, plain strokes, pen gestures.
- **Lens** is one smooth anisotropic map with a Jacobian applied to every mark,
  so a proportion change (`widen`, `lengthen`) keeps derived silhouettes, fills
  and authored line-art registered and scales line weight by `sqrt(|det J|)`.

Everything downstream is deterministic: the same source and parameters produce
byte-identical marks, raster and SVG. The engine knows nothing about heads.

### Plates and export

- A **plate** is the persistence unit: Ink source, parameter values, the
  derived Mark IR *including manual edits*, backdrop and layer state
  (visibility, opacity, order). `Ctrl+S` embeds the live plate in the project
  file; `Ctrl+O` restores it exactly without re-running Ink.
- `Ctrl+E` exports the plate as SVG through the vector backend: fills keep
  their exact cubic splines, plain strokes reuse the raster outline polygon,
  and pen gestures become variable-width ribbons from the same pressure
  envelope and nib. Layer order, visibility and opacity are honoured.
- The FORM panel (`FORM /` in the top bar, or the FORM tab) exposes the
  `@param` sliders, object-level mark editing (select/drag knots, erase,
  undo/redo) and layer controls.
- **Live evaluation.** Derivation runs on a worker thread and streams marks:
  the canvas repaints as the interpreter emits each form (no replay or
  stroke-order animation). Edits — slider drags or a saved Ink file — run a
  coarse draft pass immediately (coarser fill steps, lower derive resolution)
  and a full-quality pass automatically once editing settles. The Ink source
  is read from disk at runtime (`SOLEMN_INK` overrides `ink/head_form.ink`), so
  editing Ink never requires rebuilding the app: save the file and the plate
  updates in place.

### Headless

```powershell
cargo run -p solemn-engine --example head_derive -- --out export/head_test.png
cargo run -p solemn-engine --example head_derive -- --draft --out export/preview.png
cargo run -p solemn-engine --example head_derive -- --draft --watch --out export/live.png
cargo run -p solemn-engine --example head_derive -- --widen 0.07 --lengthen -0.05 --out export/head_lens.png
cargo run -p solemn-engine --example head_derive -- --check --out export/head_test.png
```

`--draft` writes a half-resolution preview in about half a second; `--watch`
re-renders whenever the Ink file changes; `--check` additionally writes
`head_test.plate.json` and self-checks that the saved plate re-renders a
bit-identical raster and SVG. A full run writes `<out>` (2x supersampled),
`<out>_raw.png` (1x) and `<out>.svg`.

### Shortcuts

`Ctrl+S` save project, `Ctrl+O` open project, `Ctrl+E` export SVG,
`Ctrl+Z`/`Ctrl+Y` undo/redo, `Ctrl+N` new page, `Tab` cycle tools,
`Esc` deselect, `Delete` delete selection.

## Build

```powershell
cargo build -p solemn-app
cargo run -p solemn-app
```

Toolchain: `stable-x86_64-pc-windows-gnu` (pinned in `rust-toolchain.toml`). The app launches an MCP server on the first free port in `7331..=7340` and opens a 1500×940 window (min 1180×720). The demo opens as a noir 4-panel page; `New` creates a blank page.

### Windows: GNU assembler requirement

The `windows-sys` crate builds import libraries with GNU `dlltool`, which shells out to the `as` assembler. The rustup `rust-mingw` component ships `dlltool` but not `as` on some installations, which breaks the build. If `cargo build` fails while building `windows-sys`, install a GNU assembler:

1. Download the MSYS2 `mingw-w64-x86_64-binutils` package (e.g. from `https://packages.msys2.org/package/mingw-w64-x86_64-binutils`).
2. Extract `mingw64/bin/as.exe` plus its DLLs (`libintl-8.dll`, `libiconv-2.dll`, `libcharset-1.dll`, `libz-1.dll`, `libzstd.dll`).
3. Place them next to `dlltool.exe` in the toolchain's self-contained dir, e.g.
   `C:\Users\<you>\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained\`

Then `cargo build` works without further changes.

## MCP

Endpoints (on the bound port, e.g. `http://127.0.0.1:7331`):

- `GET /health` — `{ ok, service, tools: 26, transport: "http", mcp, command, scene }`
- `GET /scene` — full page JSON (layers, strokes, panels, bubbles, SFX, text)
- `POST /command` — plain JSON `{ tool, params }`
- `POST /mcp` — JSON-RPC 2.0 (`initialize`, `tools/list`, `tools/call`, `ping`)

26 native tools:

`add_panel`, `add_bubble`, `add_sfx`, `add_text`, `add_layer`, `select_layer`, `set_layer`, `delete_layer`, `clear_layer`, `draw_stroke`, `draw_line`, `draw_rect`, `draw_ellipse`, `layout_panels`, `move_element`, `set_element`, `delete_element`, `set_page`, `undo`, `redo`, `clear_page`, `export_svg`, `save_project`, `load_project`, `load_demo`, `get_scene`

Coordinates are page pixels on a 1080×720 page by default.

## MCP bridge (stdio hosts)

The app speaks MCP over HTTP. For stdio-only hosts (Claude Desktop, OpenCode, Cursor), use the zero-dependency Node bridge:

```powershell
node bridge/server.mjs
```

In the app open **AI / MCP** and click **Copy MCP config** — it copies a stdio config that launches `node bridge/server.mjs`:

```json
{
  "mcpServers": {
    "solemn4d": {
      "command": "node",
      "args": ["C:\\path\\to\\solemn4d\\bridge\\server.mjs"]
    }
  }
}
```

HTTP-capable clients can POST JSON-RPC directly to `/mcp` (use **Copy HTTP URL**). The bridge is stateless: every message is forwarded to the live document, so agents always see the current canvas. Logs go to stderr; only JSON-RPC goes to stdout.

See `bridge/README.md` for full bridge usage.

## Export

- `export_svg` writes an SVG (default `export/solemn4d.svg`). Panels render first, then artwork, then lettering on top.
- `save_project` writes project JSON (default `export/project.solemn.json`); `load_project` reloads it.

## Status

Working core: undo/redo, layers, panels/bubbles/SFX/text, SVG export, save/load, demo content, 26-tool MCP server, stdio bridge, and the drawing compiler above (Ink -> Mark IR -> raster/SVG, derive, lens, plates). The comic studio and the plate studio share one canvas and one document; the plate is drawn over the page whenever a Form derivation is present. This is a from-scratch vector studio; there are no raster brushes yet. The goal is specified, editable, deterministic drawing, not text-to-image output.
