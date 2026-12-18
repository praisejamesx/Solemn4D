//! Skeleton derivation from a scalar field.
//!
//! The skeleton is not authored: it is the medial axis of the form. We
//! rasterize the field, thin the inside mask (Zhang-Suen), and trace the
//! resulting one-pixel graph into bones, branch points and free ends. Every
//! point returned is in design space.
//!
//! This is deliberately generic. A capsule yields its own axis, a limb field
//! yields the limb's bones, and a whole-body field yields the body graph. No
//! joint names, no subject knowledge, no hand-placed coordinates.

use crate::construct::field::thin;
use crate::construct::fieldlang::F;
use crate::construct::V2;

#[derive(Clone, Debug, Default)]
pub struct Skeleton {
    /// Polyline bones, each ordered from one end to the other.
    pub bones: Vec<Vec<V2>>,
    /// Branch points (clustered junctions of the medial graph).
    pub joints: Vec<V2>,
    /// Free ends of the medial graph (fingertips, feet, crown, ...).
    pub endpoints: Vec<V2>,
    /// Sampling step used to derive the graph.
    pub step: f32,
}

impl Skeleton {
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty() && self.joints.is_empty() && self.endpoints.is_empty()
    }

    /// Total polyline length of all bones.
    pub fn length(&self) -> f32 {
        self.bones
            .iter()
            .map(|b| {
                b.windows(2)
                    .map(|w| w[1].sub(w[0]).len())
                    .sum::<f32>()
            })
            .sum()
    }
}

