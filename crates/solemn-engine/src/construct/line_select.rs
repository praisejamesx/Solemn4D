//! Line selection rules: which field distinctions become ink, and with what role.
//!
//! Rules (all derived from field differential geometry, none hand-placed):
//!
//! 1. Outer contour: zero-level-set points whose normal faces the viewer
//!    → Role::Contour, thick width.
//! 2. Suggestive contour: zero-level-set points where radial curvature
//!    crosses zero (surface bends away from viewer) → Role::Accent, thin.
//! 3. Apparent ridge: local maxima of view-dependent curvature → Role::Contour, thin.
//! 4. Interior crease: internal points where |∇f| is locally maximal
//!    (structural edge between masses) → Role::Interior, thin.
//! 5. Terminator: points where normal · light ≈ 0 → shadow boundary
//!    → Role::Hatch boundary / Role::Accent.

use crate::construct::{Brush, Color, Mark, Path, Role, V2};
use crate::construct::fieldlang::F;

/// A detected line distinction with its assigned role and strength.
#[derive(Clone, Debug)]
pub struct LineDistinction {
    pub p: V2,
    pub role: Role,
    pub strength: f32, // 0..1, how confident the selection is
}

/// Parameters for line selection. These are the search knobs.
#[derive(Clone, Debug)]
pub struct LineSelectParams {
    /// Min normal·view for a point to qualify as outer contour.
    pub contour_view_min: f32,
    /// Curvature magnitude threshold for suggestive contours (|κ|).
    pub suggestive_kappa_min: f32,
    /// Curvature magnitude threshold for apparent ridges (|κ|).
    pub ridge_kappa_min: f32,
    /// Gradient magnitude threshold for interior creases.
    pub crease_grad_min: f32,
    /// Terminator band width around normal·light = 0.
    pub terminator_band: f32,
    /// Contour stroke width.
    pub contour_width: f32,
    /// Interior/accent stroke width.
    pub fine_width: f32,
}

impl Default for LineSelectParams {
    fn default() -> Self {
        Self {
            contour_view_min: 0.3,
            suggestive_kappa_min: 0.02,
            ridge_kappa_min: 0.04,
            crease_grad_min: 0.15,
            terminator_band: 0.05,
            contour_width: 2.5,
            fine_width: 1.0,
        }
    }
}

/// Select line distinctions from a field over a bounding box.
pub fn select_lines(
    f: &F,
    bounds: (f32, f32, f32, f32),
    step: f32,
    view_dir: V2,
    light: V2,
    params: &LineSelectParams,
) -> Vec<LineDistinction> {
    let (x0, y0, x1, y1) = bounds;
    let nx = ((x1 - x0) / step).ceil() as usize;
    let ny = ((y1 - y0) / step).ceil() as usize;
    if nx == 0 || ny == 0 {
        return Vec::new();
    }

    // Sample field and gradient on grid.
    let gw = nx + 1;
    let mut field = vec![0.0f32; gw * (ny + 1)];
    let mut gradx = vec![0.0f32; gw * (ny + 1)];
    let mut grady = vec![0.0f32; gw * (ny + 1)];
    let mut kappa = vec![0.0f32; gw * (ny + 1)];

    for j in 0..=ny {
        let y = y0 + j as f32 * step;
        for i in 0..=gw - 1 {
            let x = x0 + i as f32 * step;
            let idx = j * gw + i;
            field[idx] = f.eval(V2::new(x, y));
            let g = f.grad(V2::new(x, y));
            gradx[idx] = g.x;
            grady[idx] = g.y;
            kappa[idx] = f.curvature(V2::new(x, y));
        }
    }

    let mut out: Vec<LineDistinction> = Vec::new();

    // Walk zero crossings on horizontal edges (i, j) -> (i+1, j).
    for j in 0..ny {
        for i in 0..nx {
            let a_idx = j * gw + i;
            let b_idx = j * gw + i + 1;
            let fa = field[a_idx];
            let fb = field[b_idx];
            if fa == 0.0 || fb == 0.0 || fa * fb > 0.0 {
                continue;
            }
            let t = fa / (fa - fb);
            let px = x0 + (i as f32 + t) * step;
            let py = y0 + j as f32 * step;
            let p = V2::new(px, py);

            // Interpolate normal, curvature at crossing.
            let gx = gradx[a_idx] * (1.0 - t) + gradx[b_idx] * t;
            let gy = grady[a_idx] * (1.0 - t) + grady[b_idx] * t;
            let g_len = (gx * gx + gy * gy).sqrt();
            if g_len < 1e-6 {
                continue;
            }
            let nx_ = gx / g_len;
            let ny_ = gy / g_len;
            let k = kappa[a_idx] * (1.0 - t) + kappa[b_idx] * t;

            let view_dot = nx_ * view_dir.x + ny_ * view_dir.y;
            let light_dot = nx_ * light.x + ny_ * light.y;

            // 1. Outer contour: zero crossing facing viewer.
            if view_dot > params.contour_view_min {
                out.push(LineDistinction {
                    p,
                    role: Role::Contour,
                    strength: (view_dot.clamp(0.0, 1.0) * (1.0 + k.abs()).min(2.0)).clamp(0.0, 1.0),
                });
            }

            // 2. Suggestive contour: radial curvature crosses zero.
            if k.abs() > params.suggestive_kappa_min && view_dot > 0.0 {
                out.push(LineDistinction {
                    p,
                    role: Role::Accent,
                    strength: (k.abs().min(0.1) / 0.1).clamp(0.0, 1.0),
                });
            }

            // 3. Apparent ridge: local max of |curvature|.
            if k.abs() > params.ridge_kappa_min {
                out.push(LineDistinction {
                    p,
                    role: Role::Contour,
                    strength: (k.abs().min(0.1) / 0.1).clamp(0.0, 1.0) * 0.6,
                });
            }

            // 5. Terminator: normal perpendicular to light.
            if light_dot.abs() < params.terminator_band {
                out.push(LineDistinction {
                    p,
                    role: Role::Hatch,
                    strength: (1.0 - light_dot.abs() / params.terminator_band).clamp(0.0, 1.0),
                });
            }
        }
    }

    // 4. Interior creases: |∇f| local maxima inside the field.
    for j in 1..ny {
        for i in 1..nx {
            let idx = j * gw + i;
            if field[idx] >= 0.0 {
                continue; // outside
            }
            let gx = gradx[idx];
            let gy = grady[idx];
            let g_mag = (gx * gx + gy * gy).sqrt();
            if g_mag < params.crease_grad_min {
                continue;
            }
            // Local maximum check against 8 neighbors.
            let mut is_max = true;
            for dj in -1..=1 {
                for di in -1..=1 {
                    if dj == 0 && di == 0 {
                        continue;
                    }
                    let ni = i as i32 + di;
                    let nj = j as i32 + dj;
                    if ni < 0 || nj < 0 || ni >= gw as i32 || nj >= ny as i32 {
                        continue;
                    }
                    let nidx = nj as usize * gw + ni as usize;
                    let ngx = gradx[nidx];
                    let ngy = grady[nidx];
                    let ng_mag = (ngx * ngx + ngy * ngy).sqrt();
                    if ng_mag > g_mag {
                        is_max = false;
                    }
                }
            }
            if is_max {
                out.push(LineDistinction {
                    p: V2::new(x0 + i as f32 * step, y0 + j as f32 * step),
                    role: Role::Interior,
                    strength: (g_mag.min(0.5) / 0.5).clamp(0.0, 1.0),
                });
            }
        }
    }

    out
}

