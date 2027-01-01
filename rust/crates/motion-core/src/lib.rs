//! Deterministic project model. Keyframes, layers and serialization arrive in stage 2.

mod color;
mod project;

pub use color::Rgba;
pub use project::{Background, FrameRate, ProjectError, ProjectSettings};
