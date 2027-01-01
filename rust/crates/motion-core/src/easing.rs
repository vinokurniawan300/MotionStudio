/// How a value travels from one keyframe to the next.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum Easing {
    #[default]
    Linear,
    /// Holds the starting value until the next keyframe.
    Step,
    /// Same control points as CSS `cubic-bezier`. `x` must be within 0..=1;
    /// `y` may leave that range to overshoot.
    CubicBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
    /// Damped spring with unit mass, simulated in real seconds.
    Spring { stiffness: f64, damping: f64 },
}

impl Easing {
    pub const EASE_IN: Self = Self::bezier(0.42, 0.0, 1.0, 1.0);
    pub const EASE_OUT: Self = Self::bezier(0.0, 0.0, 0.58, 1.0);
    pub const EASE_IN_OUT: Self = Self::bezier(0.42, 0.0, 0.58, 1.0);
    pub const OVERSHOOT: Self = Self::bezier(0.34, 1.56, 0.64, 1.0);
    pub const SPRING: Self = Self::Spring {
        stiffness: 170.0,
        damping: 14.0,
    };

    const fn bezier(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self::CubicBezier { x1, y1, x2, y2 }
    }

    pub fn is_valid(&self) -> bool {
        match *self {
            Self::Linear | Self::Step => true,
            Self::CubicBezier { x1, y1, x2, y2 } => {
                (0.0..=1.0).contains(&x1)
                    && (0.0..=1.0).contains(&x2)
                    && y1.is_finite()
                    && y2.is_finite()
            }
            Self::Spring { stiffness, damping } => {
                stiffness.is_finite() && stiffness > 0.0 && damping.is_finite() && damping >= 0.0
            }
        }
    }

    /// Progress of the value at fraction `t` of a segment lasting `seconds`.
    /// Always 0 at `t <= 0` and 1 at `t >= 1`.
    pub fn apply(&self, t: f64, seconds: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        match *self {
            Self::Linear => t,
            Self::Step => 0.0,
            Self::CubicBezier { x1, y1, x2, y2 } => bezier_axis(solve_for_x(t, x1, x2), y1, y2),
            Self::Spring { stiffness, damping } => {
                // A spring may not have settled when the segment ends, so the
                // leftover is spread over the segment to avoid a jump.
                let residual = 1.0 - spring(seconds, stiffness, damping);
                spring(t * seconds, stiffness, damping) + t * residual
            }
        }
    }
}

/// One axis of a cubic bezier from 0 to 1 with control values `a` and `b`.
fn bezier_axis(u: f64, a: f64, b: f64) -> f64 {
    let v = 1.0 - u;
    3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
}

/// x(u) is monotonic for control points within 0..=1, so bisection is exact
/// enough and never diverges.
fn solve_for_x(x: f64, x1: f64, x2: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..48 {
        let mid = (low + high) / 2.0;
        if bezier_axis(mid, x1, x2) < x {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) / 2.0
}

/// Position of a spring released at 0 with its rest position at 1.
fn spring(time: f64, stiffness: f64, damping: f64) -> f64 {
    let omega = stiffness.sqrt();
    let zeta = damping / (2.0 * omega);
    if (zeta - 1.0).abs() < 1e-6 {
        1.0 - (-omega * time).exp() * (1.0 + omega * time)
    } else if zeta < 1.0 {
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let wave = (damped * time).cos() + zeta * omega / damped * (damped * time).sin();
        1.0 - (-zeta * omega * time).exp() * wave
    } else {
        let root = omega * (zeta * zeta - 1.0).sqrt();
        let (r1, r2) = (-zeta * omega + root, -zeta * omega - root);
        1.0 - (r1 * (r2 * time).exp() - r2 * (r1 * time).exp()) / (r1 - r2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Easing; 7] = [
        Easing::Linear,
        Easing::Step,
        Easing::EASE_IN,
        Easing::EASE_OUT,
        Easing::EASE_IN_OUT,
        Easing::OVERSHOOT,
        Easing::SPRING,
    ];

    #[test]
    fn endpoints_are_exact() {
        for easing in ALL {
            assert!(easing.is_valid());
            assert_eq!(easing.apply(0.0, 1.0), 0.0);
            assert_eq!(easing.apply(1.0, 1.0), 1.0);
        }
    }

    #[test]
    fn bezier_shapes() {
        assert!((Easing::EASE_IN_OUT.apply(0.5, 1.0) - 0.5).abs() < 1e-9);
        assert!(Easing::EASE_IN.apply(0.25, 1.0) < 0.25);
        assert!(Easing::EASE_OUT.apply(0.25, 1.0) > 0.25);
        assert!((0..100).any(|i| Easing::OVERSHOOT.apply(f64::from(i) / 100.0, 1.0) > 1.0));
    }

    #[test]
    fn spring_overshoots_and_ends_without_a_jump() {
        let samples: Vec<f64> = (0..=1000)
            .map(|i| Easing::SPRING.apply(f64::from(i) / 1000.0, 0.4))
            .collect();
        assert!(samples.iter().any(|&v| v > 1.0));
        assert!((samples[999] - 1.0).abs() < 0.02);
    }

    #[test]
    fn critically_and_over_damped_springs_stay_below_one() {
        for damping in [20.0, 80.0] {
            let spring = Easing::Spring {
                stiffness: 100.0,
                damping,
            };
            let v = spring.apply(0.5, 3.0);
            assert!(v > 0.0 && v <= 1.0 + 1e-9, "{v}");
        }
    }

    #[test]
    fn rejects_bad_parameters() {
        assert!(!Easing::bezier(1.5, 0.0, 0.5, 1.0).is_valid());
        let spring = Easing::Spring {
            stiffness: 0.0,
            damping: 1.0,
        };
        assert!(!spring.is_valid());
    }
}
