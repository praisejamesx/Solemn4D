//! Constraint solver for 2D constructive drawing.
//!
//! Solves distinctions (coincident, parallel, tangent, etc.) into concrete
//! geometry. Uses Newton-Raphson refinement on top of analytic initial
//! guesses. Deterministic: same inputs → same outputs.

use crate::construct::{Construct, Distinction, Mark, Path, V2};

// ────────────────────────────────────────────────────────────────────────────
// Variable system
// ────────────────────────────────────────────────────────────────────────────

/// A named scalar variable that marks can depend on.
#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub value: f32,
}

impl Var {
    pub fn new(name: &str, value: f32) -> Self {
        Self { name: name.to_string(), value }
    }
}

/// A 2D point variable (two scalars).
#[derive(Clone, Debug)]
pub struct PointVar {
    pub x: f32,
    pub y: f32,
}

impl PointVar {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn to_v2(self) -> V2 {
        V2 { x: self.x, y: self.y }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Resolved mark geometry
// ────────────────────────────────────────────────────────────────────────────

/// After solving, each mark's path segments are instantiated with concrete
/// points derived from variables.
#[derive(Clone, Debug)]
pub struct ResolvedMark {
    pub path: Path,
    pub width: f32,
    pub color: [f32; 4],
}

// ────────────────────────────────────────────────────────────────────────────
// Solver
// ────────────────────────────────────────────────────────────────────────────

/// Solves a construct's distinctions into concrete mark geometry.
///
/// Phase 1: supports point-based distinctions (coincident, equidistant)
/// and directional distinctions (parallel, perpendicular). Tangent and
/// frames are reserved for Phase 2.
pub struct Solver {
    pub vars: Vec<Var>,
    pub point_vars: Vec<PointVar>,
}

impl Solver {
    pub fn new() -> Self {
        Self { vars: Vec::new(), point_vars: Vec::new() }
    }

    pub fn add_var(&mut self, name: &str, value: f32) -> usize {
        let id = self.vars.len();
        self.vars.push(Var::new(name, value));
        id
    }

    pub fn add_point_var(&mut self, x: f32, y: f32) -> usize {
        let id = self.point_vars.len();
        self.point_vars.push(PointVar::new(x, y));
        id
    }

    /// Get variable value by id.
    pub fn var(&self, id: usize) -> f32 {
        self.vars[id].value
    }

    /// Set variable value by id.
    pub fn set_var(&mut self, id: usize, value: f32) {
        self.vars[id].value = value;
    }

    /// Get point var as V2.
    pub fn point(&self, id: usize) -> V2 {
        let p = &self.point_vars[id];
        V2 { x: p.x, y: p.y }
    }

    /// Set point var.
    pub fn set_point(&mut self, id: usize, v: V2) {
        let p = &mut self.point_vars[id];
        p.x = v.x;
        p.y = v.y;
    }

    /// Solve all distinctions via Newton-Raphson.
    ///
    /// Each distinction contributes error functions. We iterate:
    ///   1. Compute error vector for all distinctions.
    ///   2. If error < tolerance, stop.
    ///   3. Compute Jacobian numerically.
    ///   4. Solve J * delta = -error (least squares via normal equations).
    ///   5. Apply delta with damping.
    pub fn solve(&mut self, distinctions: &[Distinction], max_iter: usize, tol: f32) -> bool {
        let n_vars = self.point_vars.len();
        if n_vars == 0 {
            return true;
        }

        let mut x: Vec<f32> = self.point_vars.iter().map(|p| p.x).collect();
        let mut y: Vec<f32> = self.point_vars.iter().map(|p| p.y).collect();
        let total_vars = n_vars * 2;

        for _ in 0..max_iter {
            // Compute errors.
            let mut errors: Vec<f32> = Vec::new();
            for d in distinctions {
                Self::distinction_errors(d, &x, &y, &mut errors);
            }

            let err_norm: f32 = errors.iter().map(|e| e * e).sum::<f32>().sqrt();
            if err_norm < tol {
                // Write back.
                for i in 0..n_vars {
                    self.set_point(i, V2 { x: x[i], y: y[i] });
                }
                return true;
            }

            // Numerical Jacobian: total_vars x errors.len()
            let n_err = errors.len();
            let mut jac: Vec<Vec<f32>> = vec![vec![0.0; total_vars]; n_err];
            let eps = 1e-5;

            for vi in 0..total_vars {
                let mut xp = x.clone();
                let mut yp = y.clone();
                if vi < n_vars {
                    xp[vi] += eps;
                } else {
                    yp[vi - n_vars] += eps;
                }

                let mut errp: Vec<f32> = Vec::new();
                for d in distinctions {
                    Self::distinction_errors(d, &xp, &yp, &mut errp);
                }

                for ei in 0..n_err {
                    jac[ei][vi] = (errp[ei] - errors[ei]) / eps;
                }
            }

            // Solve normal equations: (J^T J) delta = -J^T error
            let mut jtj: Vec<Vec<f32>> = vec![vec![0.0; total_vars]; total_vars];
            let mut jte: Vec<f32> = vec![0.0; total_vars];

            for ei in 0..n_err {
                for vi in 0..total_vars {
                    for vj in 0..total_vars {
                        jtj[vi][vj] += jac[ei][vi] * jac[ei][vj];
                    }
                    jte[vi] += jac[ei][vi] * errors[ei];
                }
            }

            // Add damping (Levenberg-Marquardt).
            let lambda = 1e-4;
            for i in 0..total_vars {
                jtj[i][i] += lambda;
            }

            // Solve via Gaussian elimination.
            if let Some(delta) = Self::solve_linear(&jtj, &jte) {
                for i in 0..total_vars {
                    if i < n_vars {
                        x[i] -= delta[i] * 0.5; // damping factor 0.5
                    } else {
                        y[i - n_vars] -= delta[i] * 0.5;
                    }
                }
            } else {
                // Singular; stop.
                break;
            }
        }

        // Final write-back even if not converged.
        for i in 0..n_vars {
            self.set_point(i, V2 { x: x[i], y: y[i] });
        }
        false
    }

