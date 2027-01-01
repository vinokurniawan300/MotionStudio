//! Renderer. `plan` turns an evaluated scene into triangles on the CPU; `gpu`
//! (default feature) draws that plan with wgpu. Colors are blended in sRGB
//! space with premultiplied alpha, and come from the project only.

pub mod blend;
pub mod demo;
pub mod effects;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod plan;
pub mod tessellate;
