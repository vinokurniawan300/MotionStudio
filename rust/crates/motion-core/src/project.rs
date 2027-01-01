use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::{Layer, LayerId, LayerKind, Rgba};

const MIN_SIDE: u32 = 16;
const MAX_SIDE: u32 = 4096;
/// Groups (precomps) may nest this many levels.
pub const MAX_GROUP_DEPTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Background {
    Solid(Rgba),
    /// Transparent; the preview draws a checkerboard behind it.
    Transparent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectError {
    InvalidSize {
        width: u32,
        height: u32,
    },
    EmptyDuration,
    DuplicateLayerId(LayerId),
    /// The parent is not a layer of the same composition.
    UnknownParent(LayerId),
    ParentCycle(LayerId),
    EmptyTimeRange(LayerId),
    InvalidValue(LayerId),
    GroupTooDeep(LayerId),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize { width, height } => write!(
                f,
                "invalid canvas size {width}x{height}: each side must be even and within {MIN_SIDE}..={MAX_SIDE}"
            ),
            Self::EmptyDuration => write!(f, "project duration must be greater than zero"),
            Self::DuplicateLayerId(id) => write!(f, "layer id {} is used twice", id.0),
            Self::UnknownParent(id) => {
                write!(f, "layer {}: parent is not in the same composition", id.0)
            }
            Self::ParentCycle(id) => write!(f, "layer {}: parenting forms a cycle", id.0),
            Self::EmptyTimeRange(id) => write!(f, "layer {}: end must be after start", id.0),
            Self::InvalidValue(id) => {
                write!(f, "layer {}: invalid number or unordered keyframes", id.0)
            }
            Self::GroupTooDeep(id) => write!(f, "layer {}: groups nest too deeply", id.0),
        }
    }
}

impl std::error::Error for ProjectError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

/// A composition: settings plus layers in paint order (index 0 is the bottom).
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Project {
    pub settings: ProjectSettings,
    pub layers: Vec<Layer>,
}

impl Project {
    pub fn new(settings: ProjectSettings) -> Self {
        Self {
            settings,
            layers: Vec::new(),
        }
    }

    /// Finds a layer anywhere, including inside groups.
    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        fn find(layers: &[Layer], id: LayerId) -> Option<&Layer> {
            layers.iter().find_map(|layer| match &layer.kind {
                _ if layer.id == id => Some(layer),
                LayerKind::Group { children } => find(children, id),
                _ => None,
            })
        }
        find(&self.layers, id)
    }

    /// Smallest id that no layer uses yet.
    pub fn next_layer_id(&self) -> LayerId {
        fn max(layers: &[Layer]) -> u64 {
            layers
                .iter()
                .map(|layer| match &layer.kind {
                    LayerKind::Group { children } => layer.id.0.max(max(children)),
                    _ => layer.id.0,
                })
                .max()
                .unwrap_or(0)
        }
        LayerId(max(&self.layers).saturating_add(1))
    }

    pub fn validate(&self) -> Result<(), ProjectError> {
        self.settings.validate()?;
        validate_composition(&self.layers, 0, &mut HashSet::new())
    }
}

fn validate_composition(
    layers: &[Layer],
    depth: usize,
    ids: &mut HashSet<LayerId>,
) -> Result<(), ProjectError> {
    let parents: HashMap<LayerId, Option<LayerId>> =
        layers.iter().map(|l| (l.id, l.parent)).collect();
    for layer in layers {
        if !ids.insert(layer.id) {
            return Err(ProjectError::DuplicateLayerId(layer.id));
        }
        if layer.end_ms <= layer.start_ms {
            return Err(ProjectError::EmptyTimeRange(layer.id));
        }
        if !layer.is_valid() {
            return Err(ProjectError::InvalidValue(layer.id));
        }
        let mut next = layer.parent;
        let mut steps = 0;
        while let Some(parent) = next {
            next = *parents
                .get(&parent)
                .ok_or(ProjectError::UnknownParent(layer.id))?;
            steps += 1;
            if parent == layer.id || steps > layers.len() {
                return Err(ProjectError::ParentCycle(layer.id));
            }
        }
        if let LayerKind::Group { children } = &layer.kind {
            if depth >= MAX_GROUP_DEPTH {
                return Err(ProjectError::GroupTooDeep(layer.id));
            }
            validate_composition(children, depth + 1, ids)?;
        }
    }
    Ok(())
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
