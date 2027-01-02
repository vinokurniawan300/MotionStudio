//! Deterministic project model: layers, keyframes, scene evaluation, undo/redo
//! and (with the default `serde` feature) versioned JSON.
//!
//! Coordinates are canvas pixels with the origin at the top left, y pointing
//! down. Angles are degrees, clockwise. Times are milliseconds.

mod animation;
mod color;
mod easing;
mod editor;
mod effect;
mod geometry;
mod history;
#[cfg(feature = "serde")]
mod json;
mod layer;
mod project;
mod scene;

pub use animation::{Interpolate, Keyframe, Property, Vec2};
pub use color::Rgba;
pub use easing::Easing;
pub use editor::{
    EditError, Editor, Segment, ShapePreset, TransformField, field_keys, field_segment,
    field_value, keyframe_times, param_range,
};
pub use effect::{Effect, EffectKind};
pub use geometry::Affine;
pub use history::{Command, CommandError, History};
#[cfg(feature = "serde")]
pub use json::{FORMAT_VERSION, JsonError, from_json, to_json};
pub use layer::{BlendMode, Layer, LayerId, LayerKind, PathCommand, ShapeKind, Transform};
pub use project::{Background, FrameRate, MAX_GROUP_DEPTH, Project, ProjectError, ProjectSettings};
pub use scene::{
    RenderContent, RenderFrame, RenderLayer, RenderMask, ResolvedEffect, evaluate_scene,
};
