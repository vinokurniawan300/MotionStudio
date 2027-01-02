//! Renders the frames of an export off screen. Encoding MP4 and PNG is left to
//! Android's codecs; GIF has none, so it is encoded here.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use motion_core::{Project, evaluate_scene};
use motion_export::{Gif, frame_count, gif_delay, i420, output_size};
use motion_render::gpu::{RenderError, Renderer};
use motion_render::plan::{DrawPlan, plan};

use crate::{EditorSession, MotionError};

struct State {
    renderer: Renderer,
    gif: Option<Gif>,
}

/// A copy of the project at one output size and frame rate, so editing during
/// an export cannot change it.
#[derive(uniffi::Object)]
pub struct Exporter {
    project: Project,
    size: [u32; 2],
    fps: u32,
    state: Mutex<State>,
}

impl Exporter {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn plan_at(&self, index: u32) -> DrawPlan {
        let time_ms = u64::from(index) * 1000 / u64::from(self.fps);
        let settings = self.project.settings;
        plan(
            &evaluate_scene(&self.project, time_ms),
            [settings.width, settings.height],
            self.size[0],
        )
    }

    fn frame(&self, renderer: &mut Renderer, index: u32) -> Result<Vec<u8>, RenderError> {
        renderer.render_rgba(&self.plan_at(index), self.size)
    }
}

#[uniffi::export]
impl Exporter {
    /// `short_side` picks the resolution; `fps` of 0 keeps the project's.
    #[uniffi::constructor]
    pub fn new(
        session: Arc<EditorSession>,
        short_side: u32,
        fps: u32,
    ) -> Result<Arc<Self>, MotionError> {
        let project = session.lock().project().clone();
        let settings = project.settings;
        let fps = match fps {
            0 => settings.fps.as_u32(),
            limit => limit.min(settings.fps.as_u32()),
        };
        Ok(Arc::new(Self {
            size: output_size([settings.width, settings.height], short_side.clamp(2, 2160)),
            fps,
            project,
            state: Mutex::new(State {
                renderer: Renderer::headless()?,
                gif: None,
            }),
        }))
    }

    pub fn width(&self) -> u32 {
        self.size[0]
    }

    pub fn height(&self) -> u32 {
        self.size[1]
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    pub fn frames(&self) -> u32 {
        frame_count(self.project.settings.duration_ms, self.fps).min(u64::from(u32::MAX)) as u32
    }

    /// Premultiplied RGBA rows, the layout of an Android `ARGB_8888` bitmap.
    pub fn render_rgba(&self, index: u32) -> Result<Vec<u8>, MotionError> {
        Ok(self.frame(&mut self.lock().renderer, index)?)
    }

    /// Y, U and V planes for a video encoder.
    pub fn render_i420(&self, index: u32) -> Result<Vec<u8>, MotionError> {
        let rgba = self.frame(&mut self.lock().renderer, index)?;
        Ok(i420(&rgba, self.size[0] as usize, self.size[1] as usize))
    }

    /// Frames must be added in order, starting from 0.
    pub fn add_gif_frame(&self, index: u32) -> Result<(), MotionError> {
        let mut state = self.lock();
        let rgba = self.frame(&mut state.renderer, index)?;
        let [width, height] = self.size.map(|v| v as u16);
        state
            .gif
            .get_or_insert_with(|| Gif::new(width, height))
            .add_frame(&rgba, gif_delay(u64::from(index), self.fps));
        Ok(())
    }

    /// The finished file; empty if no frame was added.
    pub fn finish_gif(&self) -> Vec<u8> {
        self.lock().gif.take().map_or_else(Vec::new, Gif::finish)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_and_encodes_small_frames() {
        let exporter = match Exporter::new(EditorSession::demo(), 64, 10) {
            Ok(exporter) => exporter,
            Err(error) => {
                assert!(std::env::var_os("MOTION_REQUIRE_GPU").is_none(), "{error}");
                return;
            }
        };
        let pixels = (exporter.width() * exporter.height()) as usize;
        assert_eq!(exporter.fps(), 10);
        assert_eq!(exporter.render_rgba(0).unwrap().len(), pixels * 4);
        assert_eq!(exporter.render_i420(1).unwrap().len(), pixels * 3 / 2);
        exporter.add_gif_frame(0).unwrap();
        exporter.add_gif_frame(1).unwrap();
        assert!(exporter.finish_gif().starts_with(b"GIF89a"));
    }
}
