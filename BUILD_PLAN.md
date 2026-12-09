# Solemn4D Build Plan — Professional Drawing Studio

**Goal:** A constructive drawing studio where LLMs (and eventually BCI) command art via language, not pixels. The drawing language is the product. Photo import is reference/underlay, not auto-traced ink.

## Phase 1: Close the AI Loop — DONE

- MCP server (`server.rs`) on 127.0.0.1:7331+: `/health`, `/scene`, `/command`, `/mcp`
- Command dispatcher (`command.rs`) with ~50 tools including `draw_stroke`, `draw_composition`, `get_scene`, `undo`, `export_png`
- AI loop verified: POST `/command` draws a stroke, GET `/scene` returns full canvas state
- Tested: drew strokes via HTTP, read back via `GET /scene`, confirmed ink layer stroke count changed

## Phase 2: Brush Engine — DONE

`stroke.rs`:
- `Point` now has x, y, pressure, tilt_x, tilt_y, rotation, velocity, timestamp
- `BrushType` expanded: Ink, Pencil, Marker, Airbrush, Round, Flat, Chisel, GPen, MappingPen, Textured
- `BrushTip`: Round, Flat{aspect}, Chisel{angle}, Textured{grain}
- `Stroke` has tip + opacity fields
- `BrushType::pressure_sensitive()`, `tilt_sensitive()`, `velocity_sensitive()`

`tess.rs`:
- `stroke_width()` combines pressure × tilt × velocity × tip × taper
- `stroke_angle()` derives tip orientation from rotation/tilt/tangent
- Non-round tips (flat/chisel) scale width perpendicular to tip angle

`command.rs`:
- `draw_stroke` accepts rich point objects (tilt, rotation, velocity, timestamp), tip, opacity
- `brush_from()` handles all 10 brush types
- `parse_points()` reads arrays [x,y] or objects {x,y,pressure,tilt_x,tilt_y,rotation,velocity,timestamp}

`kernel.rs`:
- `make_stroke` uses `Point::sample` with timestamp

`canvas.rs`:
- Catch-all arm for new brush types in alpha mult match

## Phase 3: Semantic Drawing Language — DONE (core)

`kernel.rs`:
- `AnchorRef` enum (untagged serde: `[x,y]` array or string name)
- `AnchorRel` struct for relative anchor definitions
- `AnchorTable` type (name → position)
- `resolve_anchors()` pre-pass: collects anchors, resolves relative refs, iterates constraints to fixed point
- New Op variants: `Anchor`, `Constraint`, `StrokeRef`, `LineRef`, `CircleRef`
- `compile_ops` runs `resolve_anchors` pre-pass, strips Anchor/Constraint ops, resolves AnchorRefs in drawing ops
- Constraint relations: same_x, same_y, same, distance, ratio

`document.rs`:
- Catch-all arms added to `op_bbox`, `scale_op`, `translate_op` for new Op variants

`vectorize.rs`:
- Catch-all arms added to all style preset matches for new Op variants

Verified via MCP: drew a face using named anchors (face_center, left_eye, right_eye, nose, mouth) + constraints (same_y, same_x) + anchor-referenced drawing ops. 6 strokes on ink layer.

## Phase 4: BCI-Ready Interface (next)

- Undo/redo verification through MCP
- Velocity computed from point spacing in `draw_stroke` path
- More anchor-referenced drawing ops (rect_ref, ellipse_ref, etc.)
- Discrete command vocabulary (no pixel coordinates)
- Low-latency command execution

---

## Immediate Next Steps

1. [ ] Test undo/redo through MCP
2. [ ] Add velocity computation in draw_stroke path
3. [ ] Add rect_ref, ellipse_ref drawing ops
4. [ ] Test constraint relations (distance, ratio)
5. [ ] Document the exact HTTP request/response format for the AI loop
