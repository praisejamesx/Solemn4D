# Solemn4D Constructor Specification
## A deterministic constructive drawing system

**Status:** Foundation draft (pre-implementation)  
**Goal:** A finite set of mathematical primitives that can generate any drawing ontology—comic figure, anatomical diagram, perspective environment—deterministically, with exact edit locality, perfect reproducibility, and a native BCI input path.

---

## 1. Epistemological premise

Drawing is not mark-making. Drawing is **distinction-making under thermodynamic constraint**.

Every image is a lossy compression of reality, optimized for a specific cognitive task:
- A cartoon face highlights the distinctions a mind uses to recognize identity (brow angle, eye placement, mouth curve).
- An anatomical diagram highlights origin, insertion, and nerve path.
- A perspective grid highlights spatial relations computable on a flat surface.

Therefore the primitive of our system is not a pixel, a brush, or a layer. It is a **Mark** carrying a **Distinction**, organized into **Constructs** that resolve deterministically.

---

## 2. The finite means: primitive ontology

### 2.1 The Mark

A mark is the atomic drawable element:

```
M = (γ, w, c, r, τ)
```

- `γ : [0,1] → ℝ²` — parametric path (curve)
- `w : [0,1] → ℝ⁺` — width profile along the path
- `c : [0,1] → ℝ⁴` — color / opacity along the path (premultiplied RGBA)
- `r : Mark → Role` — role classification
- `τ ∈ ℝ` — time/order parameter (for process animation)

**Roles:**
| Role | Meaning |
|------|---------|
| `contour` | Outer silhouette or defining edge |
| `interior` | Internal form line (thin, subordinate) |
| `hatch` | Form-following shadow mark |
| `accent` | High-detail emphasis (eyes, emblem, jewelry) |
| `construction` | Non-final guide (invisible or ghosted at export) |

**Examples:**
- A thick outer contour of a limb: `γ` = capsule curve, `w` = taper profile peaking mid-length, `r = contour`.
- A hatch shadow: `γ` = short straight segments, `w` = constant thin, `c` = dark, `r = hatch`, direction derived from surface normal.
- A construction crosshair: `γ` = two lines, `w` = 1pt, `c` = light gray, `r = construction`.

### 2.2 The Distinction

A distinction is a computable relation between marks or regions:

```
D = (m₁, m₂: Mark, rel: Relation)
```

**Relations:**
| Relation | Computation | Degrees of freedom removed |
|----------|-------------|---------------------------|
| `coincident(p)` | m₁.p == m₂.p | 2 (position) |
| `parallel` | γ₁' ∥ γ₂' | 1 (angle) |
| `perpendicular` | γ₁' · γ₂' = 0 | 1 (angle) |
| `tangent` | γ₁ and γ₂ share tangent at contact | 1 (curvature/contact) |
| `equidistant(d)` | dist(m₁, m₂) = d | 1 (distance) |
| `bisects` | m₂ passes through midpoint of m₁ | 1 (position) |
| `frames` | m₂ bounds m₁ on all sides | 4 (position + scale) |
| `occludes` | m₁ is in front of m₂ (z-order) | topologic |
| `casts_shadow_on` | m₁ projects shadow onto m₂ per light dir | topologic + geometric |

A distinction is a constraint equation. Solving a set of distinctions yields a deterministic configuration.

### 2.3 The Construct

A construct is a named, solvable cluster:

```
Construct = { Mᵢ } ∪ { Dⱼ } ∪ { parameters: θₖ }
```

Solving:
```
Solve(Construct) → { Mᵢ* }  (all marks instantiated with concrete geometry)
```

**Properties:**
- **Determinism:** Same θ → same output.
- **Edit locality:** Changing θᵢ re-solves only the transitive dependency closure.
- **Composability:** Constructs can nest (face ⊂ head ⊂ figure ⊂ panel ⊂ page).

---

## 3. Primitive algebra (the ~12 operations)

Every primitive is a pure function. No hidden state, no randomness, no learned prior.

| Primitive | Signature | Description |
|-----------|-----------|-------------|
| `point` | `(x, y: ℝ) → Mark` | Zero-length anchor mark |
| `line` | `(p₁, p₂: Mark) → Mark` | Straight segment between two points |
| `arc` | `(center: Mark, r: ℝ, θ₁, θ₂: ℝ) → Mark` | Circular arc |
| `spline` | `(ctrl: Mark[], knots: ℝ[]) → Mark` | Bézier / B-spline through controls |
| `offset` | `(γ: Mark, d: ℝ, side: ±1) → Mark` | Parallel curve at distance d (contour shell) |
| `evolute` | `(γ: Mark) → Mark` | Locus of centers of curvature (for hatch normal field) |
| `project` | `(γ: Mark, cam: Camera) → Mark` | Projective transform (3D → 2D screen) |
| `fill` | `(boundary: Mark[], shade: Shade) → Region` | Flat shaded region bounded by marks |
| `hatch` | `(region: Region, dir: ℝ², spacing: ℝ, count: ℕ) → Mark[]` | Form-following hatch marks |
| `constrain` | `(m₁, m₂: Mark, rel: Relation) → Distinction` | Add a distinction equation |
| `compose` | `(C₁, C₂: Construct) → Construct` | Union of two constructs |
| `parameterize` | `(C: Construct, θ: ℝⁿ) → Construct` | Expose n scalar degrees of freedom |

