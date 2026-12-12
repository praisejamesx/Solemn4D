//! Canon-validation regression tests.
//!
//! Locks in the constructive proportion canon so no future change silently
//! drifts head/figure geometry away from the Loomis standard:
//!   head: eye line ~52%, nose ~75%, mouth ~87.5% of head height
//!   figure: neck/shoulders ~1.12, chest ~2.02, waist ~3.02, hips ~3.92,
//!           knee ~5.67, ankle ~7.67, feet ~7.85 heads down; stature ~8 heads
//!
//! These assert on the *persistent anchor table* (`doc.anchors`), not on
//! transient raster pixels, so they survive refactors of the render path.

use solemn_engine::command;
use solemn_engine::document::Document;
use serde_json::{json, Value};

fn apply(doc: &mut Document, tool: &str, params: Value) -> Value {
    command::apply(doc, tool, &params)
        .unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}

fn pt(doc: &Document, name: &str) -> [f32; 2] {
    doc.anchors
        .get(name)
        .copied()
        .unwrap_or_else(|| panic!("anchor '{name}' not registered"))
}

fn frac(doc: &Document, head_top: &str, target: &str) -> f32 {
    let t = pt(doc, head_top);
    let b = pt(doc, target);
    (b[1] - t[1]).abs()
}

#[test]
fn head_proportions_match_loomis_canon() {
    let mut doc = Document::new("CANON_HEAD");
    let layer = doc.add_layer(Some(String::from("CONSTRUCTION")));

    apply(
        &mut doc,
        "construction_head",
        json!({"layer": layer, "cx": 540.0, "cy": 360.0, "scale": 120.0, "width": 1.0}),
    );

    let head_top = pt(&doc, "head_top");
    let chin = pt(&doc, "chin");
    let head_h = (chin[1] - head_top[1]).abs();
    assert!(head_h > 1.0, "head height should be non-zero, got {head_h}");

    let eye_l = pt(&doc, "eye_l");
    let eye_r = pt(&doc, "eye_r");
    let nose = pt(&doc, "nose");
    let mouth = pt(&doc, "mouth");
    let eye_y = (eye_l[1] + eye_r[1]) / 2.0;

    // eye line ~52% of head height
    let eye_frac = (eye_y - head_top[1]) / head_h;
    assert!(
        (eye_frac - 0.52).abs() < 0.02,
        "eye line at {:.3} heads (expected ~0.52)",
        eye_frac
    );
    // nose ~75%
    let nose_frac = (nose[1] - head_top[1]) / head_h;
    assert!(
        (nose_frac - 0.75).abs() < 0.02,
        "nose at {:.3} heads (expected ~0.75)",
        nose_frac
    );
    // mouth ~87.5%
    let mouth_frac = (mouth[1] - head_top[1]) / head_h;
    assert!(
        (mouth_frac - 0.875).abs() < 0.02,
        "mouth at {:.3} heads (expected ~0.875)",
        mouth_frac
    );
    // five-eye: face width / eye-centre separation ≈ 2.5
    let eye_span = (eye_r[0] - eye_l[0]).abs();
    let head_w = head_h * 0.81; // circle diameter / height ratio
    let ratio = head_w / eye_span;
    assert!(
        (ratio - 2.5).abs() < 0.25,
        "eye centres {:.2} face-widths apart (canon ~2.5)",
        ratio
    );
}

#[test]
fn figure_proportions_match_8head_canon() {
    let mut doc = Document::new("CANON_FIGURE");
    let layer = doc.add_layer(Some(String::from("CONSTRUCTION")));

    apply(
        &mut doc,
        "figure_skeleton",
        json!({"layer": layer, "cx": 540.0, "cy": 60.0, "height": 600.0, "width": 1.0}),
    );

    let head_top = pt(&doc, "fig_head_top");
    let chin = pt(&doc, "fig_chin");
    let head_h = (chin[1] - head_top[1]).abs();
    assert!((head_h - 75.0).abs() < 1.0, "one head unit should be 75 px for height 600, got {head_h}");

    let checks = [
        ("fig_neck_top", 1.12),
        ("fig_chest", 2.02),
        ("fig_waist", 3.02),
        ("fig_hips", 3.92),
        ("fig_knee_l", 5.67),
        ("fig_ankle_l", 7.67),
        ("fig_foot_l", 7.85),
    ];
    for (anchor, expected) in checks {
        let frac = (pt(&doc, anchor)[1] - head_top[1]) / head_h;
        assert!(
            (frac - expected).abs() < 0.04,
            "{anchor} at {:.3} heads down (expected ~{})",
            frac,
            expected
        );
    }
    // Overall stature at ~8 heads
    let stature = (pt(&doc, "fig_foot_r")[1] - head_top[1]) / head_h;
    assert!(
        (stature - 8.0).abs() < 0.2,
        "overall stature {:.3} heads (canon 8)",
        stature
    );
}

#[test]
fn figure_torso_arm_leg_compose_and_register_anchors() {
    let mut doc = Document::new("COMPOSITION");
    let c = doc.add_layer(Some(String::from("CONSTRUCTION")));

    apply(
        &mut doc,
        "figure_skeleton",
        json!({"layer": c, "cx": 540.0, "cy": 60.0, "height": 600.0, "width": 1.0}),
    );
    apply(
        &mut doc,
        "figure_torso",
        json!({"layer": c, "build": "male", "width": 1.6}),
    );
    apply(
        &mut doc,
        "figure_arm",
        json!({"layer": c, "side": "l", "width": 1.6}),
    );
    apply(
        &mut doc,
        "figure_arm",
        json!({"layer": c, "side": "r", "width": 1.6}),
    );
    apply(
        &mut doc,
        "figure_leg",
        json!({"layer": c, "side": "l", "width": 1.6}),
    );
    apply(
        &mut doc,
        "figure_leg",
        json!({"layer": c, "side": "r", "width": 1.6}),
    );

    // Torso silhouette anchors registered.
    for a in ["torso_chest_l", "torso_chest_r", "torso_waist_l", "torso_waist_r"] {
        assert!(doc.anchors.contains_key(a), "{a} should be registered");
    }
    // Limb contour anchors registered for both sides.
    for side in ["l", "r"] {
        for i in 0..3 {
            assert!(
                doc.anchors.contains_key(&format!("arm_{side}_o{i}")),
                "arm_{side}_o{i} should be registered"
            );
            assert!(
                doc.anchors.contains_key(&format!("leg_{side}_o{i}")),
                "leg_{side}_o{i} should be registered"
            );
        }
    }
    // Strokes were added to the construction layer.
    let layer = doc.page.layers.iter().find(|l| l.id == c).expect("layer");
    assert!(layer.strokes.len() > 0, "strokes should be present");
}
