//! Thin UniFFI layer: immutable snapshots only, no logic of its own.

#[cfg(target_os = "android")]
mod android;
mod preview;

use motion_core::{Background, ProjectError, ProjectSettings};
use motion_render::gpu::RenderError;

pub use preview::PreviewRenderer;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct ProjectSnapshot {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_ms: u64,
    /// `0xAARRGGBB`, or `None` for a transparent canvas.
    pub background_argb: Option<u32>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MotionError {
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Render(#[from] RenderError),
}

impl From<ProjectSettings> for ProjectSnapshot {
    fn from(s: ProjectSettings) -> Self {
        Self {
            width: s.width,
            height: s.height,
            fps: s.fps.as_u32(),
            duration_ms: s.duration_ms,
            background_argb: match s.background {
                Background::Solid(color) => Some(color.to_argb()),
                Background::Transparent => None,
            },
        }
    }
}

#[uniffi::export]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[uniffi::export]
pub fn default_project() -> Result<ProjectSnapshot, MotionError> {
    let settings = ProjectSettings::default();
    settings.validate()?;
    Ok(settings.into())
}

/// The built-in scene shown until projects can be created.
#[uniffi::export]
pub fn demo_project() -> ProjectSnapshot {
    motion_render::demo::project().settings.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_mirrors_core() {
        let snapshot = default_project().unwrap();
        assert_eq!(
            (snapshot.width, snapshot.height, snapshot.fps),
            (1920, 1080, 30)
        );
        assert_eq!(snapshot.background_argb, Some(0xFF00_0000));
    }
}
