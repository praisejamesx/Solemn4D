//! A re-openable drawing plate: Ink source text + parameter values + the
//! derived `Mark` IR (including manual object-level edits) + layer state.
//!
//! A plate is the persistence unit for a Form-derived page. Restoring one is
//! lossless: the marks are stored as data, so a saved plate always re-renders
//! and re-exports exactly as it was last edited without re-evaluating Ink.
//! Re-evaluating the Ink source (e.g. after a slider change) regenerates the
//! marks from scratch and discards manual mark edits, as expected.

use crate::construct::fieldlang::Backdrop;
use crate::construct::inklang::{parse_params, run_ink_with};
use crate::construct::svg::marks_to_svg_ordered;
use crate::construct::{Mark, Role};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Default plate page size (the hero plate's canvas).
pub const PLATE_W: f32 = 1190.0;
pub const PLATE_H: f32 = 1400.0;

/// Format version of the serialized plate. Bump when the shape changes.
pub const PLATE_VERSION: u32 = 1;

fn default_version() -> u32 {
    PLATE_VERSION
}
fn all_visible() -> [bool; 6] {
    [true; 6]
}
fn full_opacity() -> [f32; 6] {
    [1.0; 6]
}
fn default_order() -> [usize; 6] {
    [0, 1, 2, 3, 4, 5]
}

/// Layer slot for a role: Flat=0, Construction=1, Hatch=2, Interior=3,
/// Contour=4, Accent=5. Slots index `vis`, `op` and `order`.
pub fn layer_slot(role: Role) -> usize {
    match role {
        Role::Flat => 0,
        Role::Construction => 1,
        Role::Hatch => 2,
        Role::Interior => 3,
        Role::Contour => 4,
        Role::Accent => 5,
    }
}

/// Role for a layer slot (inverse of [`layer_slot`]; clamps to Accent).
pub fn role_of_slot(slot: usize) -> Role {
    match slot {
        0 => Role::Flat,
        1 => Role::Construction,
        2 => Role::Hatch,
        3 => Role::Interior,
        4 => Role::Contour,
        _ => Role::Accent,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plate {
    #[serde(default = "default_version")]
    pub version: u32,
    pub name: String,
    /// Ink source text (authoring layer).
    pub src: String,
    /// Parameter overrides as (name, value). Names missing here fall back to
    /// the source's declared `@param` defaults.
    #[serde(default)]
    pub params: Vec<(String, f32)>,
    /// The derived Mark IR as saved, including manual edits (moved knots,
    /// erased marks, edited colors).
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub backdrop: Backdrop,
    /// Layer visibility by slot.
    #[serde(default = "all_visible")]
    pub vis: [bool; 6],
    /// Layer opacity by slot.
    #[serde(default = "full_opacity")]
    pub op: [f32; 6],
    /// Paint order bottom-to-top: a permutation of layer slots.
    #[serde(default = "default_order")]
    pub order: [usize; 6],
}

impl Plate {
    /// Derive a fresh plate from Ink source at the declared parameter defaults.
    pub fn from_source(name: &str, src: &str, w: f32, h: f32) -> Result<Self, String> {
        let mut p = Self {
            version: PLATE_VERSION,
            name: name.to_string(),
            src: src.to_string(),
            params: Vec::new(),
            marks: Vec::new(),
            backdrop: Backdrop::default(),
            vis: all_visible(),
            op: full_opacity(),
            order: default_order(),
        };
        p.derive(w, h)?;
        Ok(p)
    }

    /// Evaluate the Ink source at `params` (with declared defaults filled in)
    /// and replace marks + backdrop. Layer state is left untouched; manual
    /// mark edits are replaced by the fresh derivation.
    pub fn derive(&mut self, w: f32, h: f32) -> Result<(), String> {
        let values = self.resolved_params();
        let prog = run_ink_with(&self.src, w, h, &values)?;
        self.params = values;
        self.marks = prog.marks;
        self.backdrop = prog.backdrop;
        Ok(())
    }

    /// Parameter values normalised against the source declarations: declared
    /// order preserved, defaults filled in, unknown names dropped.
    pub fn resolved_params(&self) -> Vec<(String, f32)> {
        parse_params(&self.src)
            .into_iter()
            .map(|p| {
                let v = self
                    .params
                    .iter()
                    .find(|(n, _)| *n == p.name)
                    .map(|(_, v)| *v)
                    .unwrap_or(p.default);
                (p.name, v)
            })
            .collect()
    }

    /// Paint order as roles, bottom-to-top, from `order`.
    pub fn draw_roles(&self) -> Vec<Role> {
        self.order.iter().map(|&s| role_of_slot(s)).collect()
    }

    /// Marks of visible layers in file order, with layer opacity folded into
    /// each mark's color alpha. This is what both the raster preview and the
    /// SVG backend paint.
    pub fn visible_marks(&self) -> Vec<Mark> {
        self.marks
            .iter()
            .filter_map(|m| {
                let l = layer_slot(m.role);
                if !self.vis[l] {
                    return None;
                }
                let mut m = m.clone();
                m.color[3] = (m.color[3] * self.op[l].clamp(0.0, 1.0)).clamp(0.0, 1.0);
                Some(m)
            })
            .collect()
    }

    /// Vector export of the plate honouring layer visibility, opacity, order
    /// and backdrop.
    pub fn to_svg(&self, w: f32, h: f32) -> String {
        marks_to_svg_ordered(
            &self.visible_marks(),
            Some(&self.backdrop),
            w,
            h,
            &self.draw_roles(),
        )
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        let p: Plate = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if p.version > PLATE_VERSION {
            return Err(format!(
                "plate format {} is newer than supported {}",
                p.version, PLATE_VERSION
            ));
        }
        Ok(p)
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let text = self.to_json_pretty().map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let text = std::fs::read_to_string(path.as_ref()).map_err(|e| e.to_string())?;
        Self::from_json(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construct::raster::composite;

    const SRC: &str = r#"
; @param r 40 10 80
; @param tilt 0 -1 1
(vgrad 0.0 #ffffff 1.0 #eeeeee)
(def ink #101014)
(def pen1 (pen 6 0.3 0.8 0 0 0.95 0.7 0.04 0.02))
(def q1 (quote (q 0 0.2  0.5 1.0  1.0 0.1)))
(patch flat #c8402f 0.1 (loop 100 100 r r))
(gesture pen1 contour ink 0.2 q1 100 60 140 90 180 70)
(gesture pen1 interior ink 0.3 q1 90 120 130 150 170 130)
"#;

    fn plate() -> Plate {
        Plate::from_source("test", SRC, 200.0, 200.0).expect("test ink evaluates")
    }

    #[test]
    fn plate_derives_expected_layers() {
        let p = plate();
        // One Flat patch + two pen gestures, Blended never occurs.
        assert_eq!(p.marks.len(), 3);
        assert_eq!(
            p.marks.iter().filter(|m| m.role == Role::Flat).count(),
            1
        );
        assert!(p.marks.iter().all(|m| matches!(m.role, Role::Flat | Role::Contour | Role::Interior)));
        assert_eq!(p.resolved_params(), vec![("r".to_string(), 40.0), ("tilt".to_string(), 0.0)]);
    }

    #[test]
    fn plate_json_roundtrip_is_lossless() {
        let p = plate();
        let json = p.to_json().unwrap();
        let back = Plate::from_json(&json).unwrap();
        // Serializing the restored plate gives the same bytes.
        assert_eq!(back.to_json().unwrap(), json, "JSON round-trip is stable");
        // Bit-identical raster after save/load.
        let a = composite(&p.visible_marks(), 200, 200);
        let b = composite(&back.visible_marks(), 200, 200);
        assert_eq!(a.as_raw(), b.as_raw(), "raster identical after round-trip");
        // Identical SVG bytes.
        assert_eq!(p.to_svg(200.0, 200.0), back.to_svg(200.0, 200.0));
    }

    #[test]
    fn plate_derive_is_deterministic() {
        let a = plate();
        let b = plate();
        assert_eq!(a.to_json().unwrap(), b.to_json().unwrap());
    }

    #[test]
    fn plate_param_override_changes_marks_and_drops_unknown_names() {
        let mut p = plate();
        p.params = vec![("r".to_string(), 60.0), ("nonexistent".to_string(), 9.0)];
        p.derive(200.0, 200.0).unwrap();
        assert_eq!(
            p.params,
            vec![("r".to_string(), 60.0), ("tilt".to_string(), 0.0)],
            "unknown names dropped, defaults filled"
        );
        // The patch outline changed with r=60.
        let base = plate();
        assert_ne!(
            p.to_json().unwrap(),
            base.to_json().unwrap(),
            "changing a declared parameter changes the derived marks"
        );
    }

    #[test]
    fn plate_layer_state_controls_export() {
        let mut p = plate();

        // Hidden layer is absent from the SVG.
        p.vis[layer_slot(Role::Flat)] = false;
        let svg = p.to_svg(200.0, 200.0);
        assert!(!svg.contains("layer-Flat"));
        assert!(svg.contains("layer-Contour"));
        let raster = composite(&p.visible_marks(), 200, 200);
        assert_eq!(
            raster.get_pixel(100, 70)[3],
            0,
            "hidden fill leaves paper transparent in the raster"
        );

        // Reordering roles changes paint order bottom-to-top.
        p.vis[layer_slot(Role::Flat)] = true;
        p.order = [3, 4, 0, 1, 2, 5];
        let svg = p.to_svg(200.0, 200.0);
        let interior = svg.find("layer-Interior").unwrap();
        let contour = svg.find("layer-Contour").unwrap();
        let flat = svg.find("layer-Flat").unwrap();
        assert!(interior < contour && contour < flat, "reversed paint order respected");

        // Opacity folds into every mark's fill-opacity for that layer.
        p.order = default_order();
        p.op[layer_slot(Role::Flat)] = 0.5;
        let svg = p.to_svg(200.0, 200.0);
        assert!(svg.contains(r##"fill-opacity="0.5""##));
        let vm = p.visible_marks();
        let patch = vm.iter().find(|m| m.role == Role::Flat).unwrap();
        assert!((patch.color[3] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn plate_rejects_newer_format() {
        let json = r#"{"version": 999, "name": "x", "src": "", "marks": []}"#;
        assert!(Plate::from_json(json).is_err());
    }

    #[test]
    fn plate_save_load_file_roundtrip() {
        let p = plate();
        let dir = std::env::temp_dir().join("solemn4d_plate_test");
        let path = dir.join("plate.json");
        p.save(&path).unwrap();
        let back = Plate::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(p.to_json().unwrap(), back.to_json().unwrap());
    }
}
