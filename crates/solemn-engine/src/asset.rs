//! Reusable asset library for character, background, bubble, and SFX consistency.
//!
//! Assets are intentionally loose: each entry has an id, display name, tags,
//! and a free-form JSON payload. That keeps the format usable by the UI, the
//! MCP bridge, and future generation pipelines without schema migrations for
//! every new tool-specific field.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// A reusable creative asset.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub data: serde_json::Value,
}

/// The asset matrix loaded from `assets/library.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AssetLibrary {
    #[serde(default)]
    pub characters: Vec<Asset>,
    #[serde(default)]
    pub backgrounds: Vec<Asset>,
    #[serde(default)]
    pub bubbles: Vec<Asset>,
    #[serde(default)]
    pub sound_effects: Vec<Asset>,
    #[serde(default)]
    pub images: Vec<Asset>,
}

impl AssetLibrary {
    /// Load a library from JSON. Missing optional groups are treated as empty.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)
            .with_context(|| format!("reading asset library {}", path.display()))?;
        let library = serde_json::from_str(&text)
            .with_context(|| format!("parsing asset library {}", path.display()))?;
        Ok(library)
    }

    /// Save the library back to JSON.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self)?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    /// Total number of assets across every group.
    pub fn all_len(&self) -> usize {
        self.characters.len()
            + self.backgrounds.len()
            + self.bubbles.len()
            + self.sound_effects.len()
            + self.images.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_round_trips_through_json() {
        let mut library = AssetLibrary::default();
        library.characters.push(Asset {
            id: "char-test".to_string(),
            name: "TEST CHARACTER".to_string(),
            tags: vec!["lead".to_string()],
            data: serde_json::json!({ "pose": "standing" }),
        });

        let path = std::env::temp_dir().join("solemn4d-library-test.json");
        library.save(&path).unwrap();
        let loaded = AssetLibrary::load(&path).unwrap();

        assert_eq!(loaded.all_len(), 1);
        assert_eq!(loaded.characters[0].name, "TEST CHARACTER");
        assert_eq!(loaded.characters[0].tags[0], "lead");

        let _ = std::fs::remove_file(path);
    }
}
