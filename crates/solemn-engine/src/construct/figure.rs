//! Jointed figure construct: named joints (points) + bones with rest lengths.
//! Solved into concrete poses by the existing constraint solver.
//!
//! Pose angles are applied as forward kinematics around each joint's parent,
//! then bone rest-length constraints refine the result.

use crate::construct::{Distinction, Path, V2};

pub const JOINTS: usize = 14;

// ────────────────────────────────────────────────────────────────────────────
// Joint definition
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Head,
    Neck,
    LShoulder,
    RShoulder,
    LElbow,
    RElbow,
    LHand,
    RHand,
    LHip,
    RHip,
    LKnee,
    RKnee,
    LFoot,
    RFoot,
}

impl Joint {
    pub fn name(self) -> &'static str {
        match self {
            Joint::Head => "head",
            Joint::Neck => "neck",
            Joint::LShoulder => "l_shoulder",
            Joint::RShoulder => "r_shoulder",
            Joint::LElbow => "l_elbow",
            Joint::RElbow => "r_elbow",
            Joint::LHand => "l_hand",
            Joint::RHand => "r_hand",
            Joint::LHip => "l_hip",
            Joint::RHip => "r_hip",
            Joint::LKnee => "l_knee",
            Joint::RKnee => "r_knee",
            Joint::LFoot => "l_foot",
            Joint::RFoot => "r_foot",
        }
    }

    pub fn from_usize(i: usize) -> Joint {
        match i {
            0 => Joint::Head,
            1 => Joint::Neck,
            2 => Joint::LShoulder,
            3 => Joint::RShoulder,
            4 => Joint::LElbow,
            5 => Joint::RElbow,
            6 => Joint::LHand,
            7 => Joint::RHand,
            8 => Joint::LHip,
            9 => Joint::RHip,
            10 => Joint::LKnee,
            11 => Joint::RKnee,
            12 => Joint::LFoot,
            13 => Joint::RFoot,
            _ => Joint::Neck,
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Figure — the solvable skeleton
// ────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Bone {
    pub a: Joint,
    pub b: Joint,
    pub rest_len: f32,
}

#[derive(Clone, Debug)]
pub struct Figure {
    pub joints: [V2; JOINTS],
    pub bones: Vec<Bone>,
    /// Per-joint rotation angle (radians) applied around its parent for posing.
    pub pose: [f32; JOINTS],
}

impl Figure {
    pub fn neutral(height: f32) -> Self {
        Self::with_pose(height, &[0.0; JOINTS])
    }

    pub fn with_pose(height: f32, pose: &[f32; JOINTS]) -> Self {
        let hx = height * 0.5;

        // Rest bind pose (y down).
        let mut bind = [V2::ZERO; JOINTS];
        bind[Joint::Head as usize] = V2::new(hx, height * 0.095);
        bind[Joint::Neck as usize] = V2::new(hx, height * 0.19);
        bind[Joint::LShoulder as usize] = V2::new(hx - height * 0.13, height * 0.26);
        bind[Joint::RShoulder as usize] = V2::new(hx + height * 0.13, height * 0.26);
        bind[Joint::LElbow as usize] = V2::new(hx - height * 0.34, height * 0.44);
        bind[Joint::RElbow as usize] = V2::new(hx + height * 0.34, height * 0.44);
        bind[Joint::LHand as usize] = V2::new(hx - height * 0.44, height * 0.60);
        bind[Joint::RHand as usize] = V2::new(hx + height * 0.44, height * 0.60);
        bind[Joint::LHip as usize] = V2::new(hx - height * 0.10, height * 0.46);
        bind[Joint::RHip as usize] = V2::new(hx + height * 0.10, height * 0.46);
        bind[Joint::LKnee as usize] = V2::new(hx - height * 0.12, height * 0.72);
        bind[Joint::RKnee as usize] = V2::new(hx + height * 0.12, height * 0.72);
        bind[Joint::LFoot as usize] = V2::new(hx - height * 0.11, height * 0.94);
        bind[Joint::RFoot as usize] = V2::new(hx + height * 0.11, height * 0.94);

        // Parent map for FK posing.
        let parent: [Option<Joint>; JOINTS] = [
            Some(Joint::Neck),    // head
            None,                 // neck (root)
            Some(Joint::Neck),    // l_shoulder
            Some(Joint::Neck),    // r_shoulder
            Some(Joint::LShoulder), // l_elbow
            Some(Joint::RShoulder), // r_elbow
            Some(Joint::LElbow),  // l_hand
            Some(Joint::RElbow),  // r_hand
            Some(Joint::Neck),    // l_hip (torso hinge)
            Some(Joint::Neck),    // r_hip
            Some(Joint::LHip),    // l_knee
            Some(Joint::RHip),    // r_knee
            Some(Joint::LKnee),   // l_foot
            Some(Joint::RKnee),   // r_foot
        ];

        let mut joints = bind;
        // Apply pose angles around each joint's parent (FK, root first).
        for j in 0..JOINTS {
            let jt = Joint::from_usize(j);
            if let Some(p) = parent[j] {
                let angle = pose[j];
                let (s, c) = angle.sin_cos();
                let rel = bind[jt as usize].sub(bind[p as usize]);
                let rotated = V2::new(rel.x * c - rel.y * s, rel.x * s + rel.y * c);
                joints[j] = bind[p as usize].add(rotated);
            }
        }

        let head_neck = bind[Joint::Head as usize].sub(bind[Joint::Neck as usize]).len();
        let neck_sh = bind[Joint::Neck as usize].sub(bind[Joint::LShoulder as usize]).len();
        let sh_elb = bind[Joint::LShoulder as usize].sub(bind[Joint::LElbow as usize]).len();
        let elb_hand = bind[Joint::LElbow as usize].sub(bind[Joint::LHand as usize]).len();
        let sh_hip = bind[Joint::LShoulder as usize].sub(bind[Joint::LHip as usize]).len();
        let hip_knee = bind[Joint::LHip as usize].sub(bind[Joint::LKnee as usize]).len();
        let knee_foot = bind[Joint::LKnee as usize].sub(bind[Joint::LFoot as usize]).len();

        let bones = vec![
            Bone { a: Joint::Head, b: Joint::Neck, rest_len: head_neck },
            Bone { a: Joint::Neck, b: Joint::LShoulder, rest_len: neck_sh },
            Bone { a: Joint::Neck, b: Joint::RShoulder, rest_len: neck_sh },
            Bone { a: Joint::LShoulder, b: Joint::LElbow, rest_len: sh_elb },
            Bone { a: Joint::RShoulder, b: Joint::RElbow, rest_len: sh_elb },
            Bone { a: Joint::LElbow, b: Joint::LHand, rest_len: elb_hand },
            Bone { a: Joint::RElbow, b: Joint::RHand, rest_len: elb_hand },
            Bone { a: Joint::LShoulder, b: Joint::LHip, rest_len: sh_hip },
            Bone { a: Joint::RShoulder, b: Joint::RHip, rest_len: sh_hip },
            Bone { a: Joint::LHip, b: Joint::RHip, rest_len: height * 0.20 },
            Bone { a: Joint::LHip, b: Joint::LKnee, rest_len: hip_knee },
            Bone { a: Joint::RHip, b: Joint::RKnee, rest_len: hip_knee },
            Bone { a: Joint::LKnee, b: Joint::LFoot, rest_len: knee_foot },
            Bone { a: Joint::RKnee, b: Joint::RFoot, rest_len: knee_foot },
        ];

        Self { joints, bones, pose: *pose }
    }

    pub fn joint(&self, j: Joint) -> V2 {
        self.joints[j as usize]
    }
}

/// Tapered capsule tube between two joints (limb).
pub fn limb_tube(a: V2, b: V2, ra: f32, rb: f32) -> Path {
    let d = b.sub(a);
    let len = d.len().max(1e-3);
    let dir = d.mul(1.0 / len);
    let n = dir.perp();
    let cap = 14;
    let mut pts: Vec<V2> = Vec::new();
    for k in 0..=cap {
        let ang = std::f32::consts::PI * (k as f32 / cap as f32);
        pts.push(a.add(n.mul(ra * ang.cos())).sub(dir.mul(ra * ang.sin())));
    }
    pts.push(b.sub(n.mul(rb)));
    for k in 0..=cap {
        let ang = std::f32::consts::PI * (k as f32 / cap as f32);
        pts.push(b.add(n.mul(-rb * ang.cos())).add(dir.mul(rb * ang.sin())));
    }
    Path::polygon(&pts)
}

/// Torso mass: shoulders → hips quad, closed spline.
pub fn torso_path(f: &Figure, width_scale: f32) -> Path {
    let ls = f.joint(Joint::LShoulder);
    let rs = f.joint(Joint::RShoulder);
    let lh = f.joint(Joint::LHip);
    let rh = f.joint(Joint::RHip);
    let mid_sh = ls.add(rs).mul(0.5);
    let mid_hp = lh.add(rh).mul(0.5);
    let to_hip = mid_hp.sub(mid_sh).norm();
    let to_side = to_hip.perp();
    let sh_w = ls.sub(rs).len() * 0.5 * width_scale;
    let hp_w = lh.sub(rh).len() * 0.5 * width_scale;
    Path::closed_spline(&[
        mid_sh.sub(to_side.mul(sh_w)),
        mid_sh.add(to_side.mul(sh_w)),
        mid_hp.add(to_side.mul(hp_w)),
        mid_hp.sub(to_side.mul(hp_w)),
    ])
}

/// Head mass: circle centered on the head joint.
pub fn head_path(f: &Figure, radius: f32) -> Path {
    Path::ellipse(f.joint(Joint::Head), radius, radius)
}
