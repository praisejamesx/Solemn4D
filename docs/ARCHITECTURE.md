# Solemn4D — Architecture & Language Decision

## Language: Rust (core engine) + egui/eframe (shell)

**Status:** Accepted  
**Date:** 2026-12-02

### Why Rust

- **One engine, many targets.** `wgpu` targets Vulkan, Metal, DirectX 12, and WebGPU. The same core can later ship as a desktop app, a web app (WASM), or a headless service.
- **No GC, no segfaults.** A creative tool holds a lot of mutable state (strokes, layers, assets, undo history). Rust makes that state explicit and safe.
- **Premium rendering ecosystem.** `wgpu` (GPU), `lyon` (vector tessellation), `cosmic-text` (text shaping/layout), `resvg` (SVG), `image` (raster I/O), `egui` (immediate-mode UI).
- **AI/MCP friendly.** `serde`, `reqwest`, `tokio` make it straightforward to talk to model providers over HTTP/JSON.
- **WASM path.** `wasm-bindgen` + `wgpu` means the same drawing engine can run in a browser without a rewrite.

### What about C++ / Ada / V / Zig?

| Language | Verdict for Solemn4D |
|----------|----------------------|
| **C++** | Mature graphics libraries (Skia, Qt). Keep as an optional backend via bindings (`skia-safe`) if we need exact Photoshop-grade raster compositing. Not the whole app. |
| **Ada / SPARK** | Excellent for safety-critical systems. Poor fit for GPU, fonts, UI, and rapid creative iteration. |
| **V** | Nice syntax, small ecosystem, toolchain still maturing. Too much risk for a flagship app. |
| **Zig / Odin** | Promising low-level languages, but not the ecosystem gravity we need for a premium drawing studio today. |
| **Rust** | Best balance of speed, safety, GPU access, WASM, and modern tooling. |

**The language is an implementation detail. The moat is the tooling, the asset/consistency system, and the data flywheel.**

---

## Workspace Layout

```
solemn4d/
├── Cargo.toml                  # workspace
├── crates/
│   ├── solemn-engine/          # UI-agnostic core
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── stroke.rs       # points, brushes, strokes
│   │       ├── canvas.rs       # document, undo, SVG export
│   │       ├── asset.rs        # character/background/bubble libraries
│   │       └── mcp.rs          # MCP client (model-agnostic)
│   └── solemn-app/             # egui/eframe shell
│       └── src/
│           ├── main.rs
│           ├── app.rs
│           ├── theme.rs        # Sybil System visual language
│           └── ui.rs           # reusable neon widgets
├── assets/
│   └── library.json            # starter asset library
└── docs/
    └── ARCHITECTURE.md
```

## Near-term roadmap

1. **Canvas** — stroke capture, smoothing, pressure, undo/redo. *(in progress)*
2. **GPU renderer** — move canvas painting to `wgpu` via a custom `egui` paint callback.
3. **Asset library** — characters, backgrounds, speech bubbles, SFX presets, versioned.
4. **MCP bridge** — pose guides, style transfer, bubble layout, consistency checks.
5. **Export** — SVG, PNG, layered project format, web-comic bundle.
6. **Collaboration** — shared canvas sessions, AI co-author.
