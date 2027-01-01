//! Export crate. Offscreen rendering and encoders arrive in a later stage; for
//! now it provides the deterministic frame schedule they will share.

use motion_core::{ProjectError, ProjectSettings};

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
    fn invalid_project_is_rejected() {
        let settings = ProjectSettings {
            duration_ms: 0,
            ..Default::default()
        };
        assert!(frame_timestamps_us(&settings).is_err());
    }
}
