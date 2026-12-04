# Solemn4D

Solemn4D is a Rust comic/drawing studio built to be **fully operable by AI agents**. It runs native vector tools (strokes, shapes, panels, bubbles, text, layers, SFX) through an in-process MCP server — no image generation, no text-to-image. Agents draw on the live document and get back real, structured results.

## Design

- **Light theme only**: paper-white canvas, red `#DC2626` accents, ink `#111827` strokes, monospace instrumentation type. No dark theme, no neon cyan.
- **Shell**: `eframe`/`egui` 0.27.2. Crates: `solemn-engine` (document, commands, MCP/HTTP server) + `solemn-app` (UI shell).
- **Threading**: the UI thread owns the document. The MCP server never touches the document directly — it forwards tool calls over a `Job { name, args, reply }` channel and the UI thread applies them and replies with the real result.
- **Minimal dependencies**: native `std::net` HTTP/MCP server. No `reqwest`, `tiny_http`, or `rfd`.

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

Working core: undo/redo, layers, panels/bubbles/SFX/text, SVG export, save/load, demo content, 26-tool MCP server, stdio bridge. This is a from-scratch vector studio; there are no raster brushes yet. The goal is agent-driven structured comic production, not text-to-image output.
