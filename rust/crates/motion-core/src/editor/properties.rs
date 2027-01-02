//! Property edits, effects, direct manipulation on the canvas and hit testing.

use super::{EditError, Editor};
use crate::scene::parent_matrix;
use crate::{
    Affine, BlendMode, Command, CommandError, Easing, Effect, EffectKind, History, Interpolate,
    Layer, LayerId, LayerKind, PathCommand, Property, Rgba, ShapeKind, Vec2, evaluate_scene,
};

const MIN_SCALE: f64 = 0.01;
const MAX_SCALE: f64 = 100.0;

/// A group of transform values that share keyframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformField {
    Position,
    Anchor,
    Scale,
    /// Only the x value is used.
    Rotation,
    Skew,
    /// Only the x value is used.
    Opacity,
}

impl TransformField {
    pub const ALL: [Self; 6] = [
        Self::Position,
        Self::Anchor,
        Self::Scale,
        Self::Rotation,
        Self::Skew,
        Self::Opacity,
    ];
}

/// Slider limits of an effect parameter.
pub fn param_range(name: &str) -> (f64, f64) {
    match name {
        "strength" | "mirror" | "shutter" => (0.0, 1.0),
        "crop" => (0.05, 1.0),
        "offset_x" | "offset_y" => (-5.0, 5.0),
        "angle" | "degrees" => (-180.0, 180.0),
        "frequency" | "speed" => (0.0, 10.0),
        "exposure" => (-4.0, 4.0),
        "gamma" => (0.1, 4.0),
        "radius" => (0.0, 200.0),
        "intensity" => (0.0, 4.0),
        _ => (0.0, 500.0),
    }
}

/// An animated property gets a key at `time_ms`; a static one a new value.
fn write<T: Interpolate>(property: &mut Property<T>, value: T, time_ms: u64) {
    if property.keyframes.is_empty() {
        property.value = value;
        return;
    }
    let easing = property
        .keyframes
        .iter()
        .rev()
        .find(|k| k.time_ms <= time_ms)
        .map_or(Easing::EASE_IN_OUT, |k| k.easing);
    property.set_key(time_ms, value, easing);
}

fn toggle<T: Interpolate>(property: &mut Property<T>, time_ms: u64) {
    if !property.remove_key(time_ms) {
        let value = property.value_at(time_ms);
        property.set_key(time_ms, value, Easing::EASE_IN_OUT);
    }
}

/// `(has any key, has a key at time_ms)`.
fn keys_of<T>(property: &Property<T>, time_ms: u64) -> (bool, bool) {
    (
        !property.keyframes.is_empty(),
        property.keyframes.iter().any(|k| k.time_ms == time_ms),
    )
}

pub fn field_keys(layer: &Layer, field: TransformField, time_ms: u64) -> (bool, bool) {
    let t = &layer.transform;
    match field {
        TransformField::Position => keys_of(&t.position, time_ms),
        TransformField::Anchor => keys_of(&t.anchor, time_ms),
        TransformField::Scale => keys_of(&t.scale, time_ms),
        TransformField::Rotation => keys_of(&t.rotation, time_ms),
        TransformField::Skew => keys_of(&t.skew, time_ms),
        TransformField::Opacity => keys_of(&layer.opacity, time_ms),
    }
}

/// The field's value at `time_ms`; single values are in x.
pub fn field_value(layer: &Layer, field: TransformField, time_ms: u64) -> Vec2 {
    let t = &layer.transform;
    match field {
        TransformField::Position => t.position.value_at(time_ms),
        TransformField::Anchor => t.anchor.value_at(time_ms),
        TransformField::Scale => t.scale.value_at(time_ms),
        TransformField::Rotation => [t.rotation.value_at(time_ms), 0.0],
        TransformField::Skew => t.skew.value_at(time_ms),
        TransformField::Opacity => [layer.opacity.value_at(time_ms), 0.0],
    }
}

fn set_field(layer: &mut Layer, field: TransformField, [x, y]: Vec2, time_ms: u64) {
    let t = &mut layer.transform;
    let scale = |v: f64| v.abs().clamp(MIN_SCALE, MAX_SCALE).copysign(v);
    match field {
        TransformField::Position => write(&mut t.position, [x, y], time_ms),
        TransformField::Anchor => write(&mut t.anchor, [x, y], time_ms),
        TransformField::Scale => write(&mut t.scale, [scale(x), scale(y)], time_ms),
        TransformField::Rotation => write(&mut t.rotation, x, time_ms),
        TransformField::Skew => write(
            &mut t.skew,
            [x.clamp(-80.0, 80.0), y.clamp(-80.0, 80.0)],
            time_ms,
        ),
        TransformField::Opacity => write(&mut layer.opacity, x.clamp(0.0, 1.0), time_ms),
    }
}

