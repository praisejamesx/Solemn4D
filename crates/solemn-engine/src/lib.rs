//! Solemn4D engine — the core of the Sybil Comic Studio.
//!
//! This crate is UI-agnostic on purpose. The `solemn-app` crate (egui shell)
//! renders it, and future crates can drive it from a server, a CLI, or WASM.

pub mod asset;
pub mod canvas;
pub mod comic;
pub mod mcp;
pub mod project;
pub mod stroke;

pub const APP_NAME: &str = "Solemn4D";
pub const APP_TAGLINE: &str = "SYBIL COMIC STUDIO";
