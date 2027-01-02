//! The easing between two keyframes of a transform field.

use super::{EditError, Editor};
use crate::{Easing, Layer, LayerId, Property, TransformField};

/// The stretch between two neighbouring keyframes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub from_ms: u64,
    pub to_ms: u64,
    pub easing: Easing,
}

/// Index of the key that starts the segment at `time_ms`. Before the first key
/// that is the first segment, after the last key the final one.
fn start_of<T>(property: &Property<T>, time_ms: u64) -> Option<usize> {
    let last_start = property.keyframes.len().checked_sub(2)?;
    let after = property.keyframes.partition_point(|k| k.time_ms <= time_ms);
    Some(after.saturating_sub(1).min(last_start))
}

fn read<T>(property: &Property<T>, time_ms: u64) -> Option<Segment> {
    let i = start_of(property, time_ms)?;
    let from = &property.keyframes[i];
    Some(Segment {
        from_ms: from.time_ms,
        to_ms: property.keyframes[i + 1].time_ms,
        easing: from.easing,
    })
}

fn write<T>(property: &mut Property<T>, time_ms: u64, easing: Easing) -> Result<(), EditError> {
    let i = start_of(property, time_ms).ok_or(EditError::Unsupported)?;
    property.keyframes[i].easing = easing;
    Ok(())
}

/// `None` unless the field has at least two keyframes.
pub fn field_segment(layer: &Layer, field: TransformField, time_ms: u64) -> Option<Segment> {
    let t = &layer.transform;
    match field {
        TransformField::Position => read(&t.position, time_ms),
        TransformField::Anchor => read(&t.anchor, time_ms),
        TransformField::Scale => read(&t.scale, time_ms),
        TransformField::Rotation => read(&t.rotation, time_ms),
        TransformField::Skew => read(&t.skew, time_ms),
        TransformField::Opacity => read(&layer.opacity, time_ms),
    }
}

impl Editor {
    /// Changes the easing of the segment at `time_ms`.
    pub fn set_easing(
        &mut self,
        id: LayerId,
        field: TransformField,
        time_ms: u64,
        easing: Easing,
    ) -> Result<(), EditError> {
        if !easing.is_valid() {
            return Err(EditError::Unsupported);
        }
        self.change(id, |layer| {
            let t = &mut layer.transform;
            match field {
                TransformField::Position => write(&mut t.position, time_ms, easing),
                TransformField::Anchor => write(&mut t.anchor, time_ms, easing),
                TransformField::Scale => write(&mut t.scale, time_ms, easing),
                TransformField::Rotation => write(&mut t.rotation, time_ms, easing),
                TransformField::Skew => write(&mut t.skew, time_ms, easing),
                TransformField::Opacity => write(&mut layer.opacity, time_ms, easing),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Project, ShapePreset};

    const FIELD: TransformField = TransformField::Opacity;

    fn editor() -> (Editor, LayerId) {
        let mut editor = Editor::new(Project::default());
        let id = editor.add_shape(ShapePreset::Rectangle, 0).unwrap();
        for time in [1_000, 2_000, 3_000] {
            editor.toggle_key(id, FIELD, time).unwrap();
        }
        (editor, id)
    }

    fn segment(editor: &Editor, time: u64) -> Segment {
        field_segment(&editor.project().layers[0], FIELD, time).unwrap()
    }

    #[test]
    fn the_playhead_chooses_the_segment() {
        let (editor, _) = editor();
        for (time, from) in [(0, 1_000), (1_999, 1_000), (2_000, 2_000), (9_000, 2_000)] {
            assert_eq!(segment(&editor, time).from_ms, from, "at {time}");
        }
    }

    #[test]
    fn easing_changes_one_segment_and_undoes() {
        let (mut editor, id) = editor();
        editor.set_easing(id, FIELD, 1_500, Easing::Step).unwrap();
        assert_eq!(segment(&editor, 1_500).easing, Easing::Step);
        assert_eq!(segment(&editor, 2_500).easing, Easing::EASE_IN_OUT);
        editor.undo().unwrap();
        assert_eq!(segment(&editor, 1_500).easing, Easing::EASE_IN_OUT);
    }

    #[test]
    fn rejects_bad_curves_and_still_fields() {
        let (mut editor, id) = editor();
        let bad = Easing::CubicBezier {
            x1: 2.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        assert!(editor.set_easing(id, FIELD, 0, bad).is_err());
        let still = TransformField::Scale;
        assert!(editor.set_easing(id, still, 0, Easing::Linear).is_err());
        assert_eq!(field_segment(&editor.project().layers[0], still, 0), None);
    }
}
