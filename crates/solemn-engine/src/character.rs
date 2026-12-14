//! Character model sheet system for cross-panel consistency.
//!
//! Comics live or die on character consistency: the same face, the same
//! proportions, the same costume in every panel. This module stores model
//! sheets with proportion locks and pose libraries so an agent (or artist)
//! can place a character in any panel and they always look like themselves.

use serde::{Deserialize, Serialize};

use crate::comic::Transform;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterColorRole {
    Skin,
    Hair,
    Eyes,
    CostumePrimary,
    CostumeSecondary,
    CostumeAccent,
}

impl CharacterColorRole {
    pub fn color(self, palette: &CharacterPalette) -> [f32; 4] {
        match self {
            Self::Skin => palette.skin,
            Self::Hair => palette.hair,
            Self::Eyes => palette.eyes,
            Self::CostumePrimary => palette.costume_primary,
            Self::CostumeSecondary => palette.costume_secondary,
            Self::CostumeAccent => palette.costume_accent,
        }
    }

    pub fn set_color(self, palette: &mut CharacterPalette, color: [f32; 4]) {
        match self {
            Self::Skin => palette.skin = color,
            Self::Hair => palette.hair = color,
            Self::Eyes => palette.eyes = color,
            Self::CostumePrimary => palette.costume_primary = color,
            Self::CostumeSecondary => palette.costume_secondary = color,
            Self::CostumeAccent => palette.costume_accent = color,
        }
    }
}

/// A complete character model sheet: proportions, views, and pose library.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterModel {
    pub id: String,
    pub name: String,
    /// Reference height in page units (used to scale the character to fit panels).
    pub height: f32,
    /// Proportion locks: eye line, chin line, shoulder width, etc. as fractions of height.
    pub proportions: Proportions,
    /// Different views of the character (front, side, 3-quarter, back).
    pub views: Vec<CharacterView>,
    /// Pre-built poses: standing, running, fighting, sitting, etc.
    pub poses: Vec<CharacterPose>,
    /// Default color palette for this character (skin, hair, costume, etc.).
    pub palette: CharacterPalette,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Proportional anchors locked to the character's height.
/// All values are fractions of `height` (0.0..1.0).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proportions {
    /// Top of head to eyes (for face placement).
    pub eye_line: f32,
    /// Top of head to chin.
    pub chin_line: f32,
    /// Shoulder width.
    pub shoulder_width: f32,
    /// Hip width.
    pub hip_width: f32,
    /// Torso length (head to waist).
    pub torso_length: f32,
    /// Leg length (waist to feet).
    pub leg_length: f32,
    /// Arm length (shoulder to wrist).
    pub arm_length: f32,
    /// Head width.
    pub head_width: f32,
}

impl Default for Proportions {
    fn default() -> Self {
        Self {
            eye_line: 0.40,
            chin_line: 0.13,
            shoulder_width: 0.20,
            hip_width: 0.16,
            torso_length: 0.30,
            leg_length: 0.40,
            arm_length: 0.30,
            head_width: 0.08,
        }
    }
}

/// A single view of a character (front, side, 3-quarter, back).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterView {
    pub id: String,
    pub view_type: ViewType,
    /// Reference strokes/shapes that define this view (for tracing/overlay).
    pub reference_strokes: Vec<ViewStroke>,
    pub transform: Transform,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ViewType {
    Front,
    Side,
    ThreeQuarter,
    Back,
    Action,
}

impl Default for ViewType {
    fn default() -> Self {
        ViewType::Front
    }
}

/// A single stroke in a character view reference.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ViewStroke {
    pub id: String,
    pub points: Vec<(f32, f32)>,
    pub color: [f32; 4],
    pub width: f32,
}

/// A pre-built pose: the character in a specific stance.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterPose {
    pub id: String,
    pub name: String,
    /// Which view this pose is based on.
    pub view_type: ViewType,
    /// Offset and scale to place the pose on the page.
    pub transform: Transform,
    /// The strokes that make up this pose.
    pub strokes: Vec<PoseStroke>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PoseStroke {
    pub id: String,
    pub points: Vec<(f32, f32)>,
    pub color: [f32; 4],
    pub width: f32,
    #[serde(default)]
    pub color_role: Option<CharacterColorRole>,
}

/// Character color palette for consistent coloring across panels.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterPalette {
    pub skin: [f32; 4],
    pub hair: [f32; 4],
    pub eyes: [f32; 4],
    pub costume_primary: [f32; 4],
    pub costume_secondary: [f32; 4],
    pub costume_accent: [f32; 4],
}

impl Default for CharacterPalette {
    fn default() -> Self {
        Self {
            skin: [1.0, 0.82, 0.70, 1.0],
            hair: [0.07, 0.09, 0.12, 1.0],
            eyes: [0.86, 0.15, 0.15, 1.0],
            costume_primary: [0.86, 0.15, 0.15, 1.0],
            costume_secondary: [0.07, 0.09, 0.12, 1.0],
            costume_accent: [1.0, 1.0, 1.0, 1.0],
        }
    }
}

impl CharacterModel {
    pub fn new(id: impl Into<String>, name: impl Into<String>, height: f32) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            height: height.max(10.0),
            proportions: Proportions::default(),
            views: Vec::new(),
            poses: Vec::new(),
            palette: CharacterPalette::default(),
            tags: Vec::new(),
        }
    }

    /// Add a front view reference.
    pub fn add_front_view(&mut self, id: impl Into<String>, strokes: Vec<ViewStroke>) {
        self.views.push(CharacterView {
            id: id.into(),
            view_type: ViewType::Front,
            reference_strokes: strokes,
            transform: Transform::new(0.0, 0.0),
        });
    }

    /// Add a pose to the library.
    pub fn add_pose(&mut self, pose: CharacterPose) {
        self.poses.push(pose);
    }

    /// Scale the model to a target page height and return the scale factor.
    pub fn scale_to_height(&self, target_height: f32) -> f32 {
        target_height / self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_sheet_scales_correctly() {
        let mut model = CharacterModel::new("spider-man", "Spider-Man", 180.0);
        model.add_front_view(
            "front-1",
            vec![ViewStroke {
                id: "head".into(),
                points: vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
                color: [0.07, 0.09, 0.12, 1.0],
                width: 2.0,
            }],
        );
        let scale = model.scale_to_height(90.0);
        assert!((scale - 0.5).abs() < 0.001);
    }

    #[test]
    fn pose_library_stores_poses() {
        let mut model = CharacterModel::new("hero", "Hero", 170.0);
        model.add_pose(CharacterPose {
            id: "standing".into(),
            name: "Standing".into(),
            view_type: ViewType::Front,
            transform: Transform::new(0.0, 0.0),
            strokes: vec![],
        });
        assert_eq!(model.poses.len(), 1);
        assert_eq!(model.poses[0].name, "Standing");
    }
}
