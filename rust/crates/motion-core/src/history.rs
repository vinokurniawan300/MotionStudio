//! Undo/redo as a command stack. Applying a command yields its inverse.

use std::fmt;

use crate::{Layer, LayerId, LayerKind, Project, ProjectError, ProjectSettings};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    SetSettings(ProjectSettings),
    /// `group: None` is the root composition. `index` is the paint position.
    AddLayer {
        group: Option<LayerId>,
        index: usize,
        layer: Box<Layer>,
    },
    /// Layers parented to the removed one are detached.
    RemoveLayer(LayerId),
    /// Changes the paint order within the layer's composition.
    MoveLayer {
        id: LayerId,
        index: usize,
    },
    /// Replaces the layer with the same id; covers every property edit.
    ReplaceLayer(Box<Layer>),
    /// Runs as one undo step.
    Batch(Vec<Command>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandError {
    UnknownLayer(LayerId),
    NotAGroup(LayerId),
    IndexOutOfRange,
    /// The result would not be a valid project.
    Invalid(ProjectError),
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownLayer(id) => write!(f, "no layer with id {}", id.0),
            Self::NotAGroup(id) => write!(f, "layer {} is not a group", id.0),
            Self::IndexOutOfRange => write!(f, "layer index out of range"),
            Self::Invalid(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for CommandError {}

/// Keeps the most recent `limit` steps.
#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<Command>,
    redo: Vec<Command>,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new(200)
    }
}

impl History {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Applies a command. On error the project and history are unchanged.
    pub fn apply(&mut self, project: &mut Project, command: Command) -> Result<(), CommandError> {
        let inverse = commit(project, command)?;
        self.redo.clear();
        self.undo.push(inverse);
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        Ok(())
    }

    /// Returns `false` when there is nothing to undo.
    pub fn undo(&mut self, project: &mut Project) -> Result<bool, CommandError> {
        step(project, &mut self.undo, &mut self.redo)
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<bool, CommandError> {
        step(project, &mut self.redo, &mut self.undo)
    }
}

fn step(
    project: &mut Project,
    from: &mut Vec<Command>,
    to: &mut Vec<Command>,
) -> Result<bool, CommandError> {
    let Some(command) = from.last() else {
        return Ok(false);
    };
    let inverse = commit(project, command.clone())?;
    from.pop();
    to.push(inverse);
    Ok(true)
}

/// Works on a copy so that a failing command, even halfway through a batch,
/// leaves the project untouched.
fn commit(project: &mut Project, command: Command) -> Result<Command, CommandError> {
    let mut draft = project.clone();
    let inverse = run(&mut draft, command)?;
    draft.validate().map_err(CommandError::Invalid)?;
    *project = draft;
    Ok(inverse)
}

fn run(project: &mut Project, command: Command) -> Result<Command, CommandError> {
    match command {
        Command::SetSettings(settings) => Ok(Command::SetSettings(std::mem::replace(
            &mut project.settings,
            settings,
        ))),
        Command::AddLayer {
            group,
            index,
            layer,
        } => {
            let layers = match group {
                None => &mut project.layers,
                Some(id) => match &mut find_mut(&mut project.layers, id)?.kind {
                    LayerKind::Group { children } => children,
                    _ => return Err(CommandError::NotAGroup(id)),
                },
            };
            if index > layers.len() {
                return Err(CommandError::IndexOutOfRange);
            }
            let id = layer.id;
            layers.insert(index, *layer);
            Ok(Command::RemoveLayer(id))
        }
        Command::RemoveLayer(id) => {
            let (layers, index, group) =
                container(&mut project.layers, None, id).ok_or(CommandError::UnknownLayer(id))?;
            let removed = layers.remove(index);
            let mut restore = vec![Command::AddLayer {
                group,
                index,
                layer: Box::new(removed),
            }];
            for child in layers.iter_mut().filter(|l| l.parent == Some(id)) {
                restore.push(Command::ReplaceLayer(Box::new(child.clone())));
                child.parent = None;
            }
            Ok(Command::Batch(restore))
        }
        Command::MoveLayer { id, index } => {
            let (layers, from, _) =
                container(&mut project.layers, None, id).ok_or(CommandError::UnknownLayer(id))?;
            if index >= layers.len() {
                return Err(CommandError::IndexOutOfRange);
            }
            let layer = layers.remove(from);
            layers.insert(index, layer);
            Ok(Command::MoveLayer { id, index: from })
        }
        Command::ReplaceLayer(layer) => {
            let slot = find_mut(&mut project.layers, layer.id)?;
            Ok(Command::ReplaceLayer(Box::new(std::mem::replace(
                slot, *layer,
            ))))
        }
        Command::Batch(commands) => {
            let mut inverses = commands
                .into_iter()
                .map(|c| run(project, c))
                .collect::<Result<Vec<_>, _>>()?;
            inverses.reverse();
            Ok(Command::Batch(inverses))
        }
    }
}

type Slot<'a> = (&'a mut Vec<Layer>, usize, Option<LayerId>);

/// The list holding `id`, its index there, and the group owning that list.
fn container(layers: &mut Vec<Layer>, group: Option<LayerId>, id: LayerId) -> Option<Slot<'_>> {
    if let Some(index) = layers.iter().position(|l| l.id == id) {
        return Some((layers, index, group));
    }
    layers.iter_mut().find_map(|layer| {
        let owner = Some(layer.id);
        match &mut layer.kind {
            LayerKind::Group { children } => container(children, owner, id),
            _ => None,
        }
    })
}

