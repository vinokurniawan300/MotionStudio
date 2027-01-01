//! The only platform code: turning a Java `Surface` into a wgpu surface.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;

use motion_render::gpu::RenderError;
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use crate::preview::{PreviewRenderer, WindowGuard};

#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}

/// JNI entry point of `com.motionstudio.canvas.NativeWindow.acquire`.
///
/// # Safety
/// Must be called by the JVM with a valid environment and `android.view.Surface`.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_motionstudio_canvas_NativeWindow_acquire(
    env: *mut c_void,
    _class: *mut c_void,
    surface: *mut c_void,
) -> i64 {
    // SAFETY: guaranteed by the JVM, see above.
    unsafe { ANativeWindow_fromSurface(env, surface) as i64 }
}

struct Window(NonNull<c_void>);

// SAFETY: ANativeWindow is reference counted and safe to use from any thread.
unsafe impl Send for Window {}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: this owns exactly one reference, acquired above.
        unsafe { ANativeWindow_release(self.0.as_ptr()) }
    }
}

pub(crate) fn open(handle: u64, size: [u32; 2]) -> Result<Arc<PreviewRenderer>, RenderError> {
    let pointer = NonNull::new(handle as usize as *mut c_void)
        .ok_or_else(|| RenderError::Surface("no native window".into()))?;
    let window = WindowGuard {
        _handle: Box::new(Window(pointer)),
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
        raw_window_handle: RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(pointer)),
    };
    // SAFETY: `window` keeps the pointer alive until the surface is dropped;
    // locals drop in reverse order and `PreviewRenderer` keeps the same order.
    let surface = unsafe { instance.create_surface_unsafe(target) }
        .map_err(|e| RenderError::Surface(e.to_string()))?;
    PreviewRenderer::from_surface(&instance, surface, window, size)
}
