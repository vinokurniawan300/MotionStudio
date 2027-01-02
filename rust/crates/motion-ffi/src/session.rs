//! The editing session shared by the UI and the preview renderer.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use motion_core::{
    Background, BlendMode, EditError, Editor, EffectKind, FrameRate, Layer, LayerId, LayerKind,
    Project, ProjectSettings, Rgba, ShapePreset, TransformField, field_keys, field_value,
    from_json, keyframe_times, param_range, to_json,
};

use crate::{MotionError, ProjectSnapshot};

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum ShapeChoice {
    Rectangle,
    RoundedRectangle,
    Ellipse,
    Star,
    Polygon,
}

impl From<ShapeChoice> for ShapePreset {
    fn from(choice: ShapeChoice) -> Self {
        match choice {
            ShapeChoice::Rectangle => Self::Rectangle,
            ShapeChoice::RoundedRectangle => Self::RoundedRectangle,
            ShapeChoice::Ellipse => Self::Ellipse,
            ShapeChoice::Star => Self::Star,
            ShapeChoice::Polygon => Self::Polygon,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct LayerRow {
    pub id: u64,
    pub name: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub visible: bool,
    pub locked: bool,
    /// Times that have a keyframe, sorted.
    pub keyframes_ms: Vec<u64>,
}

/// An immutable snapshot of everything the editor screen shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EditorState {
    pub settings: ProjectSnapshot,
    /// Top layer first, as a layer list shows them.
    pub layers: Vec<LayerRow>,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Declares an FFI copy of a core enum with conversions in both directions.
macro_rules! mirror {
    ($name:ident, $core:ident { $($variant:ident),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
        pub enum $name {
            $($variant),+
        }

        impl From<$name> for $core {
            fn from(value: $name) -> Self {
                match value {
                    $($name::$variant => Self::$variant),+
                }
            }
        }
    };
}

mirror!(
    Field,
    TransformField {
        Position,
        Anchor,
        Scale,
        Rotation,
        Skew,
        Opacity
    }
);
mirror!(
    Blend,
    BlendMode {
        Normal,
        Multiply,
        Screen,
        Overlay,
        Darken,
        Lighten,
        Difference,
        Add,
        Mask,
        Exclude
    }
);
// Only the effects the renderer draws can be added.
mirror!(
    EffectChoice,
    EffectKind {
        GaussianBlur,
        ExposureGamma,
        Tiles,
        Glow,
        Oscillate,
        Swing
    }
);

impl From<BlendMode> for Blend {
    fn from(mode: BlendMode) -> Self {
        match mode {
            BlendMode::Normal => Self::Normal,
            BlendMode::Multiply => Self::Multiply,
            BlendMode::Screen => Self::Screen,
            BlendMode::Overlay => Self::Overlay,
            BlendMode::Darken => Self::Darken,
            BlendMode::Lighten => Self::Lighten,
            BlendMode::Difference => Self::Difference,
            BlendMode::Add => Self::Add,
            BlendMode::Mask => Self::Mask,
            BlendMode::Exclude => Self::Exclude,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FieldRow {
    pub field: Field,
    pub x: f64,
    pub y: f64,
    pub animated: bool,
    pub keyed_here: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ParamRow {
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct EffectRow {
    pub name: String,
    pub enabled: bool,
    pub params: Vec<ParamRow>,
}

/// One layer as the inspector shows it at a given time.
#[derive(Debug, Clone, uniffi::Record)]
pub struct LayerDetail {
    pub id: u64,
    pub locked: bool,
    pub fields: Vec<FieldRow>,
    pub blend: Blend,
    /// `None` for layers without a color.
    pub fill_argb: Option<u32>,
    pub effects: Vec<EffectRow>,
}

fn color(argb: u32) -> Rgba {
    let [a, r, g, b] = argb.to_be_bytes();
    Rgba { r, g, b, a }
}

/// `GaussianBlur` becomes `Gaussian blur`.
fn effect_name(kind: EffectKind) -> String {
    let mut name = String::new();
    for letter in format!("{kind:?}").chars() {
        if letter.is_uppercase() && !name.is_empty() {
            name.push(' ');
            name.extend(letter.to_lowercase());
        } else {
            name.push(letter);
        }
    }
    name
}

fn detail(layer: &Layer, time_ms: u64) -> LayerDetail {
    let fields = [
        Field::Position,
        Field::Anchor,
        Field::Scale,
        Field::Rotation,
        Field::Skew,
        Field::Opacity,
    ]
    .into_iter()
    .map(|field| {
        let [x, y] = field_value(layer, field.into(), time_ms);
        let (animated, keyed_here) = field_keys(layer, field.into(), time_ms);
        FieldRow {
            field,
            x,
            y,
            animated,
            keyed_here,
        }
    })
    .collect();
    let effects = layer
        .effects
        .iter()
        .map(|effect| EffectRow {
            name: effect_name(effect.kind),
            enabled: effect.enabled,
            params: effect
                .kind
                .default_params()
                .iter()
                .map(|&(name, _)| {
                    let (min, max) = param_range(name);
                    ParamRow {
                        name: name.to_owned(),
                        value: effect.param(name, time_ms),
                        min,
                        max,
                    }
                })
                .collect(),
        })
        .collect();
    LayerDetail {
        id: layer.id.0,
        locked: layer.locked,
        fields,
        blend: layer.blend.into(),
        fill_argb: match &layer.kind {
            LayerKind::Shape { fill, .. } => Some(fill.value_at(time_ms).to_argb()),
            LayerKind::Text { color, .. } => Some(color.value_at(time_ms).to_argb()),
            _ => None,
        },
        effects,
    }
}

#[derive(uniffi::Object)]
pub struct EditorSession {
    editor: Mutex<Editor>,
}

impl EditorSession {
    fn from_project(project: Project) -> Arc<Self> {
        Arc::new(Self {
            editor: Mutex::new(Editor::new(project)),
        })
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Editor> {
        self.editor.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn edit<T>(
        &self,
        operation: impl FnOnce(&mut Editor) -> Result<T, EditError>,
    ) -> Result<T, MotionError> {
        Ok(operation(&mut self.lock())?)
    }
}

#[uniffi::export]
impl EditorSession {
    /// A new empty project. `background_argb` is `None` for transparent.
    #[uniffi::constructor]
    pub fn new(
        width: u32,
        height: u32,
        fps: u32,
        duration_ms: u64,
        background_argb: Option<u32>,
    ) -> Result<Arc<Self>, MotionError> {
        let fps = match fps {
            24 => FrameRate::Fps24,
            60 => FrameRate::Fps60,
            _ => FrameRate::Fps30,
        };
        let background = match background_argb {
            Some(argb) => {
                let [a, r, g, b] = argb.to_be_bytes();
                Background::Solid(Rgba { r, g, b, a })
            }
            None => Background::Transparent,
        };
        let settings = ProjectSettings {
            width,
            height,
            fps,
            duration_ms,
            background,
        };
        settings.validate()?;
        Ok(Self::from_project(Project::new(settings)))
    }

    /// The built-in demo scene.
    #[uniffi::constructor]
    pub fn demo() -> Arc<Self> {
        Self::from_project(motion_render::demo::project())
    }

    /// Opens a project file written by `to_json`.
    #[uniffi::constructor]
    pub fn load(json: String) -> Result<Arc<Self>, MotionError> {
        Ok(Self::from_project(from_json(&json)?))
    }

    pub fn state(&self) -> EditorState {
        let editor = self.lock();
        let project = editor.project();
        EditorState {
            settings: project.settings.into(),
            layers: project
                .layers
                .iter()
                .rev()
                .map(|layer| LayerRow {
                    id: layer.id.0,
                    name: layer.name.clone(),
                    start_ms: layer.start_ms,
                    end_ms: layer.end_ms,
                    visible: layer.visible,
                    locked: layer.locked,
                    keyframes_ms: keyframe_times(layer),
                })
                .collect(),
            can_undo: editor.can_undo(),
            can_redo: editor.can_redo(),
        }
    }

    pub fn add_shape(&self, shape: ShapeChoice, time_ms: u64) -> Result<u64, MotionError> {
        self.edit(|e| e.add_shape(shape.into(), time_ms).map(|id| id.0))
    }

    pub fn remove_layer(&self, id: u64) -> Result<(), MotionError> {
        self.edit(|e| e.remove(LayerId(id)))
    }

    pub fn duplicate_layer(&self, id: u64) -> Result<u64, MotionError> {
        self.edit(|e| e.duplicate(LayerId(id)).map(|id| id.0))
    }

    pub fn split_layer(&self, id: u64, time_ms: u64) -> Result<u64, MotionError> {
        self.edit(|e| e.split(LayerId(id), time_ms).map(|id| id.0))
    }

    pub fn trim_layer_start(&self, id: u64, time_ms: u64) -> Result<(), MotionError> {
        self.edit(|e| e.trim_start(LayerId(id), time_ms))
    }

    pub fn trim_layer_end(&self, id: u64, time_ms: u64) -> Result<(), MotionError> {
        self.edit(|e| e.trim_end(LayerId(id), time_ms))
    }

    pub fn toggle_layer_visible(&self, id: u64) -> Result<(), MotionError> {
        self.edit(|e| e.toggle_visible(LayerId(id)))
    }

    pub fn move_layer(&self, id: u64, start_ms: u64) -> Result<(), MotionError> {
        self.edit(|e| e.move_to(LayerId(id), start_ms))
    }

    pub fn reorder_layer(&self, id: u64, up: bool) -> Result<(), MotionError> {
        self.edit(|e| e.reorder(LayerId(id), up))
    }

    pub fn toggle_layer_locked(&self, id: u64) -> Result<(), MotionError> {
        self.edit(|e| e.toggle_locked(LayerId(id)))
    }

    pub fn detail(&self, id: u64, time_ms: u64) -> Option<LayerDetail> {
        let editor = self.lock();
        let layer = editor.project().layer(LayerId(id))?;
        Some(detail(layer, time_ms))
    }

    /// The topmost layer at a canvas point, in project pixels.
    pub fn pick(&self, time_ms: u64, x: f64, y: f64) -> Option<u64> {
        self.lock().pick(time_ms, [x, y]).map(|id| id.0)
    }

    /// `x, y` of the four corners on the canvas, or empty when not visible.
    pub fn outline(&self, id: u64, time_ms: u64) -> Vec<f64> {
        self.lock()
            .outline(LayerId(id), time_ms)
            .map_or_else(Vec::new, |corners| corners.into_iter().flatten().collect())
    }

    pub fn begin_gesture(&self, id: u64) -> Result<(), MotionError> {
        self.edit(|e| e.begin_gesture(LayerId(id)))
    }

    pub fn end_gesture(&self) -> Result<(), MotionError> {
        self.edit(Editor::end_gesture)
    }

    pub fn transform_by(
        &self,
        id: u64,
        dx: f64,
        dy: f64,
        zoom: f64,
        degrees: f64,
        time_ms: u64,
    ) -> Result<(), MotionError> {
        self.edit(|e| e.transform_by(LayerId(id), [dx, dy], zoom, degrees, time_ms))
    }

    pub fn set_transform(
        &self,
        id: u64,
        field: Field,
        x: f64,
        y: f64,
        time_ms: u64,
    ) -> Result<(), MotionError> {
        self.edit(|e| e.set_transform(LayerId(id), field.into(), [x, y], time_ms))
    }

    pub fn toggle_key(&self, id: u64, field: Field, time_ms: u64) -> Result<(), MotionError> {
        self.edit(|e| e.toggle_key(LayerId(id), field.into(), time_ms))
    }

    pub fn set_blend(&self, id: u64, blend: Blend) -> Result<(), MotionError> {
        self.edit(|e| e.set_blend(LayerId(id), blend.into()))
    }

    pub fn set_fill(&self, id: u64, argb: u32, time_ms: u64) -> Result<(), MotionError> {
        self.edit(|e| e.set_fill(LayerId(id), color(argb), time_ms))
    }

    pub fn add_effect(&self, id: u64, effect: EffectChoice) -> Result<(), MotionError> {
        self.edit(|e| e.add_effect(LayerId(id), effect.into()))
    }

    pub fn remove_effect(&self, id: u64, index: u32) -> Result<(), MotionError> {
        self.edit(|e| e.remove_effect(LayerId(id), index as usize))
    }

    pub fn toggle_effect(&self, id: u64, index: u32) -> Result<(), MotionError> {
        self.edit(|e| e.toggle_effect(LayerId(id), index as usize))
    }

    pub fn set_effect_param(
        &self,
        id: u64,
        index: u32,
        name: String,
        value: f64,
        time_ms: u64,
    ) -> Result<(), MotionError> {
        self.edit(|e| e.set_effect_param(LayerId(id), index as usize, &name, value, time_ms))
    }

    pub fn undo(&self) -> Result<(), MotionError> {
        self.edit(|e| e.undo().map(drop))
    }

    pub fn redo(&self) -> Result<(), MotionError> {
        self.edit(|e| e.redo().map(drop))
    }

    /// The versioned project file.
    pub fn to_json(&self) -> Result<String, MotionError> {
        Ok(to_json(self.lock().project())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_reports_edits() {
        let session = EditorSession::new(1080, 1920, 60, 3_000, None).unwrap();
        let first = session.add_shape(ShapeChoice::Ellipse, 0).unwrap();
        let second = session.add_shape(ShapeChoice::Star, 500).unwrap();
        let state = session.state();
        assert_eq!(state.layers[0].id, second);
        assert_eq!(state.layers[1].id, first);
        assert_eq!(state.settings.fps, 60);
        assert_eq!(state.settings.background_argb, None);
        assert!(state.can_undo && !state.can_redo);
        session.undo().unwrap();
        assert!(session.state().can_redo);
        let json = session.to_json().unwrap();
        let reopened = EditorSession::load(json).unwrap();
        assert_eq!(reopened.state().layers.len(), 1);
        assert!(EditorSession::load("{".into()).is_err());
        reopened
            .add_effect(first, EffectChoice::GaussianBlur)
            .unwrap();
        let detail = reopened.detail(first, 0).unwrap();
        assert_eq!(detail.effects[0].name, "Gaussian blur");
        assert_eq!(detail.fields.len(), 6);
    }

    #[test]
    fn rejects_odd_sizes() {
        assert!(EditorSession::new(101, 100, 30, 1_000, None).is_err());
    }
}
