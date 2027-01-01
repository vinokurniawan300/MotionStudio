//! Resolves a [`RenderFrame`] into triangles in normalized device coordinates,
//! so the GPU code has no geometry logic of its own.

use motion_core::{
    Affine, Background, BlendMode, LayerId, RenderContent, RenderFrame, RenderLayer, Rgba,
    ShapeKind,
};

use crate::effects::{DrawEffect, bounds, resolve};
use crate::tessellate::{outlines, triangulate};

#[derive(Debug, Clone, PartialEq)]
pub struct DrawPlan {
    /// Premultiplied sRGB.
    pub clear: [f32; 4],
    pub layers: Vec<DrawLayer>,
    /// Layers this renderer cannot draw yet (text, image, video).
    pub skipped: Vec<LayerId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawLayer {
    pub content: DrawContent,
    pub opacity: f32,
    pub blend: BlendMode,
    pub masks: Vec<DrawMask>,
    /// Applied in order, after the masks.
    pub effects: Vec<DrawEffect>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrawContent {
    Fill {
        triangles: Vec<[f32; 2]>,
        /// Premultiplied sRGB.
        color: [f32; 4],
    },
    Group(Vec<DrawLayer>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawMask {
    pub triangles: Vec<[f32; 2]>,
    pub inverted: bool,
}

pub fn premultiply(color: Rgba) -> [f32; 4] {
    let alpha = f32::from(color.a) / 255.0;
    let channel = |v: u8| f32::from(v) / 255.0 * alpha;
    [channel(color.r), channel(color.g), channel(color.b), alpha]
}

struct View {
    /// Composition size in project pixels.
    size: [f64; 2],
    /// Output pixels per project pixel.
    pixels: f64,
    skipped: Vec<LayerId>,
}

impl View {
    fn triangles(&self, shape: &ShapeKind, matrix: Affine) -> Vec<[f32; 2]> {
        let stretch = matrix.a.hypot(matrix.b).max(matrix.c.hypot(matrix.d));
        outlines(shape, stretch * self.pixels)
            .iter()
            .flat_map(|outline| triangulate(outline))
            .map(|point| {
                let [x, y] = matrix.apply(point);
                [
                    (x / self.size[0] * 2.0 - 1.0) as f32,
                    (1.0 - y / self.size[1] * 2.0) as f32,
                ]
            })
            .collect()
    }

    fn layers(&mut self, layers: &[RenderLayer], outer: Affine) -> Vec<DrawLayer> {
        let mut drawn = Vec::new();
        for layer in layers {
            let matrix = outer.then_inner(layer.matrix);
            let content = match &layer.content {
                RenderContent::Shape { shape, fill } => DrawContent::Fill {
                    triangles: self.triangles(shape, matrix),
                    color: premultiply(*fill),
                },
                // Children live in the group's space, so matrices simply chain.
                RenderContent::Group { layers } => DrawContent::Group(self.layers(layers, matrix)),
                RenderContent::Text { .. }
                | RenderContent::Image { .. }
                | RenderContent::Video { .. } => {
                    self.skipped.push(layer.id);
                    continue;
                }
            };
            let effects = resolve(&layer.effects, bounds(&content), self.pixels);
            drawn.push(DrawLayer {
                effects,
                content,
                opacity: layer.opacity as f32,
                blend: layer.blend,
                masks: layer
                    .masks
                    .iter()
                    .map(|mask| DrawMask {
                        triangles: self.triangles(&mask.shape, outer.then_inner(mask.matrix)),
                        inverted: mask.inverted,
                    })
                    .collect(),
            });
        }
        drawn
    }
}

/// `size` is the project canvas; `output_width` only affects curve smoothness.
/// Motion effects are already in the matrices; see `effects` for the others.
pub fn plan(frame: &RenderFrame, size: [u32; 2], output_width: u32) -> DrawPlan {
    let mut view = View {
        size: [f64::from(size[0]), f64::from(size[1])],
        pixels: f64::from(output_width) / f64::from(size[0]),
        skipped: Vec::new(),
    };
    let layers = view.layers(&frame.layers, frame.camera);
    DrawPlan {
        clear: match frame.background {
            Background::Solid(color) => premultiply(color),
            Background::Transparent => [0.0; 4],
        },
        layers,
        skipped: view.skipped,
    }
}

#[cfg(test)]
mod tests {
    use motion_core::{Layer, LayerKind, Project, ProjectSettings, Property, evaluate_scene};

    use super::*;

    fn rect(id: u64, size: [f64; 2], position: [f64; 2]) -> Layer {
        let kind = LayerKind::Shape {
            shape: ShapeKind::Rectangle {
                size,
                corner_radius: 0.0,
            },
            fill: Property::new(Rgba::opaque(255, 0, 0)),
        };
        Layer::new(LayerId(id), "r", kind, position, 1_000)
    }

    #[test]
    fn full_canvas_rectangle_covers_clip_space_even_inside_a_group() {
        let mut group = rect(1, [0.0, 0.0], [960.0, 540.0]);
        group.kind = LayerKind::Group {
            children: vec![rect(2, [1920.0, 1080.0], [0.0, 0.0])],
        };
        let project = Project {
            layers: vec![group],
            ..Default::default()
        };
        let plan = plan(&evaluate_scene(&project, 0), [1920, 1080], 960);
        let DrawContent::Group(children) = &plan.layers[0].content else {
            panic!("expected a group");
        };
        let DrawContent::Fill { triangles, color } = &children[0].content else {
            panic!("expected a fill");
        };
        assert_eq!(*color, [1.0, 0.0, 0.0, 1.0]);
        assert!(
            triangles
                .iter()
                .all(|p| p[0].abs() == 1.0 && p[1].abs() == 1.0)
        );
    }

    #[test]
    fn rotation_and_scale_pivot_on_the_anchor() {
        let mut layer = rect(1, [100.0, 100.0], [960.0, 540.0]);
        // Pivot on the top left corner of the shape.
        layer.transform.anchor = Property::new([-50.0, -50.0]);
        layer.transform.rotation = Property::new(90.0);
        layer.transform.scale = Property::new([2.0, 2.0]);
        let project = Project {
            layers: vec![layer],
            ..Default::default()
        };
        let plan = plan(&evaluate_scene(&project, 0), [1920, 1080], 1920);
        let DrawContent::Fill { triangles, .. } = &plan.layers[0].content else {
            panic!("expected a fill");
        };
        let found = |x: f32, y: f32| {
            triangles
                .iter()
                .any(|p| (p[0] - x).abs() < 1e-5 && (p[1] - y).abs() < 1e-5)
        };
        // The pivot corner stays at the position, here the canvas center.
        assert!(found(0.0, 0.0));
        // The opposite corner ends up 200 px left and 200 px down.
        assert!(found(-200.0 / 960.0, -200.0 / 540.0));
    }

    #[test]
    fn unsupported_layers_are_reported_and_background_is_premultiplied() {
        let mut image = rect(7, [1.0, 1.0], [0.0, 0.0]);
        image.kind = LayerKind::Image { uri: "x".into() };
        let project = Project {
            settings: ProjectSettings {
                background: Background::Solid(Rgba {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 0,
                }),
                ..Default::default()
            },
            layers: vec![image],
        };
        let plan = plan(&evaluate_scene(&project, 0), [1920, 1080], 1920);
        assert_eq!(plan.skipped, [LayerId(7)]);
        assert_eq!(plan.clear, [0.0; 4]);
    }
}
