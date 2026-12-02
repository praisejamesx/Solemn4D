# Solemn4D — Build Status

Honest readiness map. This is a first scaffold, not a finished studio.

| Area | Status | Notes |
|------|--------|-------|
| Rust workspace | ✅ Built | `solemn-engine` + `solemn-app` |
| Sybil dark UI | ✅ Built | Graphite panels, cyan accents, monospace instrumentation |
| Light canvas | ✅ Added | Paper-white drawing surface; dark chrome remains |
| Full light UI theme | ❌ Not yet | Palette is partly hardcoded; needs a theme abstraction |
| Freehand canvas | ✅ Basic | Drag-to-draw vector strokes |
| Undo / clear | ✅ Built | `Ctrl+Z`, purge button |
| Brush families | ✅ Basic | Ink, Pencil, Marker, Airbrush metadata; visual differentiation pending |
| Pressure sensitivity | ⚠️ Model only | Points carry pressure; input/renderer do not use it yet |
| Layers / masks | ❌ Not yet | Planned |
| Zoom / pan | ❌ Not yet | Planned |
| Panels | ⚠️ Renderer only | Data model + SVG page renderer; no interactive panel editor |
| Speech bubbles | ⚠️ Renderer only | Round, shout, whisper, thought; no live text editing |
| Sound effects | ⚠️ Renderer only | SFX data + SVG text; no live placement |
| Asset library | ⚠️ Partial | Loads/searches `assets/library.json`; “USE” is a stub |
| Consistency engine | ❌ Not yet | Planned |
| MCP client | ✅ Built | Model-agnostic JSON bridge |
| MCP stub bridge | ✅ Tested | `bridge/server.mjs`, health + tool calls verified |
| Real AI provider | ❌ Not connected | Bridge is a stub; swap in a provider call |
| Pose / style / layout tools | ⚠️ Stubbed | Buttons send MCP requests; bridge returns stub payloads |
| Collaboration | ❌ Not yet | Shared sessions and AI co-author planned |
| Data flywheel | ❌ Not yet | No accept/reject telemetry or preference dataset |
| SVG canvas export | ✅ Built | `export/solemn4d.svg` |
| Comic page export | ✅ Added | `DEMO COMIC` → `export/demo-comic.svg` |
| Project save/load | ✅ Added | `SAVE` / `LOAD` → `export/project.solemn.json` |
| PNG / layered project export | ❌ Not yet | Project JSON exists; PNG rasterization pending |
| Full comic generation | ❌ Not yet | Renderer can lay out a page; AI writing/layout/art generation is not wired |
