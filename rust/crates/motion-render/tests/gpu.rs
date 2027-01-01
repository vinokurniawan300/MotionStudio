//! Reads real pixels back and compares them with the CPU reference. Skipped
//! when no GPU exists, unless MOTION_REQUIRE_GPU is set (as in CI).
#![cfg(feature = "gpu")]

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard, PoisonError};

use motion_core::{BlendMode, evaluate_scene};
use motion_render::blend::composite;
use motion_render::effects::{DrawEffect, exposure_gamma};
use motion_render::gpu::Renderer;
use motion_render::plan::{DrawContent, DrawLayer, DrawMask, DrawPlan, plan};

const SIZE: [u32; 2] = [64, 64];
const FULL: [[f32; 2]; 6] = [
    [-1.0, -1.0],
    [1.0, -1.0],
    [1.0, 1.0],
    [-1.0, -1.0],
    [1.0, 1.0],
    [-1.0, 1.0],
];
const LEFT: [[f32; 2]; 6] = [
    [-1.0, -1.0],
    [0.0, -1.0],
    [0.0, 1.0],
    [-1.0, -1.0],
    [0.0, 1.0],
    [-1.0, 1.0],
];
const BACKDROP: [f32; 4] = [0.2, 0.6, 0.8, 1.0];
const SOURCE: [f32; 4] = [0.6, 0.3, 0.1, 0.75];

/// Tests run one at a time: the software Vulkan driver used in CI can crash
/// when several devices are created or destroyed concurrently.
static GPU: Mutex<()> = Mutex::new(());

struct Gpu {
    // Field order matters: the device is dropped before the lock is released.
    renderer: Renderer,
    _lock: MutexGuard<'static, ()>,
}

impl Deref for Gpu {
    type Target = Renderer;

    fn deref(&self) -> &Renderer {
        &self.renderer
    }
}

impl DerefMut for Gpu {
    fn deref_mut(&mut self) -> &mut Renderer {
        &mut self.renderer
    }
}

fn renderer() -> Option<Gpu> {
    let lock = GPU.lock().unwrap_or_else(PoisonError::into_inner);
    match Renderer::headless() {
        Ok(renderer) => Some(Gpu {
            renderer,
            _lock: lock,
        }),
        Err(error) => {
            assert!(std::env::var_os("MOTION_REQUIRE_GPU").is_none(), "{error}");
            None
        }
    }
}

fn fill(blend: BlendMode) -> DrawLayer {
    DrawLayer {
        content: DrawContent::Fill {
            triangles: FULL.to_vec(),
            color: SOURCE,
        },
        opacity: 0.8,
        blend,
        masks: Vec::new(),
        effects: Vec::new(),
    }
}

fn scene(layers: Vec<DrawLayer>) -> DrawPlan {
    DrawPlan {
        clear: BACKDROP,
        layers,
        skipped: Vec::new(),
    }
}

fn assert_pixel(pixels: &[u8], x: usize, y: usize, expected: [f32; 4], what: &str) {
    let at = (y * SIZE[0] as usize + x) * 4;
    for (got, want) in pixels[at..at + 4].iter().zip(expected) {
        let want = (want * 255.0).round() as i32;
        assert!(
            (i32::from(*got) - want).abs() <= 3,
            "{what}: got {:?}, expected {expected:?}",
            &pixels[at..at + 4]
        );
    }
}

#[test]
fn blend_modes_match_the_cpu_reference() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    for mode in [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Screen,
        BlendMode::Overlay,
        BlendMode::Darken,
        BlendMode::Lighten,
        BlendMode::Difference,
        BlendMode::Add,
        BlendMode::Mask,
        BlendMode::Exclude,
    ] {
        let pixels = renderer
            .render_rgba(&scene(vec![fill(mode)]), SIZE)
            .unwrap();
        let expected = composite(mode, BACKDROP, SOURCE, 0.8);
        assert_pixel(&pixels, 32, 32, expected, &format!("{mode:?}"));
    }
}

