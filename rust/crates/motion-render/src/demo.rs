//! A built-in scene that exercises what the renderer supports.

use motion_core::{
    Background, BlendMode, Easing, Effect, EffectKind, Layer, LayerId, LayerKind, Project,
    ProjectSettings, Property, Rgba, ShapeKind, Vec2,
};

const DURATION_MS: u64 = 5_000;
const CENTER: Vec2 = [960.0, 540.0];

fn effect(kind: EffectKind, params: &[(&str, f64)]) -> Effect {
    let mut effect = Effect::new(kind);
    for &(name, value) in params {
        effect.params.insert(name.to_owned(), Property::new(value));
    }
    effect
}

struct Builder(Vec<Layer>);

impl Builder {
    fn shape(&mut self, shape: ShapeKind, color: Rgba, position: Vec2) -> &mut Layer {
        let id = LayerId(self.0.len() as u64 + 1);
        let kind = LayerKind::Shape {
            shape,
            fill: Property::new(color),
        };
        let layer = Layer::new(id, format!("Shape {}", id.0), kind, position, DURATION_MS);
        self.0.push(layer);
        let last = self.0.len() - 1;
        &mut self.0[last]
    }
}

fn spin(layer: &mut Layer, from: f64, to: f64, easing: Easing) {
    layer.transform.rotation.set_key(0, from, easing);
    layer
        .transform
        .rotation
        .set_key(DURATION_MS, to, Easing::Linear);
}

pub fn project() -> Project {
    let cyan = Rgba::opaque(72, 214, 232);
    let magenta = Rgba::opaque(224, 80, 190);
    let violet = Rgba::opaque(150, 110, 240);
    let amber = Rgba::opaque(255, 196, 110);
    let mut scene = Builder(Vec::new());

    let glow = ShapeKind::Ellipse {
        size: [1300.0, 900.0],
    };
    for (color, x) in [
        (Rgba::opaque(20, 120, 140), 300.0),
        (Rgba::opaque(150, 40, 110), 1620.0),
    ] {
        let layer = scene.shape(glow.clone(), color, [x, 540.0]);
        layer.blend = BlendMode::Screen;
        layer.opacity = Property::new(0.55);
        layer
            .effects
            .push(effect(EffectKind::GaussianBlur, &[("strength", 0.6)]));
    }

    // A small diamond mirrored across the canvas as a faint, drifting pattern.
    let dot = ShapeKind::Polygon {
        sides: 4,
        radius: 14.0,
    };
    let pattern = scene.shape(dot, violet, [960.0, 540.0]);
    pattern.opacity = Property::new(0.12);
    let mut tiles = effect(EffectKind::Tiles, &[("crop", 1.0), ("mirror", 1.0)]);
    let mut drift = Property::new(0.0);
    drift.set_key(0, 0.0, Easing::Linear);
    drift.set_key(DURATION_MS, 2.0, Easing::Linear);
    tiles.params.insert("offset_x".into(), drift);
    pattern.effects.push(tiles);

    let octagon = ShapeKind::Polygon {
        sides: 8,
        radius: 230.0,
    };
    let ring = scene.shape(octagon, violet, CENTER);
    spin(ring, 0.0, -90.0, Easing::EASE_IN_OUT);
    let ring = ring.id;

    let diamond = ShapeKind::Rectangle {
        size: [420.0, 420.0],
        corner_radius: 24.0,
    };
    let frame = scene.shape(diamond, cyan, CENTER);
    spin(frame, 45.0, 225.0, Easing::SPRING);
    frame.blend = BlendMode::Add;
    let frame = frame.id;

    let star = scene.shape(
        ShapeKind::Star {
            points: 5,
            inner_radius: 55.0,
            outer_radius: 130.0,
        },
        amber,
        CENTER,
    );
    spin(star, 0.0, 360.0, Easing::Linear);
    star.effects.push(effect(
        EffectKind::Glow,
        &[("radius", 40.0), ("intensity", 1.2)],
    ));
    star.transform
        .scale
        .set_key(0, [0.2, 0.2], Easing::OVERSHOOT);
    star.transform
        .scale
        .set_key(1_200, [1.0, 1.0], Easing::Linear);

    for (i, (x, y, color)) in [
        (430.0, 300.0, magenta),
        (1500.0, 760.0, cyan),
        (1420.0, 250.0, amber),
    ]
    .into_iter()
    .enumerate()
    {
        let triangle = ShapeKind::Polygon {
            sides: 3,
            radius: 60.0,
        };
        let layer = scene.shape(triangle, color, [x, y]);
        spin(layer, 0.0, 240.0, Easing::EASE_IN_OUT);
        let angle = 90.0 + 40.0 * i as f64;
        layer.effects.push(effect(
            EffectKind::Oscillate,
            &[("angle", angle), ("frequency", 0.6), ("magnitude", 40.0)],
        ));
        if i == 0 {
            layer.effects.push(effect(
                EffectKind::Swing,
                &[("angle", 35.0), ("frequency", 0.8)],
            ));
        } else {
            layer
                .effects
                .push(effect(EffectKind::ExposureGamma, &[("exposure", 0.35)]));
        }
    }

    // Inverted masks turn the two filled shapes into outlines.
    for (target, hole) in [
        (
            ring,
            ShapeKind::Polygon {
                sides: 8,
                radius: 214.0,
            },
        ),
        (
            frame,
            ShapeKind::Rectangle {
                size: [392.0, 392.0],
                corner_radius: 16.0,
            },
        ),
    ] {
        let position = [0.0, 0.0];
        let id = LayerId(scene.0.len() as u64 + 1);
        let kind = LayerKind::Mask {
            shape: hole,
            inverted: true,
        };
        let mut mask = Layer::new(id, "Cutout", kind, position, DURATION_MS);
        mask.parent = Some(target);
        scene.0.push(mask);
    }

    Project {
        settings: ProjectSettings {
            duration_ms: DURATION_MS,
            background: Background::Solid(Rgba::opaque(18, 22, 52)),
            ..Default::default()
        },
        layers: scene.0,
    }
}

#[cfg(test)]
mod tests {
    use motion_core::evaluate_scene;

    use super::*;
    use crate::plan::{DrawContent, plan};

    #[test]
    fn demo_is_valid_and_fully_drawable() {
        let project = project();
        assert_eq!(project.validate(), Ok(()));
        for time in (0..DURATION_MS).step_by(500) {
            let plan = plan(&evaluate_scene(&project, time), [1920, 1080], 1080);
            assert!(plan.skipped.is_empty());
            assert_eq!(plan.layers.len(), 9);
            assert_eq!(
                plan.layers.iter().map(|l| l.effects.len()).sum::<usize>(),
                6
            );
            assert!(plan.layers.iter().all(
                |l| matches!(&l.content, DrawContent::Fill { triangles, .. } if !triangles.is_empty())
            ));
            assert_eq!(plan.layers.iter().map(|l| l.masks.len()).sum::<usize>(), 2);
        }
    }
}
