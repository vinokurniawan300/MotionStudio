use std::fmt;

use crate::Rgba;

const MIN_SIDE: u32 = 16;
const MAX_SIDE: u32 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRate {
    Fps24,
    Fps30,
    Fps60,
}

impl FrameRate {
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    Solid(Rgba),
    /// Transparent; the preview draws a checkerboard behind it.
    Transparent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectError {
    InvalidSize { width: u32, height: u32 },
    EmptyDuration,
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize { width, height } => write!(
                f,
                "invalid canvas size {width}x{height}: each side must be even and within {MIN_SIDE}..={MAX_SIDE}"
            ),
            Self::EmptyDuration => write!(f, "project duration must be greater than zero"),
        }
    }
}

impl std::error::Error for ProjectError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectSettings {
    pub width: u32,
    pub height: u32,
    pub fps: FrameRate,
    pub duration_ms: u64,
    pub background: Background,
}

impl ProjectSettings {
    /// Sides must be even because H.264/H.265 4:2:0 encoders require it.
    pub fn validate(&self) -> Result<(), ProjectError> {
        let side_ok = |v: u32| (MIN_SIDE..=MAX_SIDE).contains(&v) && v.is_multiple_of(2);
        if !side_ok(self.width) || !side_ok(self.height) {
            return Err(ProjectError::InvalidSize {
                width: self.width,
                height: self.height,
            });
        }
        if self.duration_ms == 0 {
            return Err(ProjectError::EmptyDuration);
        }
        Ok(())
    }

    /// Number of frames needed to cover the whole duration (rounded up).
    pub fn frame_count(&self) -> u64 {
        self.duration_ms
            .saturating_mul(u64::from(self.fps.as_u32()))
            .div_ceil(1000)
    }
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: FrameRate::Fps30,
            duration_ms: 5_000,
            background: Background::Solid(Rgba::BLACK),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid() {
        assert_eq!(ProjectSettings::default().validate(), Ok(()));
    }

    #[test]
    fn rejects_odd_and_oversized_sides() {
        for width in [0, 1081, 4098] {
            let settings = ProjectSettings {
                width,
                ..Default::default()
            };
            assert!(matches!(
                settings.validate(),
                Err(ProjectError::InvalidSize { .. })
            ));
        }
    }

    #[test]
    fn rejects_empty_duration() {
        let settings = ProjectSettings {
            duration_ms: 0,
            ..Default::default()
        };
        assert_eq!(settings.validate(), Err(ProjectError::EmptyDuration));
    }

    #[test]
    fn frame_count_rounds_up() {
        let mut settings = ProjectSettings::default();
        assert_eq!(settings.frame_count(), 150);
        settings.duration_ms = 5_001;
        assert_eq!(settings.frame_count(), 151);
    }
}