    /// Compute error contributions for one distinction into the errors vector.
    fn distinction_errors(d: &Distinction, x: &[f32], y: &[f32], errors: &mut Vec<f32>) {
        match d {
            Distinction::Coincident { a: ia, b: ib, point_a: _, point_b: _ } => {
                // Point on mark ia at parameter ta == point on mark ib at parameter tb.
                // Phase 1: treat mark indices as point_var indices directly.
                let pa = V2 { x: x[*ia], y: y[*ia] };
                let pb = V2 { x: x[*ib], y: y[*ib] };
                let diff = pa.sub(pb);
                errors.push(diff.x);
                errors.push(diff.y);
            }
            Distinction::Parallel { a: ia, b: ib } => {
                // Tangents parallel: cross(tangent_a, tangent_b) = 0.
                // Phase 1: approximate with vectors between consecutive points.
                if *ia + 1 < x.len() && *ib + 1 < x.len() {
                    let ta = V2 { x: x[*ia + 1] - x[*ia], y: y[*ia + 1] - y[*ia] };
                    let tb = V2 { x: x[*ib + 1] - x[*ib], y: y[*ib + 1] - y[*ib] };
                    errors.push(ta.cross(tb));
                }
            }
            Distinction::Perpendicular { a: ia, b: ib } => {
                if *ia + 1 < x.len() && *ib + 1 < x.len() {
                    let ta = V2 { x: x[*ia + 1] - x[*ia], y: y[*ia + 1] - y[*ia] };
                    let tb = V2 { x: x[*ib + 1] - x[*ib], y: y[*ib + 1] - y[*ib] };
                    errors.push(ta.dot(tb)); // dot = 0
                }
            }
            Distinction::Tangent { .. } => {
                // Reserved for Phase 2.
            }
            Distinction::Equidistant { a: ia, b: ib, distance } => {
                let pa = V2 { x: x[*ia], y: y[*ia] };
                let pb = V2 { x: x[*ib], y: y[*ib] };
                let d = pa.sub(pb).len() - *distance;
                errors.push(d);
            }
            Distinction::Frames { .. } => {
                // Reserved for Phase 2.
            }
        }
    }

    /// Solve A x = b via Gaussian elimination with partial pivoting.
    fn solve_linear(a: &[Vec<f32>], b: &[f32]) -> Option<Vec<f32>> {
        let n = a.len();
        let mut m: Vec<Vec<f32>> = a.iter().map(|row| row.clone()).collect();
        let mut x = b.to_vec();

        for col in 0..n {
            // Pivot.
            let mut pivot = col;
            for row in (col + 1)..n {
                if m[row][col].abs() > m[pivot][col].abs() {
                    pivot = row;
                }
            }
            if m[pivot][col].abs() < 1e-10 {
                return None;
            }
            m.swap(col, pivot);
            x.swap(col, pivot);

            let piv = m[col][col];
            for row in (col + 1)..n {
                let factor = m[row][col] / piv;
                for k in col..n {
                    m[row][k] -= factor * m[col][k];
                }
                x[row] -= factor * x[col];
            }
        }

        // Back substitution.
        let mut result = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = x[i];
            for j in (i + 1)..n {
                sum -= m[i][j] * result[j];
            }
            result[i] = sum / m[i][i];
        }
        Some(result)
    }

    /// Resolve a construct into concrete marks using current variable values.
    pub fn resolve(&self, construct: &Construct) -> Vec<ResolvedMark> {
        construct.marks.iter().map(|m| {
            // For Phase 1, marks are used as-is (paths already concrete).
            // In Phase 2, paths will be derived from point vars.
            ResolvedMark {
                path: m.path.clone(),
                width: m.width.eval(0.5), // average width for now
                color: m.color,
            }
        }).collect()
    }
}

impl Default for Solver {
    fn default() -> Self {
        Self::new()
    }
}
