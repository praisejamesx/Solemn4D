//! Backwards-compatible project module.
//!
//! The modern type is [`crate::document::Document`]. `Project` remains as an
//! alias so older code and serialized projects keep working.

pub use crate::document::{demo_document, Document, Project};
