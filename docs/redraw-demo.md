# Solemn4D — Image → Vector → Redraw Demo

This is the end-to-end "take an image and redraw it in a drawing style" loop,
built on the kernel drawing language. Geometry is extracted as editable vector
marks (`Op`s), grouped into components, and re-rendered through style presets —
not a baked pixel filter.

## Where the test images are

`C:\Users\PRAISE\Downloads\Solemn4D_demo\`

All images are **CC0 or Public Domain Mark**, sourced via the Openverse API:

| File | Use case | Source (license) |
|---|---|---|
| `anatomy_appendix.png` | science diagram | Wikimedia Commons (CC0) |
| `arch_police_station.jpg` | architecture / technical | Flickr via Openverse (PDM) |
| `botanical_lily.jpg` | botanical illustration | Wikimedia Commons / Amgueddfa Cymru (CC0) |
| `cat_cartoon.jpg` | cartoon line art | rawpixel (CC0) |
| `cell_colony.jpg` | microscopy (bright-on-dark) | Flickr via Openverse (PDM) |
| `engraving_portrait.jpg` | line engraving portrait | Wikimedia Commons (CC0) |
| `manga_tokyo.jpg` | manga / photo | Flickr via Openverse (PDM) |
| `portrait_jack_london.jpg` | photographic portrait | Wikimedia Commons (CC0) |

## Run the headless proof (no GUI)

```powershell
cargo run -p solemn-engine --example real_image_test
```

For every image it prints:

- normalized size (downscaled to max 1024px, alpha composited over white)
- **threshold sweep** (100 / 128 / 160 / 200) — proves output tracks the input
- mark count, component count, bounding box, ink estimate
- a rendered PNG per style (fill + edge variants)
- `.solemn` save/reload roundtrip

Outputs land in `C:\Users\PRAISE\Downloads\Solemn4D_demo\redraw_out\`.
Compare `<name>__*.png` against the source image side by side.

## Use it in the app

1. Launch `solemn-app.exe` → **AGENT** tab → **KERNEL DRAWING LANGUAGE**.
2. The image folder defaults to the demo folder. Click **REFRESH** to rescan,
   or edit the folder path to point anywhere.
3. Click a filename in **pick image** to select it.
4. Choose **extract mode**:
   - **edges (line art)** — Sobel edge tracing; reads like a drawing/sketch
     (best for photos, portraits, manga).
   - **fills (posterize)** — threshold + connected components; reads like
     flat shapes (best for clean diagrams/line art).
5. Pick a **redraw style**: Manga Ink, Pencil Sketch, Technical Blueprint,
   Screentone, Marker Rough.
6. Click **REDRAW IMAGE** — it vectorizes + styles in one step and replaces the
   canvas. **EXTRACT IMAGE** does vectorization only; **REDRAW STYLE** restyles
   the current geometry without re-extracting.
7. Components are listed with bounding boxes. Use **SCALE COMP** / **MOVE COMP**
   to edit a part without touching the rest.
8. **SAVE** / **LOAD** `.solemn` files.

## Real-world handling added for this demo

- **Downscale** large photos to ≤1024px before contour tracing (a 5260×7062
  engraving is decoded then thumbnailed) so flood-fill stays responsive.
- **Alpha compositing over white** so transparent PNGs don't turn their
  background into one giant dark blob.
- **Auto polarity**: images whose median luma is below 100 (fluorescence
  microscopy, night shots, negatives) are inverted so the foreground is
  extracted.
- **Noise filter + mark cap**: components under 12px are dropped; output is
  capped at 2000 largest marks so a busy photo can't flood the canvas.
- **Sobel edge mode** for line-art redraws instead of only filled blobs.

## Honest limitations

- This is **vector tracing + style presets**, not neural style transfer. It
  does not "understand" that a circle is a nucleus or a line is hair.
- Edge fitting uses orientation from connected-component point clouds; long
  curved edges may be simplified into straight segments.
- Component grouping is geometric (proximity/containment), not semantic.
- Natural-language editing ("make the tail longer") is not wired yet; component
  edits are button/parameter driven today.

The goal of this demo is to verify the **pipeline is holistic and input-driven**:
eight very different images, one code path, responsive to threshold/mode changes.
