//! Layer editing on the root composition. Every operation is one undo step.

use std::fmt;

use crate::{
    Command, CommandError, History, Layer, LayerId, LayerKind, Project, Property, Rgba, ShapeKind,
    Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapePreset {
    Rectangle,
    RoundedRectangle,
    Ellipse,
    Star,
    Polygon,
}

impl ShapePreset {
    const fn name(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::RoundedRectangle => "Rounded rectangle",
            Self::Ellipse => "Ellipse",
            Self::Star => "Star",
            Self::Polygon => "Polygon",
        }
    }

    /// `side` is the width of the shape's bounding square.
    fn shape(self, side: f64) -> ShapeKind {
        let radius = side / 2.0;
        match self {
            Self::Rectangle | Self::RoundedRectangle => ShapeKind::Rectangle {
                size: [side, side],
                corner_radius: if self == Self::Rectangle {
                    0.0
                } else {
                    side / 8.0
                },
            },
            Self::Ellipse => ShapeKind::Ellipse { size: [side, side] },
            Self::Star => ShapeKind::Star {
                points: 5,
                inner_radius: radius * 0.45,
                outer_radius: radius,
            },
            Self::Polygon => ShapeKind::Polygon { sides: 6, radius },
        }
    }
}

/// Fill colors for new shapes. These are project content, not UI theme colors.
const FILLS: [Rgba; 4] = [
    Rgba::opaque(72, 214, 232),
    Rgba::opaque(224, 80, 190),
    Rgba::opaque(150, 110, 240),
    Rgba::opaque(255, 196, 110),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    Command(CommandError),
    /// The time does not fall where the operation needs it.
    OutsideLayer,
    /// Group children are timed from the group start, which this would move.
    GroupTiming,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Command(error) => error.fmt(f),
            Self::OutsideLayer => write!(f, "move the playhead inside the layer first"),
            Self::GroupTiming => write!(f, "groups cannot be split or trimmed at the start yet"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<CommandError> for EditError {
    fn from(error: CommandError) -> Self {
        Self::Command(error)
    }
}

/// A project being edited, with its undo history.
#[derive(Debug, Clone, Default)]
pub struct Editor {
    project: Project,
    history: History,
}

impl Editor {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            history: History::default(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo(&mut self) -> Result<bool, EditError> {
        Ok(self.history.undo(&mut self.project)?)
    }

    pub fn redo(&mut self) -> Result<bool, EditError> {
        Ok(self.history.redo(&mut self.project)?)
    }

    /// Adds a centered shape on top, from `time_ms` to the end of the project.
    pub fn add_shape(&mut self, preset: ShapePreset, time_ms: u64) -> Result<LayerId, EditError> {
        let settings = self.project.settings;
        let id = self.project.next_layer_id();
        let side = f64::from(settings.width.min(settings.height)) * 0.4;
        let center: Vec2 = [
            f64::from(settings.width) / 2.0,
            f64::from(settings.height) / 2.0,
        ];
        let fill = FILLS[(id.0 % FILLS.len() as u64) as usize];
        let kind = LayerKind::Shape {
            shape: preset.shape(side),
            fill: Property::new(fill),
        };
        let name = format!("{} {}", preset.name(), id.0);
        let mut layer = Layer::new(id, name, kind, center, settings.duration_ms);
        layer.start_ms = time_ms.min(settings.duration_ms.saturating_sub(1));
        self.apply(Command::AddLayer {
            group: None,
            index: self.project.layers.len(),
            layer: Box::new(layer),
        })?;
        Ok(id)
    }

    /// Removes the layer together with the masks clipping it.
    pub fn remove(&mut self, id: LayerId) -> Result<(), EditError> {
        self.find(id)?;
        let mut commands: Vec<Command> = self
            .masks_of(id)
            .map(|mask| Command::RemoveLayer(mask.id))
            .collect();
        commands.push(Command::RemoveLayer(id));
        self.apply(Command::Batch(commands))
    }

    /// Copies a layer and its masks just above the original, slightly shifted.
    pub fn duplicate(&mut self, id: LayerId) -> Result<LayerId, EditError> {
        let (index, layer) = self.find(id)?;
        let mut copy = layer.clone();
        let mut next = self.project.next_layer_id().0;
        renumber(&mut copy, &mut next);
        copy.name = format!("{} copy", copy.name);
        shift(&mut copy.transform.position, [40.0, 40.0]);
        let new_id = copy.id;
        self.insert_with_masks(Vec::new(), id, index, copy, next)?;
        Ok(new_id)
    }

    /// Cuts a layer in two at `time_ms` and returns the second half.
    pub fn split(&mut self, id: LayerId, time_ms: u64) -> Result<LayerId, EditError> {
        let (index, layer) = self.find(id)?;
        if time_ms <= layer.start_ms || time_ms >= layer.end_ms {
            return Err(EditError::OutsideLayer);
        }
        let mut first = layer.clone();
        let mut second = layer.clone();
        first.end_ms = time_ms;
        advance_start(&mut second, time_ms)?;
        let mut next = self.project.next_layer_id().0;
        renumber(&mut second, &mut next);
        let new_id = second.id;
        let head = vec![Command::ReplaceLayer(Box::new(first))];
        self.insert_with_masks(head, id, index, second, next)?;
        Ok(new_id)
    }

    /// Makes the layer begin at `time_ms`.
    pub fn trim_start(&mut self, id: LayerId, time_ms: u64) -> Result<(), EditError> {
        let mut layer = self.find(id)?.1.clone();
        if time_ms >= layer.end_ms {
            return Err(EditError::OutsideLayer);
        }
        advance_start(&mut layer, time_ms)?;
        self.apply(Command::ReplaceLayer(Box::new(layer)))
    }

    /// Makes the layer end just before `time_ms`.
    pub fn trim_end(&mut self, id: LayerId, time_ms: u64) -> Result<(), EditError> {
        let mut layer = self.find(id)?.1.clone();
        if time_ms <= layer.start_ms || time_ms > self.project.settings.duration_ms {
            return Err(EditError::OutsideLayer);
        }
        layer.end_ms = time_ms;
        self.apply(Command::ReplaceLayer(Box::new(layer)))
    }

    pub fn toggle_visible(&mut self, id: LayerId) -> Result<(), EditError> {
        let mut layer = self.find(id)?.1.clone();
        layer.visible = !layer.visible;
        self.apply(Command::ReplaceLayer(Box::new(layer)))
    }

    fn apply(&mut self, command: Command) -> Result<(), EditError> {
        Ok(self.history.apply(&mut self.project, command)?)
    }

    fn find(&self, id: LayerId) -> Result<(usize, &Layer), EditError> {
        self.project
            .layers
            .iter()
            .enumerate()
            .find(|(_, layer)| layer.id == id)
            .ok_or(EditError::Command(CommandError::UnknownLayer(id)))
    }

    fn masks_of(&self, id: LayerId) -> impl Iterator<Item = &Layer> {
        self.project.layers.iter().filter(move |layer| {
            layer.parent == Some(id) && matches!(layer.kind, LayerKind::Mask { .. })
        })
    }

    /// Runs `commands`, then inserts `copy` above `original` along with copies
    /// of the original's masks attached to it.
    fn insert_with_masks(
        &mut self,
        mut commands: Vec<Command>,
        original: LayerId,
        index: usize,
        copy: Layer,
        mut next: u64,
    ) -> Result<(), EditError> {
        let parent = copy.id;
        let mut copies = vec![copy];
        for mask in self.masks_of(original) {
            let mut mask = mask.clone();
            renumber(&mut mask, &mut next);
            mask.parent = Some(parent);
            copies.push(mask);
        }
        for (offset, layer) in (1..).zip(copies) {
            commands.push(Command::AddLayer {
                group: None,
                index: index + offset,
                layer: Box::new(layer),
            });
        }
        self.apply(Command::Batch(commands))
    }
}

/// Gives a copied layer and everything inside it unused ids.
fn renumber(layer: &mut Layer, next: &mut u64) {
    layer.id = LayerId(*next);
    *next = next.saturating_add(1);
    if let LayerKind::Group { children } = &mut layer.kind {
        let old: Vec<LayerId> = children.iter().map(|child| child.id).collect();
        for child in children.iter_mut() {
            renumber(child, next);
        }
        let new: Vec<LayerId> = children.iter().map(|child| child.id).collect();
        for child in children.iter_mut() {
            child.parent = child
                .parent
                .and_then(|p| old.iter().position(|&id| id == p).map(|i| new[i]));
        }
    }
}

fn shift(position: &mut Property<Vec2>, [dx, dy]: Vec2) {
    position.value = [position.value[0] + dx, position.value[1] + dy];
    for key in &mut position.keyframes {
        key.value = [key.value[0] + dx, key.value[1] + dy];
    }
}

/// Moves the start, keeping media in step. Keyframes are timed from the
/// composition, so the animation does not move.
fn advance_start(layer: &mut Layer, time_ms: u64) -> Result<(), EditError> {
    let old = layer.start_ms;
    match &mut layer.kind {
        LayerKind::Group { .. } => return Err(EditError::GroupTiming),
        LayerKind::Video { trim_start_ms, .. } | LayerKind::Audio { trim_start_ms, .. } => {
            *trim_start_ms = trim_start_ms
                .saturating_add(time_ms)
                .checked_sub(old)
                .ok_or(EditError::OutsideLayer)?;
        }
        _ => {}
    }
    layer.start_ms = time_ms;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor_with_shape() -> (Editor, LayerId) {
        let mut editor = Editor::default();
        let id = editor.add_shape(ShapePreset::Star, 0).unwrap();
        (editor, id)
    }

    fn add_mask(editor: &mut Editor, parent: LayerId) {
        let id = editor.project.next_layer_id();
        let kind = LayerKind::Mask {
            shape: ShapePreset::Ellipse.shape(100.0),
            inverted: false,
        };
        let mut mask = Layer::new(id, "Mask", kind, [0.0, 0.0], 5_000);
        mask.parent = Some(parent);
        let index = editor.project.layers.len();
        editor
            .apply(Command::AddLayer {
                group: None,
                index,
                layer: Box::new(mask),
            })
            .unwrap();
    }

    #[test]
    fn every_preset_adds_a_valid_layer() {
        let mut editor = Editor::default();
        for preset in [
            ShapePreset::Rectangle,
            ShapePreset::RoundedRectangle,
            ShapePreset::Ellipse,
            ShapePreset::Star,
            ShapePreset::Polygon,
        ] {
            editor.add_shape(preset, 99_999).unwrap();
        }
        assert_eq!(editor.project().layers.len(), 5);
        assert_eq!(editor.project().layers[0].start_ms, 4_999);
        assert_eq!(editor.project().validate(), Ok(()));
    }

    #[test]
    fn split_keeps_both_halves_and_their_masks() {
        let (mut editor, id) = editor_with_shape();
        add_mask(&mut editor, id);
        let before = editor.project().clone();
        let second = editor.split(id, 2_000).unwrap();
        let layers = &editor.project().layers;
        assert_eq!(layers.len(), 4);
        assert_eq!((layers[0].id, layers[0].end_ms), (id, 2_000));
        assert_eq!((layers[1].id, layers[1].start_ms), (second, 2_000));
        assert_eq!(layers[2].parent, Some(second));
        assert!(editor.undo().unwrap());
        assert_eq!(editor.project(), &before);
        assert!(editor.redo().unwrap());
        assert_eq!(editor.project().layers.len(), 4);
    }

    #[test]
    fn split_and_trim_reject_times_outside_the_layer() {
        let (mut editor, id) = editor_with_shape();
        for time in [0, 5_000] {
            assert_eq!(editor.split(id, time), Err(EditError::OutsideLayer));
        }
        assert_eq!(editor.trim_end(id, 0), Err(EditError::OutsideLayer));
        assert_eq!(editor.trim_start(id, 5_000), Err(EditError::OutsideLayer));
        editor.trim_start(id, 1_000).unwrap();
        editor.trim_end(id, 3_000).unwrap();
        let layer = &editor.project().layers[0];
        assert_eq!((layer.start_ms, layer.end_ms), (1_000, 3_000));
    }

    #[test]
    fn duplicate_and_remove_take_masks_along() {
        let (mut editor, id) = editor_with_shape();
        add_mask(&mut editor, id);
        let copy = editor.duplicate(id).unwrap();
        assert_eq!(editor.project().layers.len(), 4);
        editor.remove(id).unwrap();
        let layers = &editor.project().layers;
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].id, copy);
        assert_eq!(layers[1].parent, Some(copy));
    }

    #[test]
    fn group_copies_get_fresh_child_ids() {
        let mut child = Layer::new(LayerId(2), "c", LayerKind::Null, [0.0, 0.0], 100);
        let grandchild = Layer::new(LayerId(3), "g", LayerKind::Null, [0.0, 0.0], 100);
        child.parent = Some(LayerId(3));
        let kind = LayerKind::Group {
            children: vec![child, grandchild],
        };
        let mut project = Project::default();
        project
            .layers
            .push(Layer::new(LayerId(1), "group", kind, [0.0, 0.0], 100));
        let mut editor = Editor::new(project);
        editor.duplicate(LayerId(1)).unwrap();
        assert_eq!(editor.project().validate(), Ok(()));
        assert_eq!(editor.split(LayerId(1), 50), Err(EditError::GroupTiming));
    }

    #[test]
    fn unknown_layers_are_reported() {
        let mut editor = Editor::default();
        assert!(editor.remove(LayerId(9)).is_err());
        assert!(!editor.undo().unwrap());
    }
}
