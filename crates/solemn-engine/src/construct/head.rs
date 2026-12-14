//! Constructed comic bust: head, neck, shoulders, costume.
//!
//! The shading follows the classic comic idiom rather than a 3D gradient:
//! one light direction (upper-left), solid cel-shadow planes on the shadow
//! side, clipped hatching for the core shadow, and spot-blacks in the deepest
//! recesses. Every element is a Mark with an explicit role, so line hierarchy
//! is structural, not painted on afterward.

use crate::construct::shade::hatch;
use crate::construct::{color_ink, Color, Mark, Path, Role, V2, WidthProfile};

// ── Palette ─────────────────────────────────────────────────────────────────
const SKIN: Color = [0.94, 0.86, 0.78, 1.0];
const SKIN_LIGHT: Color = [0.99, 0.94, 0.88, 1.0];
const SKIN_SHADOW: Color = [0.79, 0.62, 0.54, 1.0];
const SKIN_CORE: Color = [0.55, 0.39, 0.35, 1.0];
const HATCH_INK: Color = [0.50, 0.35, 0.32, 1.0];
const LIP: Color = [0.73, 0.44, 0.41, 1.0];
const HAIR: Color = [0.05, 0.05, 0.07, 1.0];
const HAIR_HL: Color = [0.30, 0.33, 0.42, 1.0];
const EYE_WHITE: Color = [0.98, 0.97, 0.95, 1.0];
const IRIS: Color = [0.20, 0.30, 0.42, 1.0];
const PUPIL: Color = [0.02, 0.02, 0.03, 1.0];
const COSTUME: Color = [0.09, 0.10, 0.15, 1.0];
const COSTUME_HL: Color = [0.20, 0.24, 0.34, 1.0];

fn spike(bx: f32, by: f32, tip: V2, half_w: f32) -> Path {
    Path::closed_spline(&[
        V2::new(bx - half_w, by),
        tip,
        V2::new(bx + half_w, by),
    ])
}