const NB: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Derive the medial-axis skeleton of `f` over `bounds` at `step` pixels.
pub fn skeleton_from_field(f: &F, bounds: (f32, f32, f32, f32), step: f32) -> Skeleton {
    let (x0, y0, x1, y1) = bounds;
    let step = step.max(0.75);
    if x1 <= x0 || y1 <= y0 {
        return Skeleton { step, ..Default::default() };
    }
    let w = (((x1 - x0) / step).ceil() as usize).max(1);
    let h = (((y1 - y0) / step).ceil() as usize).max(1);
    if w < 4 || h < 4 || w > 1600 || h > 1600 {
        return Skeleton { step, ..Default::default() };
    }

    // Sample the inside mask at pixel centres.
    let mut mask = vec![false; w * h];
    for j in 0..h {
        let y = y0 + (j as f32 + 0.5) * step;
        for i in 0..w {
            let x = x0 + (i as f32 + 0.5) * step;
            mask[j * w + i] = f.eval(V2::new(x, y)) < 0.0;
        }
    }
    let sk = thin(&mask, w, h);
    let mut on = vec![false; w * h];
    for (i, v) in sk.iter().enumerate() {
        on[i] = *v;
    }

    let idx = |i: usize, j: usize| j * w + i;
    let deg = |i: usize, j: usize| -> u8 {
        let mut d = 0u8;
        for (dx, dy) in NB {
            let nx = i as i32 + dx;
            let ny = j as i32 + dy;
            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                if on[idx(nx as usize, ny as usize)] {
                    d += 1;
                }
            }
        }
        d
    };

    let mut endpoints_px: Vec<(usize, usize)> = Vec::new();
    let mut junctions_px: Vec<(usize, usize)> = Vec::new();
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            if !on[idx(i, j)] {
                continue;
            }
            match deg(i, j) {
                1 => endpoints_px.push((i, j)),
                d if d >= 3 => junctions_px.push((i, j)),
                _ => {}
            }
        }
    }

    let mut visited = vec![false; w * h];
    let mut bones_px: Vec<Vec<(usize, usize)>> = Vec::new();

    // Walk from a start pixel, following unvisited non-junction pixels.
    let walk = |start: (usize, usize),
                first: Option<(usize, usize)>,
                visited: &mut Vec<bool>,
                on: &Vec<bool>|
     -> Vec<(usize, usize)> {
        let mut chain = vec![start];
        let mut prev = start;
        let mut cur = match first {
            Some(p) => p,
            None => return chain,
        };
        let junction = |p: (usize, usize)| {
            let mut d = 0u8;
            for (dx, dy) in NB {
                let nx = p.0 as i32 + dx;
                let ny = p.1 as i32 + dy;
                if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                    if on[idx(nx as usize, ny as usize)] {
                        d += 1;
                    }
                }
            }
            d >= 3
        };
        let mut guard = 0;
        loop {
            chain.push(cur);
            guard += 1;
            if guard > w * h + 8 {
                break;
            }
            if junction(cur) {
                break;
            }
            visited[idx(cur.0, cur.1)] = true;
            let mut next = None;
            for (dx, dy) in NB {
                let nx = cur.0 as i32 + dx;
                let ny = cur.1 as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let p = (nx as usize, ny as usize);
                if p == prev || !on[idx(p.0, p.1)] || visited[idx(p.0, p.1)] {
                    continue;
                }
                next = Some(p);
                break;
            }
            match next {
                Some(n) => {
                    prev = cur;
                    cur = n;
                }
                None => break,
            }
            if cur == start {
                break;
            }
        }
        chain
    };

    // Branches that begin at a free end.
    for &e in &endpoints_px {
        if visited[idx(e.0, e.1)] {
            continue;
        }
        visited[idx(e.0, e.1)] = true;
        let mut first = None;
        for (dx, dy) in NB {
            let nx = e.0 as i32 + dx;
            let ny = e.1 as i32 + dy;
            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                let p = (nx as usize, ny as usize);
                if on[idx(p.0, p.1)] {
                    first = Some(p);
                    break;
                }
            }
        }
        let chain = walk(e, first, &mut visited, &on);
        if chain.len() >= 2 {
            bones_px.push(chain);
        }
    }

    // Branches that begin at a junction.
    for &j in &junctions_px {
        for (dx, dy) in NB {
            let nx = j.0 as i32 + dx;
            let ny = j.1 as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let p = (nx as usize, ny as usize);
            if !on[idx(p.0, p.1)] || visited[idx(p.0, p.1)] {
                continue;
            }
            let mut chain = vec![j];
            chain.extend(walk(j, Some(p), &mut visited, &on).into_iter().skip(1));
            if chain.len() >= 2 {
                bones_px.push(chain);
            }
        }
    }

    // Whatever is left is a closed loop with no junctions.
    for j in 0..h {
        for i in 0..w {
            if !on[idx(i, j)] || visited[idx(i, j)] {
                continue;
            }
            visited[idx(i, j)] = true;
            let mut chain = vec![(i, j)];
            let mut prev = (i, j);
            let mut cur = (i, j);
            let mut guard = 0;
            loop {
                guard += 1;
                if guard > w * h + 8 {
                    break;
                }
                let mut next = None;
                for (dx, dy) in NB {
                    let nx = cur.0 as i32 + dx;
                    let ny = cur.1 as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let p = (nx as usize, ny as usize);
                    if p == prev || !on[idx(p.0, p.1)] {
                        continue;
                    }
                    next = Some(p);
                    break;
                }
                match next {
                    Some(n) => {
                        prev = cur;
                        cur = n;
                        if visited[idx(n.0, n.1)] {
                            break;
                        }
                        visited[idx(n.0, n.1)] = true;
                        chain.push(n);
                    }
                    None => break,
                }
            }
            if chain.len() >= 3 {
                chain.push(chain[0]);
                bones_px.push(chain);
            }
        }
    }

    // World-space conversion, simplification and deterministic ordering.
    let world = |p: (usize, usize)| {
        V2::new(
            x0 + (p.0 as f32 + 0.5) * step,
            y0 + (p.1 as f32 + 0.5) * step,
        )
    };

    let mut bones: Vec<Vec<V2>> = Vec::new();
    for c in &bones_px {
        let pts: Vec<V2> = c.iter().map(|&p| world(p)).collect();
        let pts = rdp(&pts, step * 1.35);
        if pts.len() < 2 {
            continue;
        }
        let len: f32 = pts.windows(2).map(|w| w[1].sub(w[0]).len()).sum();
        if len >= step * 2.0 {
            bones.push(pts);
        }
    }
    bones.sort_by(|a, b| {
        let ka = (a[0].x, a[0].y, a[a.len() - 1].x, a[a.len() - 1].y);
        let kb = (b[0].x, b[0].y, b[b.len() - 1].x, b[b.len() - 1].y);
        ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
    });

    // Cluster adjacent junction pixels.
    let mut seen = vec![false; w * h];
    let mut joints: Vec<V2> = Vec::new();
    for &j in &junctions_px {
        if seen[idx(j.0, j.1)] {
            continue;
        }
        let mut stack = vec![j];
        seen[idx(j.0, j.1)] = true;
        let mut sum = V2::ZERO;
        let mut n = 0.0;
        while let Some(p) = stack.pop() {
            sum = sum.add(world(p));
            n += 1.0;
            for (dx, dy) in NB {
                let nx = p.0 as i32 + dx;
                let ny = p.1 as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let q = (nx as usize, ny as usize);
                if on[idx(q.0, q.1)] && !seen[idx(q.0, q.1)] {
                    let d = deg(q.0, q.1);
                    if d >= 3 {
                        seen[idx(q.0, q.1)] = true;
                        stack.push(q);
                    }
                }
            }
        }
        if n > 0.0 {
            joints.push(sum.mul(1.0 / n));
        }
    }
    joints.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    joints.dedup_by(|a, b| a.sub(*b).len() < step * 1.5);

    let mut endpoints: Vec<V2> = endpoints_px.iter().map(|&p| world(p)).collect();
    endpoints.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    endpoints.dedup_by(|a, b| a.sub(*b).len() < step * 2.0);

    Skeleton { bones, joints, endpoints, step }
}

