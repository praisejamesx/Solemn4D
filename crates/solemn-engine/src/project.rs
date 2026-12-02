//! Portable project format.
//!
//! A Solemn4D project is just JSON: canvas strokes, comic page data, and the
//! asset library that keeps characters and scenes consistent. That makes it
//! easy to diff, sync, and feed into AI tools.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::asset::AssetLibrary;
use crate::canvas::Canvas;
use crate::comic::Page;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub canvas: Canvas,
    pub page: Page,
    pub library: AssetLibrary,
}

impl Default for Project {
    fn default() -> Self {
        Self::new("UNTITLED")
    }
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            canvas: Canvas::new(),
            page: Page::new(1080.0, 720.0),
            library: AssetLibrary::default(),
        }
    }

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

    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text =
            fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let project =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        Ok(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_round_trips_through_json() {
        let mut project = Project::new("TEST");
        project.page.panels.push(crate::comic::Panel::new(
            "panel-1", 0.0, 0.0, 400.0, 300.0,
        ));

        let path = std::env::temp_dir().join("solemn4d-project-test.json");
        project.save(&path).unwrap();
        let loaded = Project::load(&path).unwrap();

        assert_eq!(loaded.name, "TEST");
        assert_eq!(loaded.page.panels.len(), 1);
        assert_eq!(loaded.page.panels[0].id, "panel-1");

        let _ = std::fs::remove_file(path);
    }
}