/// Bounds `[min_x, min_y, max_x, max_y]` in layer space.
fn shape_bounds(shape: &ShapeKind) -> Option<[f64; 4]> {
    let around = |x: f64, y: f64| Some([-x, -y, x, y]);
    match shape {
        ShapeKind::Rectangle { size, .. } | ShapeKind::Ellipse { size } => {
            around(size[0] / 2.0, size[1] / 2.0)
        }
        ShapeKind::Star {
            inner_radius,
            outer_radius,
            ..
        } => {
            let r = inner_radius.max(*outer_radius);
            around(r, r)
        }
        ShapeKind::Polygon { radius, .. } => around(*radius, *radius),
        ShapeKind::Path { commands } => commands
            .iter()
            .flat_map(|c| match c {
                PathCommand::MoveTo { to } | PathCommand::LineTo { to } => vec![*to],
                PathCommand::CubicTo { c1, c2, to } => vec![*c1, *c2, *to],
                PathCommand::Close => Vec::new(),
            })
            .map(|[x, y]| [x, y, x, y])
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            }),
    }
}

impl Editor {
    /// Starts a continuous edit of one layer; everything until `end_gesture`
    /// is undone in one step.
    pub fn begin_gesture(&mut self, id: LayerId) -> Result<(), EditError> {
        self.end_gesture()?;
        let original = self.editable(id)?.1.clone();
        self.scratch = History::new(0);
        self.gesture = Some(original);
        Ok(())
    }

    pub fn end_gesture(&mut self) -> Result<(), EditError> {
        let Some(original) = self.gesture.take() else {
            return Ok(());
        };
        let current = self.find(original.id)?.1.clone();
        if current != original {
            self.scratch
                .apply(&mut self.project, Command::ReplaceLayer(Box::new(original)))?;
            self.history
                .apply(&mut self.project, Command::ReplaceLayer(Box::new(current)))?;
        }
        Ok(())
    }

    /// Replaces the layer, folding into the running gesture if it is the same.
    pub(super) fn change(
        &mut self,
        id: LayerId,
        edit: impl FnOnce(&mut Layer) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let mut layer = self.editable(id)?.1.clone();
        edit(&mut layer)?;
        let command = Command::ReplaceLayer(Box::new(layer));
        if self.gesture.as_ref().is_some_and(|g| g.id == id) {
            Ok(self.scratch.apply(&mut self.project, command)?)
        } else {
            self.apply(command)
        }
    }

    pub fn set_transform(
        &mut self,
        id: LayerId,
        field: TransformField,
        value: Vec2,
        time_ms: u64,
    ) -> Result<(), EditError> {
        self.change(id, |layer| {
            set_field(layer, field, value, time_ms);
            Ok(())
        })
    }

    pub fn toggle_key(
        &mut self,
        id: LayerId,
        field: TransformField,
        time_ms: u64,
    ) -> Result<(), EditError> {
        self.change(id, |layer| {
            let t = &mut layer.transform;
            match field {
                TransformField::Position => toggle(&mut t.position, time_ms),
                TransformField::Anchor => toggle(&mut t.anchor, time_ms),
                TransformField::Scale => toggle(&mut t.scale, time_ms),
                TransformField::Rotation => toggle(&mut t.rotation, time_ms),
                TransformField::Skew => toggle(&mut t.skew, time_ms),
                TransformField::Opacity => toggle(&mut layer.opacity, time_ms),
            }
            Ok(())
        })
    }

