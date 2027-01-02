//! The editing session shared by the UI and the preview renderer.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use motion_core::{
    Background, EditError, Editor, FrameRate, LayerId, Project, ProjectSettings, Rgba, ShapePreset,
    from_json, keyframe_times, to_json,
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
    }

    #[test]
    fn rejects_odd_sizes() {
        assert!(EditorSession::new(101, 100, 30, 1_000, None).is_err());
    }
}
