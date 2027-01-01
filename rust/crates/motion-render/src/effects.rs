//! GPU effects, resolved to screen units, plus CPU references for their math.
//! `Oscillate` and `Swing` move the layer, so the core applies them instead.
//! Other effect kinds are not drawn yet.

use motion_core::{EffectKind, ResolvedEffect};

use crate::plan::DrawContent;

/// Blur radius, in project pixels, of a Gaussian blur at strength 1.
const MAX_BLUR_PX: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawEffect {
    /// `radius` in output pixels.
    Blur {
        radius: f32,
    },
    ExposureGamma {
        exposure: f32,
        gamma: f32,
    },
    Tiles {
        /// Repeated region as `[x, y, width, height]` in texture coordinates.
        cell: [f32; 4],
        /// In tiles.
        offset: [f32; 2],
        mirror: bool,
    },
    Glow {
        radius: f32,
        intensity: f32,
    },
}

/// Bounding box `[min_x, min_y, max_x, max_y]` of the content in texture
/// coordinates (origin top left), or `None` if it draws nothing.
pub fn bounds(content: &DrawContent) -> Option<[f32; 4]> {
    let union = |a: [f32; 4], b: [f32; 4]| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    };
    match content {
        DrawContent::Fill { triangles, .. } => triangles
            .iter()
            .map(|&[x, y]| {
                let [u, v] = [(x + 1.0) / 2.0, (1.0 - y) / 2.0];
                [u, v, u, v]
            })
            .reduce(union),
        DrawContent::Group(layers) => layers
            .iter()
            .filter_map(|layer| bounds(&layer.content))
            .reduce(union),
    }
}

/// `pixels` is output pixels per project pixel. Effects that would change
/// nothing are dropped to save GPU passes.
pub fn resolve(
    effects: &[ResolvedEffect],
    content: Option<[f32; 4]>,
    pixels: f64,
) -> Vec<DrawEffect> {
    effects
        .iter()
        .filter_map(|effect| {
            let get = |name: &str| effect.params.get(name).copied().unwrap_or(0.0);
            match effect.kind {
                EffectKind::GaussianBlur => {
                    let radius = (get("strength").clamp(0.0, 1.0) * MAX_BLUR_PX * pixels) as f32;
                    (radius >= 0.5).then_some(DrawEffect::Blur { radius })
                }
                EffectKind::ExposureGamma => {
                    let exposure = get("exposure") as f32;
                    let gamma = get("gamma").max(0.01) as f32;
                    (exposure != 0.0 || gamma != 1.0)
                        .then_some(DrawEffect::ExposureGamma { exposure, gamma })
                }
                EffectKind::Tiles => {
                    let [x0, y0, x1, y1] = content?;
                    let crop = get("crop").clamp(0.05, 1.0) as f32;
                    let [width, height] = [(x1 - x0) * crop, (y1 - y0) * crop];
                    (width > 0.0 && height > 0.0).then_some(DrawEffect::Tiles {
                        cell: [
                            (x0 + x1 - width) / 2.0,
                            (y0 + y1 - height) / 2.0,
                            width,
                            height,
                        ],
                        offset: [get("offset_x") as f32, get("offset_y") as f32],
                        mirror: get("mirror") >= 0.5,
                    })
                }
                EffectKind::Glow => {
                    let radius = (get("radius").max(0.0) * pixels) as f32;
                    let intensity = get("intensity").max(0.0) as f32;
                    (radius >= 0.5 && intensity > 0.0)
                        .then_some(DrawEffect::Glow { radius, intensity })
                }
                _ => None,
            }
        })
        .collect()
}

/// Reference for the shader. `color` is premultiplied.
pub fn exposure_gamma(color: [f32; 4], exposure: f32, gamma: f32) -> [f32; 4] {
    let alpha = color[3];
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let map = |v: f32| {
        ((v / alpha) * exposure.exp2())
            .clamp(0.0, 1.0)
            .powf(1.0 / gamma)
            * alpha
    };
    [map(color[0]), map(color[1]), map(color[2]), alpha]
}

/// Reference for the shader: which texture coordinate a pixel of a tiled layer
/// reads, along one axis.
pub fn tile_coordinate(at: f32, start: f32, size: f32, offset: f32, mirror: bool) -> f32 {
    let local = (at - start) / size - offset;
    let index = local.floor();
    let mut part = local - index;
    if mirror && index.rem_euclid(2.0) == 1.0 {
        part = 1.0 - part;
    }
    start + part * size
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn effect(kind: EffectKind, params: &[(&str, f64)]) -> ResolvedEffect {
        let mut values: BTreeMap<String, f64> = kind
            .default_params()
            .iter()
            .map(|&(n, v)| (n.to_owned(), v))
            .collect();
        values.extend(params.iter().map(|&(n, v)| (n.to_owned(), v)));
        ResolvedEffect {
            kind,
            params: values,
        }
    }

    #[test]
    fn radii_follow_the_output_size_and_no_ops_are_dropped() {
        let effects = [
            effect(EffectKind::GaussianBlur, &[]),
            effect(EffectKind::ExposureGamma, &[]),
            effect(EffectKind::Glow, &[("intensity", 0.0)]),
            effect(EffectKind::Oscillate, &[]),
        ];
        assert_eq!(
            resolve(&effects, None, 0.5),
            [DrawEffect::Blur { radius: 12.5 }]
        );
    }

    #[test]
    fn tile_cell_is_the_cropped_bounding_box() {
        let effects = [effect(EffectKind::Tiles, &[("crop", 0.5), ("mirror", 1.0)])];
        assert_eq!(
            resolve(&effects, Some([0.0, 0.25, 0.5, 0.75]), 1.0),
            [DrawEffect::Tiles {
                cell: [0.125, 0.375, 0.25, 0.25],
                offset: [0.0, 0.0],
                mirror: true,
            }]
        );
        assert!(resolve(&effects, None, 1.0).is_empty());
    }

    #[test]
    fn tiles_repeat_and_mirror() {
        let read = |at, mirror| tile_coordinate(at, 0.25, 0.25, 0.0, mirror);
        assert_eq!(read(0.3125, false), 0.3125);
        assert_eq!(read(0.5625, false), 0.3125);
        assert_eq!(read(0.5625, true), 0.4375);
        assert_eq!(read(0.0625, true), 0.4375);
    }

    #[test]
    fn exposure_and_gamma_work_on_straight_color() {
        let out = exposure_gamma([0.5, 0.25, 0.0, 0.5], -1.0, 1.0);
        assert_eq!(out, [0.25, 0.125, 0.0, 0.5]);
        let bright = exposure_gamma([0.25, 0.25, 0.25, 1.0], 0.0, 2.0);
        assert!((bright[0] - 0.5).abs() < 1e-6);
        assert_eq!(exposure_gamma([0.0; 4], 1.0, 1.0), [0.0; 4]);
    }
}
