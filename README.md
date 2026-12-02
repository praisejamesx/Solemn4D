# SOLEMN4D // SYBIL COMIC STUDIO

A high-performance, AI-collaborative comic and animation studio.  
Built in **Rust** with a **Sybil System** visual language: graphite darkness, cyan holo-lines, and instrument-panel precision.

> **Status:** early scaffold — first working canvas, Sybil theme, asset matrix, MCP bridge stub, and SVG export.

---

## What’s in this drop

- **Rust workspace** with a UI-agnostic engine crate and an `eframe`/`egui` app shell.
- **Sybil-themed UI**: dark graphite panels, neon cyan instrumentation, grid overlay, corner brackets, monospace typography.
- **Working canvas**:
  - Drag to draw with vector strokes.
  - Brush families: Ink, Pencil, Marker, Airbrush.
  - Adjustable width and color.
  - Undo/redo (Ctrl+Z) and purge.
  - Grid overlay, scanline veil, and light-canvas (paper) mode.
  - SVG export to `export/solemn4d.svg`.
- **Comic page renderer**: panels, speech bubbles, tails, lettering, and SFX rendered to SVG.
- **DEMO COMIC** button: generates a 4-panel sample page to `export/demo-comic.svg`.
- **Project save/load**: canvas, page, and asset library persist to `export/project.solemn.json`.
- **Asset Matrix** (left panel): characters, backgrounds, speech bubbles, and sound effects loaded from `assets/library.json`, with search.
- **Tool Matrix** (right panel): brush controls, bubble/SFX placement stubs, and MCP bridge tools (pose guide, style transfer, bubble layout, consistency check).
- **MCP client**: model-agnostic JSON bridge; connect any MCP-compatible provider.
- **Architecture decision record**: `docs/ARCHITECTURE.md`.

---

## Run it

```powershell
cd solemn4d
cargo run -p solemn-app
```

Requirements: Rust toolchain (stable), a GPU with OpenGL/Vulkan/DX12 support.

> If `cargo` is not installed: https://rustup.rs

### Windows toolchain note

Rust on Windows needs a linker:

- **MSVC (default):** install Visual Studio Build Tools with the “Desktop development with C++” workload.
- **GNU fallback:** install the GNU Rust toolchain and WinLibs/MinGW-w64:
  ```powershell
  rustup toolchain install stable-x86_64-pc-windows-gnu
  ```
  Then point Cargo at the MinGW `gcc.exe` via `.cargo/config.toml`:
  ```toml
  [target.x86_64-pc-windows-gnu]
  linker = "C:\\path\\to\\mingw64\\bin\\gcc.exe"
  ```
  Run with `cargo +stable-x86_64-pc-windows-gnu run -p solemn-app`.

---

## MCP bridge contract

The app sends a JSON request to the configured endpoint and expects:

```json
{
  "ok": true,
  "result": { "any": "payload" },
  "error": null
}
```

The request shape is:

```json
{
  "tool": "pose_guide",
  "params": {
    "strokes": 12,
    "brush": "INK",
    "width": 2.5
  }
}
```

Current tool names:

- `pose_guide`
- `style_transfer`
- `bubble_layout`
- `consistency_check`

This is intentionally simple so any provider (OpenCode, local model, custom server) can implement it.

---

## Project layout

```
solemn4d/
├── Cargo.toml
├── crates/
│   ├── solemn-engine/      # core: strokes, canvas, comic, projects, assets, MCP
│   └── solemn-app/         # egui shell + Sybil theme
├── assets/library.json     # starter character/background/bubble/SFX library
├── bridge/server.mjs       # zero-dependency MCP stub bridge
├── scripts/                # dev loop + quality gate
└── docs/                   # architecture + product thesis
```

---

## Roadmap

1. **GPU canvas renderer** — move stroke compositing to `wgpu` for pressure-sensitive, textured brushes.
2. **Layers & masks** — layer stack, blend modes, clipping masks.
3. **Panel system** — comic page templates, panel borders, gutter snapping.
4. **Bubble engine** — auto-tail placement, text flow, balloon shaping.
5. **Consistency engine** — character sheets, palette locks, reusable scene kits.
6. **MCP tools** — pose guides, style transfer, panel layout, dialogue assistance.
7. **Collaboration** — shared sessions and AI co-author.
8. **Export** — PNG, layered project format, web-comic bundle, animated panels.

---

## Design language

- **Background:** `#070b10`
- **Panel:** `#0b1118`
- **Holo cyan:** `#00f0ff`
- **Magenta alert:** `#ff00aa`
- **Text:** `#cde4ee`
- **Muted:** `#58788c`

The goal is not “cyberpunk decoration”. The goal is a calm, precise instrument — a system that makes the artist feel in control.
