//! Preview bound to an Android surface. The exported API is identical on every
//! platform so that bindings can be generated from a host build.

use std::sync::{Arc, Mutex, PoisonError};

use motion_core::evaluate_scene;
use motion_render::gpu::{RenderError, Renderer};
use motion_render::plan::plan;

use crate::{EditorSession, Exporter, MotionError};

/// Releases the native window; must outlive the surface built on it.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) struct WindowGuard {
    pub(crate) _handle: Box<dyn Send>,
}

struct State {
    // Field order matters: the surface is dropped before its window.
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    _window: WindowGuard,
}

impl State {
    fn configure(&mut self, width: u32, height: u32) {
        let limit = self.renderer.device().limits().max_texture_dimension_2d;
        self.config.width = width.clamp(1, limit);
        self.config.height = height.clamp(1, limit);
        self.surface.configure(self.renderer.device(), &self.config);
    }

    /// The next frame to draw into, or `None` if it should be skipped.
    fn acquire(&mut self) -> Result<Option<wgpu::SurfaceTexture>, RenderError> {
        use wgpu::CurrentSurfaceTexture as Current;
        Ok(Some(match self.surface.get_current_texture() {
            Current::Success(frame) | Current::Suboptimal(frame) => frame,
            // Try again with the next request.
            Current::Timeout | Current::Occluded => return Ok(None),
            Current::Outdated => {
                self.configure(self.config.width, self.config.height);
                return Ok(None);
            }
            Current::Lost => return Err(RenderError::Surface("surface lost".into())),
            Current::Validation => return Err(RenderError::Surface("validation failed".into())),
        }))
    }

    fn draw(&mut self, editor: &EditorSession, time_ms: u64) -> Result<(), RenderError> {
        let Some(frame) = self.acquire()? else {
            return Ok(());
        };
        let size = [self.config.width, self.config.height];
        // The session is locked only while the frame is evaluated.
        let plan = {
            let editor = editor.lock();
            let settings = editor.project().settings;
            plan(
                &evaluate_scene(editor.project(), time_ms),
                [settings.width, settings.height],
                size[0],
            )
        };
        let view = frame.texture.create_view(&Default::default());
        self.renderer.render(&plan, &view, self.config.format, size);
        self.renderer.present(frame);
        Ok(())
    }
}

#[derive(uniffi::Object)]
pub struct PreviewRenderer {
    state: Mutex<State>,
}

impl PreviewRenderer {
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn from_surface(
        instance: &wgpu::Instance,
        window: WindowGuard,
        surface: wgpu::Surface<'static>,
        [width, height]: [u32; 2],
    ) -> Result<Arc<Self>, RenderError> {
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter = motion_render::gpu::block_on(instance.request_adapter(&options))
            .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
        let renderer = Renderer::new(&adapter)?;
        let formats = surface.get_capabilities(&adapter).formats;
        // Colors are already sRGB encoded, so avoid a converting format.
        let format = formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() == *f)
            .or_else(|| formats.first().copied())
            .ok_or_else(|| RenderError::Surface("no supported format".into()))?;
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or_else(|| RenderError::Surface("surface is not supported".into()))?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        let mut state = State {
            surface,
            config,
            renderer,
            _window: window,
        };
        state.configure(width, height);
        Ok(Arc::new(Self {
            state: Mutex::new(state),
        }))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[uniffi::export]
impl PreviewRenderer {
    /// Takes ownership of an `ANativeWindow` reference from
    /// `NativeWindow.acquire`, also when it fails.
    #[uniffi::constructor]
    pub fn new(window: u64, width: u32, height: u32) -> Result<Arc<Self>, MotionError> {
        #[cfg(target_os = "android")]
        {
            Ok(crate::android::open(window, [width, height])?)
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = (window, width, height);
            Err(RenderError::Surface("preview needs Android".into()).into())
        }
    }

    pub fn resize(&self, width: u32, height: u32) {
        self.lock().configure(width, height);
    }

    pub fn render(&self, editor: Arc<EditorSession>, time_ms: u64) -> Result<(), MotionError> {
        Ok(self.lock().draw(&editor, time_ms)?)
    }

    /// Draws one export frame straight into a video encoder's input surface,
    /// which avoids reading the pixels back. A skipped frame is an error here.
    pub fn render_export(&self, exporter: Arc<Exporter>, index: u32) -> Result<(), MotionError> {
        let mut state = self.lock();
        let frame = state
            .acquire()?
            .ok_or_else(|| RenderError::Surface("the encoder did not take a frame".into()))?;
        let view = frame.texture.create_view(&Default::default());
        let size = [state.config.width, state.config.height];
        let format = state.config.format;
        state
            .renderer
            .render_opaque(&exporter.plan_at(index), &view, format, size);
        state.renderer.present(frame);
        Ok(())
    }
}
