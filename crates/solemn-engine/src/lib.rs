//! Solemn4D engine — the core of the comic studio.
//!
//! This crate is UI-agnostic on purpose. The `solemn-app` crate (egui shell)
//! renders it, the in-app server exposes it to MCP agents, and future crates
//! can drive it from a CLI or WASM.

#![recursion_limit = "512"]

pub mod asset;
pub mod canvas;
pub mod character;
pub mod comic;
pub mod command;
pub mod construct;
pub mod document;
pub mod font;
pub mod form;
pub mod kernel;
pub mod lang;
pub mod project;
pub mod raster;
pub mod render_png;
pub mod server;
pub mod smooth;
pub mod storyboard;
pub mod stroke;
pub mod tess;
pub mod vectorize;

pub use document::{demo_document, Document, Project};

pub const APP_NAME: &str = "Solemn4D";
pub const APP_TAGLINE: &str = "COMIC STUDIO";
