//! Export formats: the frame schedule, output sizes, the GIF encoder and the
//! pixel conversion for video encoders. Rendering happens elsewhere; frames
//! arrive here as premultiplied RGBA rows.

mod gif;
mod yuv;

use motion_core::{ProjectError, ProjectSettings};

pub use gif::Gif;
pub use yuv::i420;

/// The output size whose shorter side is `short`, rounded to the even numbers
/// video encoders require.
pub fn output_size([width, height]: [u32; 2], short: u32) -> [u32; 2] {
    let scale = f64::from(short) / f64::from(width.min(height).max(1));
    [width, height].map(|side| ((f64::from(side) * scale / 2.0).round() as u32 * 2).max(2))
}

/// Number of frames when exporting `duration_ms` at `fps`.
pub fn frame_count(duration_ms: u64, fps: u32) -> u64 {
    duration_ms.saturating_mul(u64::from(fps)).div_ceil(1000)
}

/// GIF delays are whole hundredths of a second, so they are taken from the
/// running total to keep the overall length right.
pub fn gif_delay(frame: u64, fps: u32) -> u16 {
    let at = |i: u64| (i * 100 + u64::from(fps) / 2) / u64::from(fps.max(1));
    (at(frame + 1) - at(frame)) as u16
}

/// Presentation timestamps, in microseconds, of every exported frame.
pub fn frame_timestamps_us(
    settings: &ProjectSettings,
) -> Result<impl Iterator<Item = u64> + use<>, ProjectError> {
    settings.validate()?;
    let fps = u64::from(settings.fps.as_u32());
    // Computed from the frame index so that rounding never accumulates.
    Ok((0..settings.frame_count()).map(move |i| i * 1_000_000 / fps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_has_no_drift() {
        let stamps: Vec<u64> = frame_timestamps_us(&ProjectSettings::default())
            .unwrap()
            .collect();
        assert_eq!(stamps.len(), 150);
        assert_eq!(stamps[30], 1_000_000);
        assert_eq!(stamps[149], 4_966_666);
    }

    #[test]
    fn sizes_keep_the_shape_and_stay_even() {
        assert_eq!(output_size([1920, 1080], 720), [1280, 720]);
        assert_eq!(output_size([1080, 1920], 480), [480, 854]);
        assert_eq!(output_size([1080, 1080], 1080), [1080, 1080]);
    }

    #[test]
    fn gif_delays_add_up() {
        let total: u16 = (0..25).map(|i| gif_delay(i, 25)).sum();
        assert_eq!(total, 100);
        let total: u16 = (0..24).map(|i| gif_delay(i, 24)).sum();
        assert_eq!(total, 100);
        assert_eq!(frame_count(5_001, 30), 151);
    }

    #[test]
    fn invalid_project_is_rejected() {
        let settings = ProjectSettings {
            duration_ms: 0,
            ..Default::default()
        };
        assert!(frame_timestamps_us(&settings).is_err());
    }
}
