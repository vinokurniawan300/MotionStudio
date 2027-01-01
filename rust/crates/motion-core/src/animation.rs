use crate::{Easing, Rgba};

pub type Vec2 = [f64; 2];

/// A value that can be animated.
pub trait Interpolate: Copy {
    /// `t` may leave 0..=1 when an easing overshoots.
    fn lerp(from: Self, to: Self, t: f64) -> Self;
    fn is_finite(&self) -> bool;
}

impl Interpolate for f64 {
    fn lerp(from: Self, to: Self, t: f64) -> Self {
        from + (to - from) * t
    }
    fn is_finite(&self) -> bool {
        f64::is_finite(*self)
    }
}

impl Interpolate for Vec2 {
    fn lerp(from: Self, to: Self, t: f64) -> Self {
        [f64::lerp(from[0], to[0], t), f64::lerp(from[1], to[1], t)]
    }
    fn is_finite(&self) -> bool {
        self.iter().all(|v| v.is_finite())
    }
}

impl Interpolate for Rgba {
    fn lerp(from: Self, to: Self, t: f64) -> Self {
        // Float-to-int casts saturate, which clamps overshoot to 0..=255.
        let mix = |a: u8, b: u8| f64::lerp(f64::from(a), f64::from(b), t).round() as u8;
        Self {
            r: mix(from.r, to.r),
            g: mix(from.g, to.g),
            b: mix(from.b, to.b),
            a: mix(from.a, to.a),
        }
    }
    fn is_finite(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Keyframe<T> {
    /// Relative to the composition, not to the layer start.
    pub time_ms: u64,
    pub value: T,
    /// Applies to the segment from this keyframe to the next one.
    pub easing: Easing,
}

/// A static value, or an animation once it has keyframes.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Property<T> {
    pub value: T,
    /// Sorted by time, at most one per time.
    pub keyframes: Vec<Keyframe<T>>,
}

impl<T: Interpolate> Property<T> {
    pub fn new(value: T) -> Self {
        Self {
            value,
            keyframes: Vec::new(),
        }
    }

    /// Adds a keyframe, replacing any other at the same time.
    pub fn set_key(&mut self, time_ms: u64, value: T, easing: Easing) {
        let key = Keyframe {
            time_ms,
            value,
            easing,
        };
        match self.keyframes.binary_search_by_key(&time_ms, |k| k.time_ms) {
            Ok(i) => self.keyframes[i] = key,
            Err(i) => self.keyframes.insert(i, key),
        }
    }

    /// Removes the keyframe at `time_ms`. Removing the last one keeps its value.
    pub fn remove_key(&mut self, time_ms: u64) -> bool {
        let Ok(i) = self.keyframes.binary_search_by_key(&time_ms, |k| k.time_ms) else {
            return false;
        };
        let removed = self.keyframes.remove(i);
        if self.keyframes.is_empty() {
            self.value = removed.value;
        }
        true
    }

    pub fn value_at(&self, time_ms: u64) -> T {
        let keys = &self.keyframes;
        let after = keys.partition_point(|k| k.time_ms <= time_ms);
        match (after.checked_sub(1).map(|i| keys[i]), keys.get(after)) {
            (Some(from), Some(to)) => {
                let span = (to.time_ms - from.time_ms) as f64;
                let t = (time_ms - from.time_ms) as f64 / span;
                T::lerp(from.value, to.value, from.easing.apply(t, span / 1000.0))
            }
            (Some(last), None) => last.value,
            (None, Some(first)) => first.value,
            (None, None) => self.value,
        }
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.value.is_finite()
            && self
                .keyframes
                .iter()
                .all(|k| k.value.is_finite() && k.easing.is_valid())
            && self
                .keyframes
                .windows(2)
                .all(|w| w[0].time_ms < w[1].time_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_between_keys_and_holds_outside() {
        let mut p = Property::new(7.0);
        assert_eq!(p.value_at(500), 7.0);
        p.set_key(2000, 30.0, Easing::Linear);
        p.set_key(1000, 10.0, Easing::Linear);
        assert_eq!(p.value_at(0), 10.0);
        assert_eq!(p.value_at(1500), 20.0);
        assert_eq!(p.value_at(9000), 30.0);
        assert!(p.is_valid());
    }

    #[test]
    fn set_replaces_and_remove_keeps_last_value() {
        let mut p = Property::new(0.0);
        p.set_key(100, 1.0, Easing::Step);
        p.set_key(100, 2.0, Easing::Step);
        assert_eq!(p.keyframes.len(), 1);
        assert!(!p.remove_key(5));
        assert!(p.remove_key(100));
        assert_eq!(p.value_at(0), 2.0);
    }

    #[test]
    fn color_overshoot_saturates() {
        let white = Rgba::opaque(255, 255, 255);
        assert_eq!(Rgba::lerp(Rgba::BLACK, white, 1.5), white);
    }
}