/// Group nearby distinctions of the same role into stroke marks.
/// Sorts points along the contour and chains adjacent ones.
pub fn distinctions_to_marks(
    distinctions: &[LineDistinction],
    params: &LineSelectParams,
) -> Vec<Mark> {
    let mut by_role: Vec<(Role, Vec<V2>)> = Vec::new();
    for d in distinctions {
        if let Some((_, pts)) = by_role.iter_mut().find(|(r, _)| *r == d.role) {
            pts.push(d.p);
        } else {
            by_role.push((d.role, vec![d.p]));
        }
    }

    let mut marks = Vec::new();
    for (role, pts) in by_role {
        if pts.len() < 2 {
            continue;
        }
        // Chain points by nearest-neighbor greedy (simple contour following).
        let mut used = vec![false; pts.len()];
        let mut chains: Vec<Vec<V2>> = Vec::new();
        for s in 0..pts.len() {
            if used[s] {
                continue;
            }
            let mut chain = Vec::new();
            let mut cur = s;
            used[cur] = true;
            chain.push(pts[cur]);
            loop {
                let mut best = None;
                let mut best_dist = f32::INFINITY;
                for t in 0..pts.len() {
                    if used[t] {
                        continue;
                    }
                    let d = pts[cur].sub(pts[t]).len();
                    if d < best_dist && d < step_chain() {
                        best = Some(t);
                        best_dist = d;
                    }
                }
                match best {
                    Some(t) => {
                        used[t] = true;
                        chain.push(pts[t]);
                        cur = t;
                    }
                    None => break,
                }
            }
            if chain.len() >= 2 {
                chains.push(chain);
            }
        }

        let width = match role {
            Role::Contour => params.contour_width,
            _ => params.fine_width,
        };
        let color = [0.95, 0.90, 0.80, 1.0]; // ink color, overridden by caller if needed
        for chain in chains {
            let path = Path::open_spline(&chain);
            marks.push(Mark::contour(path, width, color).with_role(role));
        }
    }
    marks
}

fn step_chain() -> f32 {
    6.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::fieldlang::F;

    #[test]
    fn circle_selects_contour() {
        let c = F::circle(V2::new(50.0, 50.0), 30.0);
        let params = LineSelectParams::default();
        let dists = select_lines(
            &c,
            (20.0, 20.0, 80.0, 80.0),
            1.0,
            V2::new(0.0, -1.0),
            V2::new(-0.5, -0.5),
            &params,
        );
        assert!(!dists.is_empty());
        let contours: Vec<_> = dists.iter().filter(|d| matches!(d.role, Role::Contour)).collect();
        assert!(!contours.is_empty());
    }

    #[test]
    fn params_default_sane() {
        let p = LineSelectParams::default();
        assert!(p.contour_view_min > 0.0 && p.contour_view_min < 1.0);
        assert!(p.contour_width > p.fine_width);
    }
}