fn find_mut(layers: &mut Vec<Layer>, id: LayerId) -> Result<&mut Layer, CommandError> {
    let (layers, index, _) = container(layers, None, id).ok_or(CommandError::UnknownLayer(id))?;
    Ok(&mut layers[index])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn null(id: u64) -> Box<Layer> {
        Box::new(Layer::new(
            LayerId(id),
            "n",
            LayerKind::Null,
            [0.0, 0.0],
            1_000,
        ))
    }

    fn add(index: usize, layer: Box<Layer>) -> Command {
        Command::AddLayer {
            group: None,
            index,
            layer,
        }
    }

    #[test]
    fn undo_and_redo_round_trip() {
        let mut project = Project::default();
        let mut history = History::default();
        let mut child = null(2);
        child.parent = Some(LayerId(1));
        history.apply(&mut project, add(0, null(1))).unwrap();
        history.apply(&mut project, add(1, child)).unwrap();
        history
            .apply(
                &mut project,
                Command::MoveLayer {
                    id: LayerId(2),
                    index: 0,
                },
            )
            .unwrap();
        history
            .apply(&mut project, Command::RemoveLayer(LayerId(1)))
            .unwrap();
        assert_eq!(project.layers.len(), 1);
        assert_eq!(project.layers[0].parent, None);
        let after = project.clone();

        while history.undo(&mut project).unwrap() {}
        assert_eq!(project, Project::default());
        while history.redo(&mut project).unwrap() {}
        assert_eq!(project, after);
    }

    #[test]
    fn failed_batch_changes_nothing() {
        let mut project = Project::default();
        let mut history = History::default();
        let batch = Command::Batch(vec![add(0, null(1)), add(0, null(1))]);
        assert!(matches!(
            history.apply(&mut project, batch),
            Err(CommandError::Invalid(ProjectError::DuplicateLayerId(_)))
        ));
        assert_eq!(project, Project::default());
        assert!(!history.can_undo());
    }

    #[test]
    fn rejects_parent_cycle() {
        let mut project = Project::default();
        let mut history = History::default();
        history.apply(&mut project, add(0, null(1))).unwrap();
        let mut own_parent = null(1);
        own_parent.parent = Some(LayerId(1));
        let result = history.apply(&mut project, Command::ReplaceLayer(own_parent));
        assert!(matches!(
            result,
            Err(CommandError::Invalid(ProjectError::ParentCycle(_)))
        ));
    }

    #[test]
    fn edits_inside_groups_and_new_edit_clears_redo() {
        let mut project = Project::default();
        let mut history = History::new(2);
        let mut group = null(1);
        group.kind = LayerKind::Group {
            children: Vec::new(),
        };
        history.apply(&mut project, add(0, group)).unwrap();
        let inside = Command::AddLayer {
            group: Some(LayerId(1)),
            index: 0,
            layer: null(2),
        };
        history.apply(&mut project, inside).unwrap();
        assert_eq!(project.next_layer_id(), LayerId(3));
        history.undo(&mut project).unwrap();
        assert!(project.layer(LayerId(2)).is_none());
        history.apply(&mut project, add(1, null(3))).unwrap();
        assert!(!history.can_redo());
    }
}