**Composition theorem:** Any drawing in any ontology can be expressed as a finite composition of these primitives applied to constructs.

---

## 4. Constructive anatomy (the figure as a constraint graph)

### 4.1 Proportions as parameters

```
Proportions = {
  head_units: ℝ,          // 6 (manga), 7.5 (realistic), 8 (heroic)
  shoulder_width: ℝ,      // in head-diameters
  hip_width: ℝ,
  torso_length: ℝ,
  limb_length_ratio: ℝ    // upper:forearm, thigh:shin
}
```

All body measurements are derived functions of `head_units`. Nothing is hardcoded in pixels.

### 4.2 Head construct

```
Head = {
  cranium: ellipse (center, rx, ry),
  jaw: spline (chin, jawline, ear roots),
  brow_ridge: arc (above eye sockets),
  eye_sockets: 2 × ellipse (positioned by brow + face width),
  nose_plane: 3-point triangle (root, bridge, tip),
  mouth_volume: 2 × spline (upper lip, lower lip),
  ear: 2 × arc (left, right, positioned by brow-to-nose ratio),
  neck_cylinder: cylinder (head base to torso top)
}
```

Distinctions:
- Eyes sit on horizontal line at 0.5 head height (Loomis canon).
- Brow ridge is tangent to eye socket top.
- Nose bridge originates at brow midline, ends at nose tip.
- Mouth center is at 0.75 head height; lips separated by philtrum distinction.
- Ears span brow to nose bottom.

All solved analytically from head center + scale + tilt.

### 4.3 Figure construct

```
Figure = {
  pelvis: anchor (world position),
  torso: hourglass spline (shoulder, chest, waist, hip),
  neck: segment (torso top to head base),
  head: Head construct,
  shoulders: 2 × point (width from proportions),
  arms: 2 × IK chain (shoulder → elbow → wrist → hand),
  legs: 2 × IK chain (hip → knee → ankle → foot),
  hands: construct of finger cylinders + palm volume,
  feet: construct of heel + arch + toe wedge
}
```

IK is a constraint, not a black box:
```
ik2(root, target, l1, l2, pole) → (elbow, wrist)
```
Closed-form circle intersection. Deterministic. Pole vector removes elbow/knee ambiguity.

### 4.4 Costume construct

Costume is not texture. It is **panel geometry**:
- Shirt: boundary marks + seam lines (shoulder, side, sleeve cuff)
- Pants: waistband, inseam, outseam, cuff
- Boots: sole profile + shaft + heel
- Emblem: accent construct placed on chest via distinction (centered, scale relative to torso width)

Each garment piece is a construct with parameters (fit, sleeve length, fabric thickness) that deform the underlying body marks via offset and blend.

---

## 5. Projection and optics

### 5.1 Camera construct

```
Camera = {
  eye: V3,
  target: V3,
  up: V3,
  focal: ℝ,
  margin: ℝ
}
```

Projection is analytic:
```
project(p: V3) → (screen_x, screen_y, depth)
  r = p - eye
  cx = r · basis_x
  cy = r · basis_y
  cz = r · basis_z  (negative = in front)
  depth = -cz
  screen = (focal * cx / depth, -focal * cy / depth)
```

Auto-fit: compute bounding box of all projected marks, fit to canvas with margin. This is the `Fit` operation from the existing code, but generalized to all marks.

### 5.2 Perspective constraints

Vanishing points, horizon lines, and depth planes are themselves marks with roles. A room is a construct of:
- Horizon line (mark)
- Vanishing points (point marks on horizon)
- Wall planes (fill regions bounded by converging lines)
- Floor grid (hatch marks converging to vanishing points)

Distinctions enforce that parallel world lines converge to the correct vanishing point.

---

## 6. Perceptual distinction layer (line economy)

This is what separates a mannequin from art.

### 6.1 Width profiles

Outer contour: `w(t)` is thick at ends/middle depending on form, thin at joints.
Interior line: `w(t)` = 40-60% of contour width.
Hatch: `w(t)` = constant thin (0.5-1pt).

Width profile is a function of:
- Role (contour vs interior)
- Local curvature of γ
- Distance from light source (rim light thickens contour on lit side)

### 6.2 Form-following hatch

Hatch direction is **not** screen angle. It is derived from the 2D normal field of the form:

```
hatch_dir(p) = normalize(rotate90(∇form_depth(p)))
```

Where `form_depth` is the signed distance field or curvature field of the underlying construct. This makes shadows wrap around anatomy.

Hatch density = function of light falloff:
```
density(p) = clamp(1.0 - dot(normal(p), light_dir), 0, 1)
```

