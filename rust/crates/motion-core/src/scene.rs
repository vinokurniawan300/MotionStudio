use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::{
    Affine, Background, BlendMode, Effect, EffectKind, Layer, LayerId, LayerKind, MAX_GROUP_DEPTH,
    Project, Rgba, ShapeKind,
};

#[derive(Debug, Clone, PartialEq)]
pub struct RenderFrame {
    pub background: Background,
    /// View transform of the active camera; identity without one. Apply it
    /// outside every layer matrix.
    pub camera: Affine,
    /// Paint order: first is at the bottom.
    pub layers: Vec<RenderLayer>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderLayer {
    pub id: LayerId,
    /// Layer space to composition space, parents included.
    pub matrix: Affine,
    pub opacity: f64,
    pub blend: BlendMode,
    pub content: RenderContent,
    /// Enabled effects, in application order.
    pub effects: Vec<ResolvedEffect>,
    pub masks: Vec<RenderMask>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderMask {
    pub shape: ShapeKind,
    pub inverted: bool,
    pub matrix: Affine,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedEffect {
    pub kind: EffectKind,
    pub params: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RenderContent {
    Shape {
        shape: ShapeKind,
        fill: Rgba,
    },
    Text {
        text: String,
        size: f64,
        color: Rgba,
    },
    Image {
        uri: String,
    },
    Video {
        uri: String,
        source_ms: u64,
    },
    /// Composited on its own, then drawn with the group's matrix and opacity.
    Group {
        layers: Vec<RenderLayer>,
    },
}

/// Pure function of the project and the time; preview and export share it.
pub fn evaluate_scene(project: &Project, time_ms: u64) -> RenderFrame {
    let center = [
        f64::from(project.settings.width) / 2.0,
        f64::from(project.settings.height) / 2.0,
    ];
    // The topmost active camera wins. Cameras inside groups are ignored.
    let camera = project
        .layers
        .iter()
        .rev()
        .filter(|l| l.visible && l.is_active(time_ms))
        .find_map(|l| match &l.kind {
            LayerKind::Camera { zoom } => {
                let zoom = zoom.value_at(time_ms);
                let [x, y] = world_matrix(&project.layers, l, time_ms)
                    .apply(l.transform.anchor.value_at(time_ms));
                Some(
                    Affine::translate(center)
                        .then_inner(Affine::scale([zoom, zoom]))
                        .then_inner(Affine::rotate(-l.transform.rotation.value_at(time_ms)))
                        .then_inner(Affine::translate([-x, -y])),
                )
            }
            _ => None,
        })
        .unwrap_or(Affine::IDENTITY);

    RenderFrame {
        background: project.settings.background,
        camera,
        layers: composition(&project.layers, time_ms, 0),
    }
}

fn composition(layers: &[Layer], time_ms: u64, depth: usize) -> Vec<RenderLayer> {
    layers
        .iter()
        .filter(|l| l.visible && l.is_active(time_ms))
        .filter_map(|l| render_layer(layers, l, time_ms, depth))
        .collect()
}

fn render_layer(
    siblings: &[Layer],
    layer: &Layer,
    time_ms: u64,
    depth: usize,
) -> Option<RenderLayer> {
    let content = match &layer.kind {
        LayerKind::Shape { shape, fill } => RenderContent::Shape {
            shape: shape.clone(),
            fill: fill.value_at(time_ms),
        },
        LayerKind::Text { text, size, color } => RenderContent::Text {
            text: text.clone(),
            size: size.value_at(time_ms),
            color: color.value_at(time_ms),
        },
        LayerKind::Image { uri } => RenderContent::Image { uri: uri.clone() },
        LayerKind::Video {
            uri, trim_start_ms, ..
        } => RenderContent::Video {
            uri: uri.clone(),
            source_ms: trim_start_ms.saturating_add(time_ms - layer.start_ms),
        },
        LayerKind::Group { children } if depth < MAX_GROUP_DEPTH => RenderContent::Group {
            layers: composition(children, time_ms - layer.start_ms, depth + 1),
        },
        LayerKind::Group { .. }
        | LayerKind::Audio { .. }
        | LayerKind::Null
        | LayerKind::Camera { .. }
        | LayerKind::Mask { .. } => return None,
    };

    let effects = layer.effects.iter().filter(|e| e.enabled);
    let masks = siblings
        .iter()
        .filter(|m| m.parent == Some(layer.id) && m.visible && m.is_active(time_ms))
        .filter_map(|m| match &m.kind {
            LayerKind::Mask { shape, inverted } => Some(RenderMask {
                shape: shape.clone(),
                inverted: *inverted,
                matrix: world_matrix(siblings, m, time_ms),
            }),
            _ => None,
        })
        .collect();

    Some(RenderLayer {
        id: layer.id,
        matrix: world_matrix(siblings, layer, time_ms),
        opacity: layer.opacity.value_at(time_ms).clamp(0.0, 1.0),
        blend: layer.blend,
        content,
        effects: effects.map(|e| resolve(e, time_ms)).collect(),
        masks,
    })
}

fn resolve(effect: &Effect, time_ms: u64) -> ResolvedEffect {
    ResolvedEffect {
        kind: effect.kind,
        params: effect
            .kind
            .default_params()
            .iter()
            .map(|&(name, _)| (name.to_owned(), effect.param(name, time_ms)))
            .collect(),
    }
}

/// A layer's own matrix, including the motion effects that move it. Children
/// inherit this motion.
fn local_matrix(layer: &Layer, time_ms: u64) -> Affine {
    let mut matrix = layer.transform.matrix_at(time_ms);
    let seconds = time_ms.saturating_sub(layer.start_ms) as f64 / 1000.0;
    for effect in layer.effects.iter().filter(|e| e.enabled) {
        let wave = || (TAU * effect.param("frequency", time_ms) * seconds).sin();
        match effect.kind {
            EffectKind::Oscillate => {
                let distance = effect.param("magnitude", time_ms) * wave();
                let [x, y] = Affine::rotate(effect.param("angle", time_ms)).apply([distance, 0.0]);
                matrix = Affine::translate([x, y]).then_inner(matrix);
            }
            EffectKind::Swing => {
                // Rotates around the anchor, so the pivot does not move.
                let [ax, ay] = layer.transform.anchor.value_at(time_ms);
                let swing = Affine::rotate(effect.param("angle", time_ms) * wave());
                matrix = matrix
                    .then_inner(Affine::translate([ax, ay]))
                    .then_inner(swing)
                    .then_inner(Affine::translate([-ax, -ay]));
            }
            _ => {}
        }
    }
    matrix
}

/// Maps the space a layer is positioned in to composition space.
pub(crate) fn parent_matrix(siblings: &[Layer], layer: &Layer, time_ms: u64) -> Affine {
    layer
        .parent
        .and_then(|id| siblings.iter().find(|l| l.id == id))
        .map_or(Affine::IDENTITY, |p| world_matrix(siblings, p, time_ms))
}

/// Walks up the parent chain. Parents count even when hidden or out of range.
/// The step limit keeps an unvalidated cycle from looping forever.
fn world_matrix(siblings: &[Layer], layer: &Layer, time_ms: u64) -> Affine {
    let mut matrix = local_matrix(layer, time_ms);
    let mut next = layer.parent;
    for _ in 0..siblings.len() {
        let Some(parent) = next.and_then(|id| siblings.iter().find(|l| l.id == id)) else {
            break;
        };
        matrix = local_matrix(parent, time_ms).then_inner(matrix);
        next = parent.parent;
    }
    matrix
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Easing, Property};

    fn square(id: u64, position: [f64; 2]) -> Layer {
        let kind = LayerKind::Shape {
            shape: ShapeKind::Rectangle {
                size: [10.0, 10.0],
                corner_radius: 0.0,
            },
            fill: Property::new(Rgba::opaque(255, 0, 0)),
        };
        Layer::new(LayerId(id), "square", kind, position, 5_000)
    }

    fn near(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
    }

    #[test]
    fn child_follows_parent_but_not_its_opacity() {
        let mut parent = square(1, [100.0, 100.0]);
        parent.transform.rotation = Property::new(90.0);
        parent.opacity = Property::new(0.0);
        parent.visible = false;
        let mut child = square(2, [10.0, 0.0]);
        child.parent = Some(parent.id);
        let project = Project {
            layers: vec![parent, child],
            ..Default::default()
        };
        let frame = evaluate_scene(&project, 0);
        assert_eq!(frame.layers.len(), 1);
        assert_eq!(frame.layers[0].opacity, 1.0);
        assert!(near(
            frame.layers[0].matrix.apply([0.0, 0.0]),
            [100.0, 110.0]
        ));
    }

    #[test]
    fn keyframes_and_time_range_drive_the_frame() {
        let mut layer = square(1, [0.0, 0.0]);
        layer.start_ms = 1_000;
        layer
            .transform
            .position
            .set_key(1_000, [0.0, 0.0], Easing::Linear);
        layer
            .transform
            .position
            .set_key(2_000, [100.0, 50.0], Easing::Linear);
        let project = Project {
            layers: vec![layer],
            ..Default::default()
        };
        assert!(evaluate_scene(&project, 999).layers.is_empty());
        let frame = evaluate_scene(&project, 1_500);
        assert!(near(frame.layers[0].matrix.apply([0.0, 0.0]), [50.0, 25.0]));
        assert!(evaluate_scene(&project, 5_000).layers.is_empty());
    }

    #[test]
    fn oscillate_and_disabled_effects() {
        let mut layer = square(1, [0.0, 0.0]);
        let mut osc = Effect::new(EffectKind::Oscillate);
        osc.params.insert("angle".into(), Property::new(0.0));
        osc.params.insert("frequency".into(), Property::new(1.0));
        let mut blur = Effect::new(EffectKind::GaussianBlur);
        blur.enabled = false;
        layer.effects = vec![osc, blur];
        let project = Project {
            layers: vec![layer],
            ..Default::default()
        };
        let frame = evaluate_scene(&project, 250);
        assert!(near(frame.layers[0].matrix.apply([0.0, 0.0]), [18.0, 0.0]));
        assert_eq!(frame.layers[0].effects.len(), 1);
    }

    #[test]
    fn group_children_use_group_time() {
        let mut child = square(2, [0.0, 0.0]);
        child.end_ms = 500;
        let mut group = square(1, [0.0, 0.0]);
        group.kind = LayerKind::Group {
            children: vec![child],
        };
        group.start_ms = 2_000;
        let project = Project {
            layers: vec![group],
            ..Default::default()
        };
        let count = |time| match &evaluate_scene(&project, time).layers[0].content {
            RenderContent::Group { layers } => layers.len(),
            _ => panic!("expected a group"),
        };
        assert_eq!(count(2_100), 1);
        assert_eq!(count(2_600), 0);
    }

    #[test]
    fn camera_centers_its_target_and_mask_attaches() {
        let mut camera = square(1, [200.0, 100.0]);
        camera.kind = LayerKind::Camera {
            zoom: Property::new(2.0),
        };
        let shape = square(2, [200.0, 100.0]);
        let mut mask = square(3, [0.0, 0.0]);
        mask.kind = LayerKind::Mask {
            shape: ShapeKind::Ellipse { size: [4.0, 4.0] },
            inverted: false,
        };
        mask.parent = Some(shape.id);
        let project = Project {
            layers: vec![camera, shape, mask],
            ..Default::default()
        };
        let frame = evaluate_scene(&project, 0);
        assert!(near(frame.camera.apply([200.0, 100.0]), [960.0, 540.0]));
        assert!(near(frame.camera.apply([201.0, 100.0]), [962.0, 540.0]));
        assert_eq!(frame.layers.len(), 1);
        assert_eq!(frame.layers[0].masks.len(), 1);
    }
}