    /// Moves, scales and rotates by amounts measured on the canvas.
    pub fn transform_by(
        &mut self,
        id: LayerId,
        delta: Vec2,
        zoom: f64,
        degrees: f64,
        time_ms: u64,
    ) -> Result<(), EditError> {
        let layer = self.editable(id)?.1;
        let outer = evaluate_scene(&self.project, time_ms)
            .camera
            .then_inner(parent_matrix(&self.project.layers, layer, time_ms));
        // Only the direction and size matter for a distance, not the origin.
        let delta = match outer.inverse() {
            Some(inverse) => {
                let from = inverse.apply([0.0, 0.0]);
                let to = inverse.apply(delta);
                [to[0] - from[0], to[1] - from[1]]
            }
            None => [0.0, 0.0],
        };
        self.change(id, |layer| {
            let mut update = |field, change: &dyn Fn(Vec2) -> Vec2| {
                let old = field_value(layer, field, time_ms);
                let new = change(old);
                if new != old {
                    set_field(layer, field, new, time_ms);
                }
            };
            update(TransformField::Position, &|[x, y]| {
                [x + delta[0], y + delta[1]]
            });
            update(TransformField::Scale, &|[x, y]| [x * zoom, y * zoom]);
            update(TransformField::Rotation, &|[r, y]| [r + degrees, y]);
            Ok(())
        })
    }

    pub fn set_blend(&mut self, id: LayerId, blend: BlendMode) -> Result<(), EditError> {
        self.change(id, |layer| {
            layer.blend = blend;
            Ok(())
        })
    }

    /// Fill of a shape or color of a text layer.
    pub fn set_fill(&mut self, id: LayerId, color: Rgba, time_ms: u64) -> Result<(), EditError> {
        self.change(id, |layer| match &mut layer.kind {
            LayerKind::Shape { fill, .. } => {
                write(fill, color, time_ms);
                Ok(())
            }
            LayerKind::Text { color: text, .. } => {
                write(text, color, time_ms);
                Ok(())
            }
            _ => Err(EditError::Unsupported),
        })
    }

    pub fn add_effect(&mut self, id: LayerId, kind: EffectKind) -> Result<(), EditError> {
        self.change(id, |layer| {
            layer.effects.push(Effect::new(kind));
            Ok(())
        })
    }

    pub fn remove_effect(&mut self, id: LayerId, index: usize) -> Result<(), EditError> {
        self.change(id, |layer| {
            if index >= layer.effects.len() {
                return Err(EditError::Command(CommandError::IndexOutOfRange));
            }
            layer.effects.remove(index);
            Ok(())
        })
    }

    pub fn toggle_effect(&mut self, id: LayerId, index: usize) -> Result<(), EditError> {
        self.change(id, |layer| {
            let effect = layer
                .effects
                .get_mut(index)
                .ok_or(EditError::Command(CommandError::IndexOutOfRange))?;
            effect.enabled = !effect.enabled;
            Ok(())
        })
    }

    pub fn set_effect_param(
        &mut self,
        id: LayerId,
        index: usize,
        name: &str,
        value: f64,
        time_ms: u64,
    ) -> Result<(), EditError> {
        self.change(id, |layer| {
            let effect = layer
                .effects
                .get_mut(index)
                .ok_or(EditError::Command(CommandError::IndexOutOfRange))?;
            let default = effect.param(name, time_ms);
            let property = effect
                .params
                .entry(name.to_owned())
                .or_insert_with(|| Property::new(default));
            let (min, max) = param_range(name);
            write(property, value.clamp(min, max), time_ms);
            Ok(())
        })
    }

