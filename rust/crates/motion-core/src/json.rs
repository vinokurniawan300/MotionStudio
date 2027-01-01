//! Versioned project files: `{"format_version": 1, "project": {...}}`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Project, ProjectError};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize)]
struct Envelope<'a> {
    format_version: u32,
    project: &'a Project,
}

/// Read first, so that a newer file is reported as such rather than as corrupt.
#[derive(Deserialize)]
struct Header {
    format_version: u32,
}

#[derive(Deserialize)]
struct Body {
    project: Project,
}

#[derive(Debug)]
pub enum JsonError {
    Syntax(serde_json::Error),
    UnsupportedVersion(u32),
    Invalid(ProjectError),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(error) => write!(f, "unreadable project file: {error}"),
            Self::UnsupportedVersion(v) => {
                write!(
                    f,
                    "project format {v} is not supported (current: {FORMAT_VERSION})"
                )
            }
            Self::Invalid(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for JsonError {}

/// Validates first: a NaN would otherwise be written as `null`.
pub fn to_json(project: &Project) -> Result<String, JsonError> {
    project.validate().map_err(JsonError::Invalid)?;
    serde_json::to_string(&Envelope {
        format_version: FORMAT_VERSION,
        project,
    })
    .map_err(JsonError::Syntax)
}

pub fn from_json(json: &str) -> Result<Project, JsonError> {
    let header: Header = serde_json::from_str(json).map_err(JsonError::Syntax)?;
    if header.format_version != FORMAT_VERSION {
        return Err(JsonError::UnsupportedVersion(header.format_version));
    }
    let body: Body = serde_json::from_str(json).map_err(JsonError::Syntax)?;
    body.project.validate().map_err(JsonError::Invalid)?;
    Ok(body.project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Easing, Effect, EffectKind, Layer, LayerId, LayerKind, PathCommand, Property, Rgba,
        ShapeKind,
    };

    /// Touches every serialized shape, including each tagged enum.
    fn sample() -> Project {
        let shape = ShapeKind::Path {
            commands: vec![
                PathCommand::MoveTo { to: [0.0, 0.0] },
                PathCommand::CubicTo {
                    c1: [1.0, 0.0],
                    c2: [1.0, 1.0],
                    to: [0.0, 1.0],
                },
                PathCommand::Close,
            ],
        };
        let kinds = [
            LayerKind::Shape {
                shape: shape.clone(),
                fill: Property::new(Rgba::BLACK),
            },
            LayerKind::Text {
                text: "Judul".into(),
                size: Property::new(48.0),
                color: Property::new(Rgba::BLACK),
            },
            LayerKind::Image { uri: "a".into() },
            LayerKind::Video {
                uri: "b".into(),
                trim_start_ms: 5,
                volume: Property::new(1.0),
            },
            LayerKind::Audio {
                uri: "c".into(),
                trim_start_ms: 0,
                volume: Property::new(0.5),
            },
            LayerKind::Null,
            LayerKind::Camera {
                zoom: Property::new(1.0),
            },
            LayerKind::Group {
                children: vec![Layer::new(
                    LayerId(100),
                    "child",
                    LayerKind::Null,
                    [0.0, 0.0],
                    10,
                )],
            },
            LayerKind::Mask {
                shape,
                inverted: true,
            },
        ];
        let mut project = Project::default();
        for (id, kind) in (1..).zip(kinds) {
            let mut layer = Layer::new(LayerId(id), "l", kind, [1.0, 2.0], 1_000);
            layer.effects.push(Effect::new(EffectKind::Tiles));
            layer.transform.rotation.set_key(0, 0.0, Easing::SPRING);
            layer.transform.rotation.set_key(500, 90.0, Easing::EASE_IN);
            project.layers.push(layer);
        }
        project
    }

    #[test]
    fn round_trips() {
        let project = sample();
        assert_eq!(from_json(&to_json(&project).unwrap()).unwrap(), project);
    }

    #[test]
    fn rejects_newer_versions_and_garbage() {
        assert!(matches!(
            from_json(r#"{"format_version":99,"project":{}}"#),
            Err(JsonError::UnsupportedVersion(99))
        ));
        assert!(matches!(from_json("{"), Err(JsonError::Syntax(_))));
    }

    #[test]
    fn refuses_to_write_nan() {
        let mut project = sample();
        project.layers[0].opacity = Property::new(f64::NAN);
        assert!(matches!(to_json(&project), Err(JsonError::Invalid(_))));
    }
}
