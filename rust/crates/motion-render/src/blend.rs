//! CPU reference for `shaders/composite.wgsl`. Colors are premultiplied RGBA.

use motion_core::BlendMode;

/// Must match the `case` labels in the shader.
pub const fn shader_mode(mode: BlendMode) -> u32 {
    match mode {
        BlendMode::Normal => 0,
        BlendMode::Multiply => 1,
        BlendMode::Screen => 2,
        BlendMode::Overlay => 3,
        BlendMode::Darken => 4,
        BlendMode::Lighten => 5,
        BlendMode::Difference => 6,
        BlendMode::Add => 7,
        BlendMode::Mask => 8,
        BlendMode::Exclude => 9,
    }
}

fn channel(mode: BlendMode, backdrop: f32, source: f32) -> f32 {
    match mode {
        BlendMode::Normal | BlendMode::Mask | BlendMode::Exclude => source,
        BlendMode::Multiply => backdrop * source,
        BlendMode::Screen => backdrop + source - backdrop * source,
        BlendMode::Overlay => {
            if backdrop <= 0.5 {
                2.0 * backdrop * source
            } else {
                1.0 - 2.0 * (1.0 - backdrop) * (1.0 - source)
            }
        }
        BlendMode::Darken => backdrop.min(source),
        BlendMode::Lighten => backdrop.max(source),
        BlendMode::Difference => (backdrop - source).abs(),
        BlendMode::Add => (backdrop + source).min(1.0),
    }
}

/// `Mask` keeps the backdrop only where the source is; `Exclude` removes it
/// there. The other modes follow the W3C compositing formulas.
pub fn composite(mode: BlendMode, backdrop: [f32; 4], source: [f32; 4], opacity: f32) -> [f32; 4] {
    let source = source.map(|v| v * opacity);
    let (ab, a_s) = (backdrop[3], source[3]);
    match mode {
        BlendMode::Mask => backdrop.map(|v| v * a_s),
        BlendMode::Exclude => backdrop.map(|v| v * (1.0 - a_s)),
        _ => {
            let straight = |c: f32, a: f32| if a > 0.0 { c / a } else { 0.0 };
            let mut out = [0.0; 4];
            for i in 0..3 {
                let cb = straight(backdrop[i], ab);
                let cs = straight(source[i], a_s);
                let mixed = (1.0 - ab) * cs + ab * channel(mode, cb, cs);
                out[i] = a_s * mixed + (1.0 - a_s) * backdrop[i];
            }
            out[3] = a_s + ab * (1.0 - a_s);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    const GRAY: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
    const NONE: [f32; 4] = [0.0; 4];

    #[test]
    fn opaque_modes() {
        assert_eq!(composite(BlendMode::Normal, GRAY, RED, 1.0), RED);
        assert_eq!(
            composite(BlendMode::Multiply, GRAY, RED, 1.0),
            [0.5, 0.0, 0.0, 1.0]
        );
        assert_eq!(
            composite(BlendMode::Screen, GRAY, RED, 1.0),
            [1.0, 0.5, 0.5, 1.0]
        );
        assert_eq!(
            composite(BlendMode::Add, GRAY, RED, 1.0),
            [1.0, 0.5, 0.5, 1.0]
        );
        assert_eq!(
            composite(BlendMode::Difference, GRAY, RED, 1.0),
            [0.5, 0.5, 0.5, 1.0]
        );
    }

    #[test]
    fn transparent_backdrop_shows_the_source() {
        assert_eq!(composite(BlendMode::Multiply, NONE, RED, 1.0), RED);
        assert_eq!(
            composite(BlendMode::Normal, NONE, RED, 0.5),
            [0.5, 0.0, 0.0, 0.5]
        );
    }

    #[test]
    fn mask_and_exclude_cut_the_backdrop() {
        let half = [0.0, 0.0, 0.0, 0.5];
        assert_eq!(
            composite(BlendMode::Mask, GRAY, half, 1.0),
            [0.25, 0.25, 0.25, 0.5]
        );
        assert_eq!(composite(BlendMode::Exclude, GRAY, RED, 1.0), NONE);
    }
}