### 6.3 Value grouping

Flat fills (base/mid/core) are grouped by material:
- Skin: subsurface approximation (base + soft mid shadow)
- Suit/cloth: hard mid/core with hatch
- Hair: mass shape + specular highlight accent
- Eyes: iris fill + pupil fill + specular dot

Each material is a `Shade` (base, mid, core colors) applied to regions, not individual marks.

---

## 7. Style as data

```
Style = {
  palette: { paper, ink, skin, suit, hair, accent },
  line_weight: ℝ,           // global multiplier
  hatch_density: ℝ,
  core_shadow_frac: ℝ,
  shadow_frac: ℝ
}
```

Style is a JSON-serializable parameter object. Changing style re-applies all color/width rules without changing geometry. This means:
- Same figure, different style = same parameters, different `Style` input.
- Style library = folder of JSON files.
- BCI can select style via parameter delta.

---

## 8. Process animation

A process is a path through parameter space:

```
Process = [ (t₁, θ₁), (t₂, θ₂), ..., (tₙ, θₙ) ]
```

Rendering at time `t`:
```
RenderProcess(Process, t_end) → frames = [ Render(Construct(θᵢ)) for θᵢ where tᵢ ≤ t_end ]
```

This is **not** video recording. It is deterministic re-evaluation. The drawing builds itself on screen because the constructs are solved incrementally. An LLM or human can scrub the timeline and inspect any intermediate construction state.

---

## 9. BCI input path

```
BCI transducer: neural_signal : t → ℝᵐ  →  parameter_delta : Δθ : ℝⁿ
```

The same render pipeline consumes `θ` or `θ + Δθ` identically. No renderer modification needed. The parameter space is a smooth manifold; neural signals are continuous; a transducer (hand-designed or learned) maps between them.

This is the future-proofing: whether input is mouse, LLM JSON, or neural signal, the construct solver and rasterizer are unchanged.

---

## 10. Determinism and edit locality: formal guarantees

**Theorem 1 (Determinism):** All primitives are pure functions. Constraint solving uses deterministic algorithms (Newton-Raphson with fixed tolerance, or closed-form where possible). Rasterization is analytic width profiling. Therefore `Render(Construct(θ))` is identical on any machine.

**Theorem 2 (Edit Locality):** The construct dependency graph is a DAG. Changing θᵢ triggers re-solve only in the transitive downstream closure. "Change hair color" touches the hair construct and nothing else.

**Theorem 3 (BCI Mappability):** Parameter space is a smooth manifold (or union of manifolds). Neural signals are continuous. A transducer `f: ℝᵐ → ℝⁿ` maps signals to parameter deltas. The renderer is agnostic to input source.

---

## 11. Implementation phases

### Phase 1: Kernel (no GUI, no egui)
- Mark type, width profile, rasterizer (analytic stroke)
- Constraint solver (2D, analytic + Newton-Raphson)
- Camera projection
- `draw_probe` headless loop (JSON script → PNG)

### Phase 2: Primitive library
- Head construct (fully parameterized)
- Figure construct (IK limbs, torso canon)
- Costume constructs (shirt, pants, boots)
- Environment construct (walls, floor, horizon)

### Phase 3: Style and hatch
- Shade system (base/mid/core)
- Form-following hatch (normal field)
- Line weight hierarchy

### Phase 4: Language and MCP
- JSON schema for FigureSpec, PoseTargets, Style
- MCP tool layer (deterministic dispatch)
- Process animation (parameter timeline)

### Phase 5: BCI transducer (future)
- Neural signal → parameter delta interface

---

## 12. Verification criteria (no guessing)

Each construct must pass a deterministic test before integration:

1. **Head:** Change head scale → all features scale proportionally. Change tilt → features rotate together.
2. **Figure:** Change torso pitch → chest, neck, head, belt, collar all rotate around pelvis.
3. **Edit locality:** Change `hair_base` color → pixel diff is confined to hair region.
4. **Reproducibility:** Same JSON spec on two machines → byte-identical PNG.
5. **Process:** Scrub timeline → drawing constructs incrementally, no popping.

---

## 13. What to study before coding

1. **Constructive anatomy:** Bridgman, Loomis, Hampton — decompose figure into constructible volumes. Express each as constraint graph.
2. **Line economy:** Ingres, Hokusai, manga inking — formalize width profiles and taper as functions of form.
3. **Hatching logic:** Durer, Aubrey Beardsley, modern manga — hatch direction from surface curvature, density from light falloff.
4. **Perspective as constraint:** Vanishing points, horizon, depth planes as marks with relations.
5. **Perceptual distinction:** Hubel & Wiesel, Marr's vision theory, modern CNN feature viz — which marks does the visual system actually use for recognition?

---

**Next step:** We formalize Phase 1. Define the Mark type, the rasterizer, and the constraint solver in Rust. Then build the head construct as a proof of concept.

This is the constructor system. No more tools for tools' sake. Just the finite means.
