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

## How extraction works (the scaling-critical part)

Older versions flood-filled dark regions, which shattered thin lines. The
current pipeline is a proper centerline tracer:

1. **Normalize** — decode any `image`-crate format, downscale to ≤1024px,
   composite alpha over white.
2. **Auto polarity** — if the median luma is dark (microscopy, night shots,
   negatives), invert so the ink is always dark on paper.
3. **Binarize** — Otsu threshold by default (clamped 110–195 for ink), or an
   explicit threshold.
4. **Thin** — Zhang–Suen thinning to a 1px skeleton.
5. **Trace** — walk the skeleton into ordered paths at endpoints/junctions.
6. **Simplify** — Ramer–Douglas–Peucker, then emit `Op::Polyline`.
7. **Continuity** — end-taper is disabled for traced ink (the tessellator used
   to hairline every segment), and isolated facing endpoints within 16px are
   bridged with short flat-ended segments.

Because the result is `Op::Polyline`/`Op::Line`/`Op::Ellipse`, the same drawing
can be restyled, grouped into components, saved as `.solemn`, or animated.

### Modes

| Mode | What it does | Best for |
|---|---|---|
| **auto** (default) | Classifies paper-dominant images as ink, everything else as edges | unknown uploads |
| **ink** | Otsu → thin → centerline paths | line art, diagrams, engravings |
| **edge** | Sobel → close → thin → paths | photos, portraits, manga |
| **fill** | Posterize → connected shapes | flat diagrams, silhouettes |

### Color wash

For colour images the worker also samples a 40-column grid of the source and
returns a `ColorWash`. The canvas renders it as **one vertex-coloured mesh with
shared vertices** — colour interpolates smoothly across cells, so there are no
translucent-rect seams — and reveals it top-to-bottom under the ink. A redraw
therefore keeps the picture's palette instead of forcing monochrome. Monochrome
art skips the wash automatically.

## Run the headless proofs (no GUI)

```powershell
cargo run -p solemn-engine --example real_image_test
```

Renders every demo image through the fill/edge styles and prints mark/component
counts, threshold sweeps, and a `.solemn` roundtrip. Outputs land in
`C:\Users\PRAISE\Downloads\Solemn4D_demo\redraw_out\`.

Fast single-image iteration (the one used while tuning ink):

```powershell
cargo run -p solemn-engine --example sketch_probe -- <image> [ink|edge|skel|paths] <out.png> [threshold]
```

`threshold = 0` uses Otsu. `skel` writes the raw 1px skeleton, and `paths`
prints fragmentation/isolated-endpoint stats.

## Use it in the app

1. Launch `solemn-app.exe` → **AGENT** tab → **KERNEL DRAWING LANGUAGE**.
2. **Upload**: drag an image file from the OS onto the window, or paste a path
   into **image → vector**, or point **image folder** somewhere and **REFRESH**.
3. Click a filename in **pick image** — it selects *and* redraws immediately.
4. Choose **extract mode** (default `auto`) and a **redraw style**: Manga Ink,
   Pencil Sketch, Technical Blueprint, Screentone, Marker Rough.
5. While it vectorizes you get a `VECTORIZING…` HUD; when the result lands, a
   **14-pen swarm** draws the strokes with red cursors, and the colour wash
   sweeps in beneath them.
6. The drawing page is resized to the upload's aspect ratio so landscape photos
   fill the canvas. **SHOW DEMO** restores the original comic page.
7. Components are listed with bounding boxes. **SCALE COMP** / **MOVE COMP**
   edit a part without touching the rest.
8. **SAVE** / **LOAD** `.solemn` files.

### Hands-free demo / verification

Set `SOLEMN_REDRAW_PATH` before launching and the app runs that redraw on the
first frame (same worker, swarm animation and wash). This is how the live canvas
was verified without clicking:

```powershell
$env:SOLEMN_REDRAW_PATH="C:\path\to\image.jpg"
cargo run -p solemn-app
```

## Robustness added for arbitrary uploads

- **Format-agnostic** decode (JPEG/PNG/WebP/BMP/GIF/TIFF) + alpha over white.
- **Otsu auto-threshold** instead of a magic 128.
- **Auto mode** so a photo doesn't get binarized into a blob.
- **Downscale** to ≤1024px before thinning; heavy work runs on a worker thread.
- **Mark cap** (2000) and RDP simplification keep busy photos bounded.
- **Upload aspect** drives the page size; fitting is centered with a 4% margin.
- Drag-and-drop, folder scan, and one-click select→redraw.

## Honest limitations

- This is **vector tracing + style presets**, not neural style transfer. It does
  not semantically understand that a circle is a nucleus or a line is hair.
- **Ink** mode is for line art. Running it on a photo produces large dark
  silhouettes; use **auto** or **edge** for photos.
- **Edge** mode can double-trace thick strokes and picks up texture (craquelure,
  JPEG grain) on paintings.
- Colour is a smooth low-resolution wash, not per-region flatting.
- Component grouping is geometric (proximity/containment), not semantic.
- Natural-language editing ("make the tail longer") is not wired yet; component
  edits are button/parameter driven today.

The goal is to verify the **pipeline is holistic and input-driven**: very
different images, one code path, responsive to mode/style/threshold changes and
producing editable vector output.