    /// Corners of a shape layer on the canvas, clockwise from its top left, or
    /// `None` if it is not visible at `time_ms`.
    pub fn outline(&self, id: LayerId, time_ms: u64) -> Option<[Vec2; 4]> {
        let (_, layer) = self.find(id).ok()?;
        let LayerKind::Shape { shape, .. } = &layer.kind else {
            return None;
        };
        let frame = evaluate_scene(&self.project, time_ms);
        let drawn = frame.layers.iter().find(|l| l.id == id)?;
        let [x0, y0, x1, y1] = shape_bounds(shape)?;
        let matrix: Affine = frame.camera.then_inner(drawn.matrix);
        Some([[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|p| matrix.apply(p)))
    }

    /// The topmost unlocked shape whose bounds contain the canvas point.
    pub fn pick(&self, time_ms: u64, point: Vec2) -> Option<LayerId> {
        let frame = evaluate_scene(&self.project, time_ms);
        frame.layers.iter().rev().find_map(|drawn| {
            let (_, layer) = self.find(drawn.id).ok()?;
            let LayerKind::Shape { shape, .. } = &layer.kind else {
                return None;
            };
            if layer.locked {
                return None;
            }
            let [x0, y0, x1, y1] = shape_bounds(shape)?;
            let local = frame
                .camera
                .then_inner(drawn.matrix)
                .inverse()?
                .apply(point);
            ((x0..=x1).contains(&local[0]) && (y0..=y1).contains(&local[1])).then_some(layer.id)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Project, ShapePreset};

    fn editor() -> (Editor, LayerId) {
        let mut editor = Editor::new(Project::default());
        let id = editor.add_shape(ShapePreset::Rectangle, 0).unwrap();
        (editor, id)
    }

    fn position(editor: &Editor, time: u64) -> Vec2 {
        editor.project().layers[0].transform.position.value_at(time)
    }

    #[test]
    fn a_gesture_is_one_undo_step() {
        let (mut editor, id) = editor();
        let before = editor.project().clone();
        editor.begin_gesture(id).unwrap();
        for _ in 0..5 {
            editor.transform_by(id, [10.0, 0.0], 1.0, 0.0, 0).unwrap();
        }
        editor.end_gesture().unwrap();
        assert_eq!(position(&editor, 0), [1010.0, 540.0]);
        assert!(editor.undo().unwrap());
        assert_eq!(editor.project(), &before);
        assert!(editor.redo().unwrap());
        assert_eq!(position(&editor, 0), [1010.0, 540.0]);
    }

    #[test]
    fn an_empty_gesture_keeps_redo() {
        let (mut editor, id) = editor();
        editor.set_blend(id, BlendMode::Screen).unwrap();
        editor.undo().unwrap();
        editor.begin_gesture(id).unwrap();
        editor.end_gesture().unwrap();
        assert!(editor.can_redo());
    }

    #[test]
    fn keys_make_edits_animate() {
        let (mut editor, id) = editor();
        let field = TransformField::Position;
        editor.toggle_key(id, field, 0).unwrap();
        editor
            .set_transform(id, field, [100.0, 100.0], 1_000)
            .unwrap();
        let layer = &editor.project().layers[0];
        assert_eq!(layer.transform.position.keyframes.len(), 2);
        assert_eq!(field_keys(layer, field, 1_000), (true, true));
        assert_eq!(field_keys(layer, field, 500), (true, false));
        editor.toggle_key(id, field, 1_000).unwrap();
        assert_eq!(position(&editor, 1_000), [960.0, 540.0]);
    }

    #[test]
    fn canvas_drag_respects_a_scaled_parent() {
        let (mut editor, parent) = editor();
        let child = editor.add_shape(ShapePreset::Ellipse, 0).unwrap();
        editor
            .set_transform(parent, TransformField::Scale, [2.0, 2.0], 0)
            .unwrap();
        let mut layer = editor.project().layers[1].clone();
        layer.parent = Some(parent);
        editor
            .apply(Command::ReplaceLayer(Box::new(layer)))
            .unwrap();
        let before = editor.project().layers[1].transform.position.value_at(0);
        editor
            .transform_by(child, [20.0, 40.0], 1.0, 0.0, 0)
            .unwrap();
        let after = editor.project().layers[1].transform.position.value_at(0);
        assert!((after[0] - before[0] - 10.0).abs() < 1e-9);
        assert!((after[1] - before[1] - 20.0).abs() < 1e-9);
    }

    #[test]
    fn pick_and_outline_follow_the_layer() {
        let (mut editor, below) = editor();
        let above = editor.add_shape(ShapePreset::Ellipse, 0).unwrap();
        let center = [960.0, 540.0];
        assert_eq!(editor.pick(0, center), Some(above));
        editor.toggle_locked(above).unwrap();
        assert_eq!(editor.pick(0, center), Some(below));
        assert_eq!(editor.pick(0, [5.0, 5.0]), None);
        let corners = editor.outline(below, 0).unwrap();
        assert_eq!(corners[0], [744.0, 324.0]);
        assert_eq!(corners[2], [1176.0, 756.0]);
        assert_eq!(editor.outline(below, 9_000), None);
    }

    #[test]
    fn effects_and_colors() {
        let (mut editor, id) = editor();
        editor.add_effect(id, EffectKind::Glow).unwrap();
        editor
            .set_effect_param(id, 0, "radius", 9_999.0, 0)
            .unwrap();
        editor.toggle_effect(id, 0).unwrap();
        let effect = &editor.project().layers[0].effects[0];
        assert_eq!((effect.param("radius", 0), effect.enabled), (200.0, false));
        assert!(editor.remove_effect(id, 5).is_err());
        editor.remove_effect(id, 0).unwrap();
        editor.set_fill(id, Rgba::BLACK, 0).unwrap();
        assert_eq!(editor.project().validate(), Ok(()));
    }
}