#[test]
fn masks_and_groups() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mixed = composite(BlendMode::Normal, BACKDROP, SOURCE, 0.8);
    for inverted in [false, true] {
        let mut layer = fill(BlendMode::Normal);
        layer.masks.push(DrawMask {
            triangles: LEFT.to_vec(),
            inverted,
        });
        let group = DrawLayer {
            content: DrawContent::Group(vec![layer]),
            opacity: 1.0,
            blend: BlendMode::Normal,
            masks: Vec::new(),
            effects: Vec::new(),
        };
        let pixels = renderer.render_rgba(&scene(vec![group]), SIZE).unwrap();
        let (kept, cut) = if inverted { (48, 16) } else { (16, 48) };
        assert_pixel(&pixels, kept, 32, mixed, "inside mask");
        assert_pixel(&pixels, cut, 32, BACKDROP, "outside mask");
    }
}

fn render_with(renderer: &mut Renderer, triangles: &[[f32; 2]], effect: DrawEffect) -> Vec<u8> {
    let layer = DrawLayer {
        content: DrawContent::Fill {
            triangles: triangles.to_vec(),
            color: [1.0; 4],
        },
        opacity: 1.0,
        blend: BlendMode::Normal,
        masks: Vec::new(),
        effects: vec![effect],
    };
    let plan = DrawPlan {
        clear: [0.0; 4],
        layers: vec![layer],
        skipped: Vec::new(),
    };
    renderer.render_rgba(&plan, SIZE).unwrap()
}

fn alpha(pixels: &[u8], x: usize, y: usize) -> u8 {
    pixels[(y * SIZE[0] as usize + x) * 4 + 3]
}

#[test]
fn exposure_gamma_matches_the_cpu_reference() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let effect = DrawEffect::ExposureGamma {
        exposure: -1.0,
        gamma: 2.0,
    };
    let pixels = render_with(&mut renderer, &FULL, effect);
    let expected = exposure_gamma([1.0; 4], -1.0, 2.0);
    assert_pixel(&pixels, 32, 32, expected, "exposure/gamma");
}

#[test]
fn blur_and_glow_spread_past_the_edge() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let blurred = render_with(&mut renderer, &LEFT, DrawEffect::Blur { radius: 8.0 });
    assert_eq!(alpha(&blurred, 4, 32), 255);
    assert!((60..200).contains(&alpha(&blurred, 32, 32)));
    assert!(alpha(&blurred, 35, 32) > 0);
    assert_eq!(alpha(&blurred, 60, 32), 0);

    let glow = DrawEffect::Glow {
        radius: 8.0,
        intensity: 1.0,
    };
    let glowing = render_with(&mut renderer, &LEFT, glow);
    assert_eq!(alpha(&glowing, 16, 32), 255);
    assert!(alpha(&glowing, 34, 32) > 0);
}

#[test]
fn tiles_repeat_the_cell() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    // A square covering pixels 24..40, tiled from its own bounds.
    let square = [
        [-0.25, -0.25],
        [0.25, -0.25],
        [0.25, 0.25],
        [-0.25, -0.25],
        [0.25, 0.25],
        [-0.25, 0.25],
    ];
    let tiles = DrawEffect::Tiles {
        cell: [0.25, 0.25, 0.5, 0.5],
        offset: [0.0, 0.0],
        mirror: false,
    };
    let pixels = render_with(&mut renderer, &square, tiles);
    assert_eq!(alpha(&pixels, 4, 4), 255);
    assert_eq!(alpha(&pixels, 60, 60), 255);
}

/// Also runs the present pass, which has its own shader and pipeline.
#[test]
fn demo_renders_to_a_surface_like_target() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let project = motion_render::demo::project();
    let plan = plan(&evaluate_scene(&project, 1_000), [1920, 1080], 480);
    let pixels = renderer.render_rgba(&plan, [480, 270]).unwrap();
    assert_eq!(pixels.len(), 480 * 270 * 4);
    // The project background is opaque, so the whole frame must be too.
    assert!(pixels.iter().skip(3).step_by(4).all(|&a| a == 255));

    let format = wgpu::TextureFormat::Bgra8Unorm;
    let output = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 480,
            height: 270,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    renderer.render(
        &plan,
        &output.create_view(&Default::default()),
        format,
        [480, 270],
    );
}
