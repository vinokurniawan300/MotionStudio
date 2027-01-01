use std::collections::BTreeMap;

use crate::Property;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum EffectKind {
    GaussianBlur,
    DirectionalBlur,
    MotionBlur,
    Tiles,
    Oscillate,
    Swing,
    ExposureGamma,
    HueShift,
    Glow,
    ChromaticAberration,
    WaveWarp,
}

impl EffectKind {
    /// Parameter names and their defaults. Switches are 0 or 1.
    pub fn default_params(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::GaussianBlur => &[("strength", 0.25)],
            Self::DirectionalBlur => &[("angle", 0.0), ("length", 20.0)],
            Self::MotionBlur => &[("shutter", 0.5)],
            Self::Tiles => &[
                ("crop", 1.0),
                ("offset_x", 0.0),
                ("offset_y", 0.0),
                ("mirror", 0.0),
            ],
            Self::Oscillate => &[("angle", 45.0), ("frequency", 2.0), ("magnitude", 18.0)],
            Self::Swing => &[("angle", 15.0), ("frequency", 1.0)],
            Self::ExposureGamma => &[("exposure", 0.0), ("gamma", 1.0)],
            Self::HueShift => &[("degrees", 0.0)],
            Self::Glow => &[("radius", 40.0), ("intensity", 1.2)],
            Self::ChromaticAberration => &[("offset", 4.0)],
            Self::WaveWarp => &[("amplitude", 10.0), ("wavelength", 120.0), ("speed", 1.0)],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Effect {
    pub kind: EffectKind,
    pub enabled: bool,
    pub params: BTreeMap<String, Property<f64>>,
}

impl Effect {
    pub fn new(kind: EffectKind) -> Self {
        Self {
            kind,
            enabled: true,
            params: kind
                .default_params()
                .iter()
                .map(|&(name, value)| (name.to_owned(), Property::new(value)))
                .collect(),
        }
    }

    /// Value of a parameter, falling back to the default if it is absent.
    pub fn param(&self, name: &str, time_ms: u64) -> f64 {
        match self.params.get(name) {
            Some(property) => property.value_at(time_ms),
            None => self
                .kind
                .default_params()
                .iter()
                .find(|(n, _)| *n == name)
                .map_or(0.0, |&(_, value)| value),
        }
    }
}