/// Ramer-Douglas-Peucker simplification (iterative stack).
fn rdp(pts: &[V2], eps: f32) -> Vec<V2> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let pa = pts[a];
        let pb = pts[b];
        let ab = pb.sub(pa);
        let l = ab.len().max(1e-6);
        let mut best = 0.0f32;
        let mut bi = a;
        for i in a + 1..b {
            let d = (pts[i].sub(pa).cross(ab) / l).abs();
            if d > best {
                best = d;
                bi = i;
            }
        }
        if best > eps {
            keep[bi] = true;
            stack.push((a, bi));
            stack.push((bi, b));
        }
    }
    pts.iter()
        .enumerate()
        .filter_map(|(i, p)| if keep[i] { Some(*p) } else { None })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsule_skeleton_is_its_axis() {
        let f = F::capsule(V2::new(100.0, 100.0), V2::new(300.0, 100.0), 30.0);
        let sk = skeleton_from_field(&f, (40.0, 40.0, 360.0, 160.0), 2.0);
        assert!(!sk.is_empty());
        assert!(sk.bones.iter().any(|b| b.len() >= 2));
        let longest = sk.bones.iter().map(|b| {
            b.windows(2).map(|w| w[1].sub(w[0]).len()).sum::<f32>()
        }).fold(0.0f32, f32::max);
        assert!(longest > 140.0, "axis too short: {longest}");
        assert!(sk.endpoints.len() >= 2);
        // The axis stays near the capsule centre line.
        for b in &sk.bones {
            for p in b {
                assert!((p.y - 100.0).abs() < 12.0, "bone wandered off axis: {p:?}");
            }
        }
    }

    #[test]
    fn plus_field_has_junction_and_four_ends() {
        let h = F::capsule(V2::new(80.0, 200.0), V2::new(320.0, 200.0), 24.0);
        let v = F::capsule(V2::new(200.0, 80.0), V2::new(200.0, 320.0), 24.0);
        let f = F::union(vec![h, v]);
        let sk = skeleton_from_field(&f, (20.0, 20.0, 380.0, 380.0), 2.0);
        assert!(sk.joints.len() >= 1, "no junction: {sk:?}");
        assert!(sk.endpoints.len() >= 4, "ends: {}", sk.endpoints.len());
        assert!(sk.bones.len() >= 4, "bones: {}", sk.bones.len());
    }

    #[test]
    fn derivation_is_deterministic() {
        let f = F::ellipse(V2::new(200.0, 160.0), 90.0, 120.0, 0.3);
        let a = skeleton_from_field(&f, (60.0, 20.0, 340.0, 300.0), 3.0);
        let b = skeleton_from_field(&f, (60.0, 20.0, 340.0, 300.0), 3.0);
        assert_eq!(a.bones.len(), b.bones.len());
        assert_eq!(a.joints.len(), b.joints.len());
        for (x, y) in a.bones.iter().zip(b.bones.iter()) {
            assert_eq!(x.len(), y.len());
            for (p, q) in x.iter().zip(y.iter()) {
                assert!((p.x - q.x).abs() < 1e-6 && (p.y - q.y).abs() < 1e-6);
            }
        }
    }
}
