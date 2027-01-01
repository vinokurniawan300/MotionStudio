//! Renderer crate. The `wgpu` pipeline arrives in stage 3; for now it only
//! defines how the canvas is cleared, using project colors exclusively.

use motion_core::{Background, ProjectSettings};

/// Linear-space clear color for an sRGB render target.
pub fn clear_color(settings: &ProjectSettings) -> [f64; 4] {
    match settings.background {
        Background::Transparent => [0.0; 4],
        Background::Solid(c) => [
            srgb_to_linear(c.r),
            srgb_to_linear(c.g),
            srgb_to_linear(c.b),
            f64::from(c.a) / 255.0,
        ],
    }
}

fn srgb_to_linear(channel: u8) -> f64 {
    let v = f64::from(channel) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use motion_core::Rgba;

    use super::*;

    #[test]
    fn white_and_black_map_to_linear_extremes() {
        let mut settings = ProjectSettings::default();
        assert_eq!(clear_color(&settings), [0.0, 0.0, 0.0, 1.0]);
        settings.background = Background::Solid(Rgba::opaque(255, 255, 255));
        assert!(
            clear_color(&settings)
                .iter()
                .all(|v| (v - 1.0).abs() < 1e-9)
        );
    }

    #[test]
    fn transparent_clears_to_zero_alpha() {
        let settings = ProjectSettings {
            background: Background::Transparent,
            ..Default::default()
        };
        assert_eq!(clear_color(&settings), [0.0; 4]);
    }
}