/// Full comic bust. `hc` = head centre in pixels, `hr` = head radius
/// (half head height), `tilt` = rotation in radians.
pub fn build_bust(hc: V2, hr: f32, tilt: f32) -> Vec<Mark> {
    let mut marks = Vec::new();
    let ink = color_ink();

    let xf = |p: V2| -> V2 {
        let (s, c) = tilt.sin_cos();
        let x = p.x * hr;
        let y = p.y * hr;
        V2::new(hc.x + x * c - y * s, hc.y + x * s + y * c)
    };
    let tx = |path: Path| path.transform(xf);

    // ── Torso / shoulders ────────────────────────────────────────────────
    let torso = tx(Path::closed_spline(&[
        V2::new(-0.55, 1.18),
        V2::new(-1.05, 1.32),
        V2::new(-1.50, 1.68),
        V2::new(-1.58, 2.30),
        V2::new(1.58, 2.30),
        V2::new(1.50, 1.68),
        V2::new(1.05, 1.32),
        V2::new(0.55, 1.18),
        V2::new(0.34, 1.02),
        V2::new(-0.34, 1.02),
    ]));
    marks.push(Mark::fill(torso.clone(), COSTUME));
    marks.push(Mark::contour(torso, hr * 0.05, ink));

    // Collar.
    marks.push(Mark::interior(
        tx(Path::open_spline(&[
            V2::new(-0.42, 1.06),
            V2::new(-0.20, 1.16),
            V2::new(0.0, 1.19),
            V2::new(0.20, 1.16),
            V2::new(0.42, 1.06),
        ])),
        hr * 0.022,
        COSTUME_HL,
    ));

    // ── Neck ─────────────────────────────────────────────────────────────
    let neck = tx(Path::closed_spline(&[
        V2::new(-0.30, 0.78),
        V2::new(-0.36, 1.10),
        V2::new(-0.34, 1.20),
        V2::new(0.34, 1.20),
        V2::new(0.36, 1.10),
        V2::new(0.30, 0.78),
    ]));
    marks.push(Mark::fill(neck, SKIN));
    // Only the side edges are inked; the top hides under the jaw and the
    // bottom under the collar.
    for side in [-1.0f32, 1.0] {
        let edge = tx(Path::open_spline(&[
            V2::new(side * 0.30, 0.80),
            V2::new(side * 0.36, 1.00),
            V2::new(side * 0.35, 1.18),
        ]));
        marks.push(Mark::contour(edge, hr * 0.028, ink));
    }
    // Neck core shadow on the right.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(0.08, 0.82),
            V2::new(0.34, 0.84),
            V2::new(0.36, 1.12),
            V2::new(0.14, 1.10),
        ])),
        SKIN_SHADOW,
    ));

    // ── Head silhouette ──────────────────────────────────────────────────
    let outline = [
        V2::new(0.0, -1.0),
        V2::new(0.58, -0.94),
        V2::new(0.80, -0.62),
        V2::new(0.84, -0.18),
        V2::new(0.78, 0.22),
        V2::new(0.64, 0.52),
        V2::new(0.40, 0.76),
        V2::new(0.16, 0.88),
        V2::new(0.0, 0.91),
        V2::new(-0.16, 0.88),
        V2::new(-0.40, 0.76),
        V2::new(-0.64, 0.52),
        V2::new(-0.78, 0.22),
        V2::new(-0.84, -0.18),
        V2::new(-0.80, -0.62),
        V2::new(-0.58, -0.94),
    ];
    let head_path = tx(Path::closed_spline(&outline));
    marks.push(Mark::fill(head_path.clone(), SKIN));

    // ── Ink shadows: decisive spot-blacks + clipped hatching ─────────────
    // Comic value is carved by a handful of blacks, not a gradient. Skin
    // stays flat and light; the blacks and hatching do the modelling.
    let spot: Color = [0.11, 0.08, 0.09, 1.0];

    // Hair's cast shadow across the forehead.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.78, -0.34),
            V2::new(-0.40, -0.30),
            V2::new(0.0, -0.42),
            V2::new(0.40, -0.30),
            V2::new(0.78, -0.34),
            V2::new(0.72, -0.23),
            V2::new(0.0, -0.31),
            V2::new(-0.72, -0.23),
        ])),
        spot,
    ));

    // Cast shadow on the neck, under the jaw.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.34, 0.84),
            V2::new(-0.16, 0.94),
            V2::new(0.0, 0.98),
            V2::new(0.16, 0.94),
            V2::new(0.34, 0.84),
            V2::new(0.30, 1.10),
            V2::new(0.0, 1.16),
            V2::new(-0.30, 1.10),
        ])),
        spot,
    ));

    // Nose: shadow down the right side.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(0.02, -0.08),
            V2::new(0.06, -0.02),
            V2::new(0.09, 0.20),
            V2::new(0.05, 0.30),
            V2::new(0.00, 0.24),
        ])),
        spot,
    ));

    // Under the lower lip.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.12, 0.63),
            V2::new(0.0, 0.65),
            V2::new(0.12, 0.63),
            V2::new(0.08, 0.69),
            V2::new(-0.08, 0.69),
        ])),
        spot,
    ));

    // ── Hatching: core shadow on the right cheek + temple ────────────────
    let right_cheek = tx(Path::closed_spline(&[
        V2::new(0.24, 0.16),
        V2::new(0.54, 0.14),
        V2::new(0.62, 0.34),
        V2::new(0.52, 0.54),
        V2::new(0.32, 0.56),
        V2::new(0.26, 0.40),
    ]));
    marks.extend(hatch(&right_cheek, -0.65, hr * 0.030, hr * 0.007, HATCH_INK, Role::Hatch));

    let right_temple = tx(Path::closed_spline(&[
        V2::new(0.60, -0.46),
        V2::new(0.80, -0.44),
        V2::new(0.84, -0.06),
        V2::new(0.66, -0.04),
    ]));
    marks.extend(hatch(&right_temple, -1.15, hr * 0.032, hr * 0.007, HATCH_INK, Role::Hatch));

    // ── Hair mass ────────────────────────────────────────────────────────
    let hair = tx(Path::closed_spline(&[
        V2::new(-0.86, -0.30),
        V2::new(-0.88, -0.65),
        V2::new(-0.70, -0.98),
        V2::new(-0.35, -1.12),
        V2::new(0.0, -1.18),
        V2::new(0.35, -1.12),
        V2::new(0.70, -0.98),
        V2::new(0.88, -0.65),
        V2::new(0.86, -0.30),
        V2::new(0.60, -0.38),
        V2::new(0.30, -0.32),
        V2::new(0.0, -0.44),
        V2::new(-0.30, -0.32),
        V2::new(-0.60, -0.38),
    ]));
    marks.push(Mark::fill(hair.clone(), HAIR));
    marks.push(Mark::contour(hair, hr * 0.035, ink));

    // Hair spikes.
    for (bx, by, tx_, ty, hw) in [
        (-0.62, -0.92, -0.82, -1.30, 0.10),
        (-0.30, -1.06, -0.38, -1.46, 0.11),
        (0.02, -1.12, 0.14, -1.52, 0.12),
        (0.34, -1.06, 0.52, -1.44, 0.11),
        (0.64, -0.90, 0.86, -1.20, 0.10),
    ] {
        let sp = tx(spike(bx, by, V2::new(tx_, ty), hw));
        marks.push(Mark::fill(sp.clone(), HAIR));
        marks.push(Mark::contour(sp, hr * 0.028, ink));
    }

    // Hair highlight shapes (solid planes, not scratchy lines).
    let planes: [(f32, f32, f32, f32, f32); 3] = [
        (-0.40, -0.86, 0.16, 0.035, -0.5),
        (-0.02, -1.02, 0.20, 0.035, -0.15),
        (0.36, -0.88, 0.16, 0.032, 0.4),
    ];
    for (cx, cy, rx, ry, ang) in planes {
        let mut p = Path::ellipse(V2::new(cx, cy), rx, ry);
        let (s, c) = ang.sin_cos();
        p = p.transform(|q| V2::new(q.x * c - q.y * s, q.x * s + q.y * c));
        marks.push(Mark::fill(tx(p), HAIR_HL));
    }

    // ── Eyes ─────────────────────────────────────────────────────────────
    for side in [-1.0f32, 1.0] {
        let ex = side * 0.33;
        let ey = 0.0;
        // u runs from the outer corner (-) toward the inner corner (+).
        let u = |uu: f32, vv: f32| V2::new(ex + (-side) * uu, ey + vv);

        // Socket shadow.
        marks.push(Mark::fill(
            tx(Path::ellipse(V2::new(ex, ey - 0.02), 0.185, 0.105)),
            SKIN_SHADOW,
        ));

        // Almond eye white.
        let white = Path::closed_spline(&[
            u(-0.15, -0.01),
            u(-0.07, -0.075),
            u(0.04, -0.080),
            u(0.13, -0.02),
            u(0.15, 0.015),
            u(0.06, 0.060),
            u(-0.05, 0.055),
            u(-0.13, 0.020),
        ]);
        marks.push(Mark::fill(tx(white), EYE_WHITE));

        // Iris — large, slightly toward the inner corner.
        let ic = V2::new(ex + (-side) * 0.005, ey + 0.012);
        marks.push(Mark::fill(tx(Path::ellipse(ic, 0.068, 0.072)), IRIS).with_role(Role::Accent));
        marks.push(Mark::fill(tx(Path::ellipse(ic, 0.030, 0.034)), PUPIL).with_role(Role::Accent));
        marks.push(
            Mark::fill(
                tx(Path::ellipse(V2::new(ic.x - 0.022, ic.y - 0.028), 0.013, 0.013)),
                EYE_WHITE,
            )
            .with_role(Role::Accent),
        );

        // Upper lid — drawn last so it overlaps the iris.
        let upper = Path::open_spline(&[
            u(-0.16, -0.005),
            u(-0.07, -0.085),
            u(0.04, -0.090),
            u(0.13, -0.025),
            u(0.16, 0.010),
        ]);
        marks.push(Mark::contour(tx(upper), hr * 0.042, ink).with_role(Role::Accent));

        // Lower lid.
        let lower = Path::open_spline(&[
            u(-0.13, 0.020),
            u(-0.05, 0.062),
            u(0.05, 0.064),
            u(0.14, 0.020),
        ]);
        marks.push(Mark::interior(tx(lower), hr * 0.016, ink).with_role(Role::Accent));

        // Brow — inner end low (determined). Left brow slightly higher.
        let lift = if side < 0.0 { 0.012 } else { 0.0 };
        let brow = Path::open_spline(&[
            V2::new(ex - 0.22, ey - 0.235 + lift),
            V2::new(ex - 0.08, ey - 0.205 + lift),
            V2::new(ex + 0.06, ey - 0.165 + lift),
            V2::new(ex + 0.20, ey - 0.130 + lift),
        ]);
        marks.push(Mark::contour(tx(brow), hr * 0.052, ink));
    }

    // ── Nose ─────────────────────────────────────────────────────────────
    // Bridge shadow on the right side of the bridge (light from the left).
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(0.015, -0.10),
            V2::new(0.055, -0.05),
            V2::new(0.075, 0.16),
            V2::new(0.03, 0.22),
            V2::new(0.005, 0.18),
        ])),
        SKIN_SHADOW,
    ));

    // Ball of the nose (lit on the left, contour on the bottom).
    marks.push(Mark::fill(
        tx(Path::ellipse(V2::new(-0.01, 0.27), 0.072, 0.050)),
        SKIN_LIGHT,
    ));
    marks.push(Mark::contour(
        tx(Path::arc(
            V2::new(-0.01, 0.27),
            0.072,
            0.35,
            std::f32::consts::PI - 0.15,
        )),
        hr * 0.026,
        ink,
    ));

    // Nostril wings.
    for side in [-1.0f32, 1.0] {
        marks.push(Mark::contour(
            tx(Path::arc(V2::new(side * 0.088, 0.285), 0.030, -0.5, 1.9)),
            hr * 0.022,
            ink,
        ));
        marks.push(Mark::fill(
            tx(Path::ellipse(V2::new(side * 0.048, 0.305), 0.019, 0.013)),
            ink,
        ));
    }

    // Under-nose shadow (spot black-ish).
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.09, 0.325),
            V2::new(0.0, 0.345),
            V2::new(0.09, 0.325),
            V2::new(0.06, 0.365),
            V2::new(-0.06, 0.365),
        ])),
        SKIN_CORE,
    ));

    // ── Mouth ────────────────────────────────────────────────────────────
    let mouth_y = 0.56;
    // Upper lip.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.17, mouth_y),
            V2::new(-0.08, mouth_y - 0.030),
            V2::new(0.0, mouth_y - 0.022),
            V2::new(0.08, mouth_y - 0.030),
            V2::new(0.17, mouth_y - 0.004),
            V2::new(0.0, mouth_y + 0.004),
        ])),
        LIP,
    ));
    // Lower lip (fuller).
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.15, mouth_y + 0.004),
            V2::new(-0.06, mouth_y + 0.048),
            V2::new(0.0, mouth_y + 0.058),
            V2::new(0.06, mouth_y + 0.048),
            V2::new(0.15, mouth_y + 0.002),
        ])),
        LIP,
    ));
    // Mouth line (slight smirk on the right).
    marks.push(Mark::contour(
        tx(Path::open_spline(&[
            V2::new(-0.17, mouth_y + 0.004),
            V2::new(-0.06, mouth_y + 0.016),
            V2::new(0.06, mouth_y + 0.016),
            V2::new(0.17, mouth_y - 0.010),
        ])),
        hr * 0.020,
        ink,
    ));
    // Upper-lip contour.
    marks.push(Mark::interior(
        tx(Path::open_spline(&[
            V2::new(-0.16, mouth_y - 0.002),
            V2::new(-0.08, mouth_y - 0.030),
            V2::new(0.0, mouth_y - 0.022),
            V2::new(0.08, mouth_y - 0.030),
            V2::new(0.16, mouth_y - 0.006),
        ])),
        hr * 0.016,
        ink,
    ));
    // Under-lip shadow.
    marks.push(Mark::fill(
        tx(Path::closed_spline(&[
            V2::new(-0.13, mouth_y + 0.066),
            V2::new(0.0, mouth_y + 0.080),
            V2::new(0.13, mouth_y + 0.066),
            V2::new(0.09, mouth_y + 0.110),
            V2::new(-0.09, mouth_y + 0.110),
        ])),
        SKIN_SHADOW,
    ));

    // ── Ears ─────────────────────────────────────────────────────────────
    for side in [-1.0f32, 1.0] {
        let ec = V2::new(side * 0.84, 0.05);
        marks.push(Mark::fill(tx(Path::ellipse(ec, 0.072, 0.155)), SKIN));
        marks.push(Mark::contour(tx(Path::arc(ec, 0.072, -1.5, 1.5)), hr * 0.028, ink));
        marks.push(Mark::interior(tx(Path::arc(ec, 0.036, -1.2, 1.2)), hr * 0.016, ink));
        // Ear shadow on the right ear.
        if side > 0.0 {
            marks.push(Mark::fill(
                tx(Path::closed_spline(&[
                    V2::new(0.86, -0.06),
                    V2::new(0.91, -0.04),
                    V2::new(0.91, 0.14),
                    V2::new(0.86, 0.12),
                ])),
                SKIN_SHADOW,
            ));
        }
    }

    // ── Final accents ────────────────────────────────────────────────────
    // Cheekbone highlight (left, lit side).
    marks.push(Mark::interior(
        tx(Path::open_spline(&[
            V2::new(-0.52, 0.16),
            V2::new(-0.36, 0.10),
            V2::new(-0.24, 0.14),
        ])),
        hr * 0.016,
        SKIN_LIGHT,
    ));
    // Chin highlight.
    marks.push(Mark::interior(
        tx(Path::open_spline(&[
            V2::new(-0.10, 0.78),
            V2::new(0.0, 0.81),
            V2::new(0.10, 0.78),
        ])),
        hr * 0.014,
        SKIN_LIGHT,
    ));

    marks
}
